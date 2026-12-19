//! Private conversation API. Every read and mutation is scoped to the authenticated member.
#[path = "social_chat_export.rs"]
mod export;
#[path = "social_chat_groups.rs"]
mod groups;
#[cfg(target_arch = "wasm32")]
pub(super) use export::export_page;
pub(super) use export::{delete_account, export_account_data};
pub(super) use groups::handle_group;
#[cfg(target_arch = "wasm32")]
pub(super) use groups::handle_group_for_account;
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn access_allowed(env: &Env, account: &str) -> Result<bool> {
    let denied = env
        .d1("DB")?
        .prepare(
            "SELECT account_id FROM atproto_chat_actor_access WHERE account_id=?1 AND allowed=0",
        )
        .bind_refs([&D1Type::Text(account)])?
        .first::<String>(Some("account_id"))
        .await?;
    Ok(denied.is_none())
}

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}
fn response(value: Value, origin: Option<&str>) -> Result<Response> {
    super::api_cors_response(Response::from_json(&value)?, origin)
}

pub(super) async fn notification_preferences(
    mut request: Request,
    env: &Env,
    write: bool,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if request.method() != if write { Method::Post } else { Method::Get } {
        return error("MethodNotAllowed", 405);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" || (actor.privileged == 0 && !token.starts_with("bdbat_")) {
        return error("Forbidden", 403);
    }
    if !access_allowed(env, &actor.account_id).await? {
        return error("ChatDisabled", 403);
    }
    if write && !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    let patch = if write {
        let bytes = request.bytes().await?;
        if bytes.len() > 4096 {
            return error("PayloadTooLarge", 413);
        }
        let Ok(patch) = serde_json::from_slice::<Value>(&bytes) else {
            return error("InvalidRequest", 400);
        };
        if !valid_chat_notification_patch(&patch) {
            return error("InvalidRequest", 400);
        }
        Some(patch)
    } else {
        None
    };
    let prefs = account_notification_preferences(&db, &actor.account_id, patch.as_ref()).await?;
    let mut response = response(json!({"preferences":prefs}), origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
fn valid_chat_notification_patch(patch: &Value) -> bool {
    patch.as_object().is_some_and(|fields| {
        fields.iter().all(|(key, value)| {
            matches!(key.as_str(), "chat" | "chatRequest")
                && value.as_object().is_some_and(|fields| {
                    fields
                        .get("include")
                        .and_then(Value::as_str)
                        .is_some_and(|v| matches!(v, "all" | "follows"))
                        && fields.get("push").is_some_and(Value::is_boolean)
                        && fields
                            .keys()
                            .all(|key| matches!(key.as_str(), "include" | "push"))
                })
        })
    })
}

pub(super) async fn account_notification_preferences(
    db: &worker::D1Database,
    account_id: &str,
    patch: Option<&Value>,
) -> Result<Value> {
    if patch.is_some_and(|value| !valid_chat_notification_patch(value)) {
        return Err(worker::Error::RustError("Preferências inválidas".into()));
    }
    let row = db.prepare("SELECT chat_json,chat_request_json FROM atproto_chat_notification_preferences WHERE account_id=?1")
        .bind_refs([&D1Type::Text(account_id)])?.first::<Value>(None).await?;
    let mut prefs =
        json!({"chat":{"include":"all","push":false},"chatRequest":{"include":"all","push":false}});
    if let Some(row) = row {
        for (key, column) in [("chat", "chat_json"), ("chatRequest", "chat_request_json")] {
            if let Some(v) = row[column]
                .as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
            {
                prefs[key] = v;
            }
        }
    }
    if let Some(patch) = patch {
        for key in ["chat", "chatRequest"] {
            if let Some(value) = patch.get(key) {
                prefs[key] = value.clone();
            }
        }
        let chat = prefs["chat"].to_string();
        let request = prefs["chatRequest"].to_string();
        db.prepare("INSERT INTO atproto_chat_notification_preferences(account_id,chat_json,chat_request_json) VALUES (?1,?2,?3) ON CONFLICT(account_id) DO UPDATE SET chat_json=excluded.chat_json,chat_request_json=excluded.chat_request_json")
            .bind_refs([&D1Type::Text(account_id), &D1Type::Text(&chat), &D1Type::Text(&request)])?.run().await?;
    }
    Ok(prefs)
}
#[derive(Deserialize)]
struct Member {
    atproto_did: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
}
fn profile(m: &Member) -> Value {
    let mut v = json!({"did":m.atproto_did,"handle":format!("{}.social.baudeberries.com",m.handle),"displayName":m.display_name});
    if let Some(url) = &m.avatar_url {
        v["avatar"] = json!(url);
    }
    v
}
#[derive(Deserialize)]
struct Message {
    id: String,
    seq: i64,
    input_json: String,
    sent_at: String,
    did: String,
    deleted_at: Option<String>,
}
async fn message_base(env: &Env, convo: &str, id: &str, viewer: &str) -> Result<Option<Value>> {
    let db = env.d1("DB")?;
    let row = db.prepare("SELECT m.id,m.seq,m.input_json,m.sent_at,m.deleted_at,a.atproto_did AS did FROM atproto_chat_messages m JOIN forum_accounts a ON a.id=m.sender_id WHERE m.convo_id=?1 AND m.id=?2 AND NOT EXISTS(SELECT 1 FROM atproto_chat_hidden h WHERE h.message_id=m.id AND h.account_id=?3)")
        .bind_refs([&D1Type::Text(convo),&D1Type::Text(id),&D1Type::Text(viewer)])?.first::<Message>(None).await?;
    let Some(row) = row else { return Ok(None) };
    if row.deleted_at.is_some() {
        return Ok(Some(
            json!({"$type":"chat.bsky.convo.defs#deletedMessageView","id":row.id,
            "rev":format!("{:016x}",row.seq),"sender":{"did":row.did},"sentAt":row.sent_at}),
        ));
    }
    let input: Value = serde_json::from_str(&row.input_json)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut v = json!({"$type":"chat.bsky.convo.defs#messageView","id":row.id,"rev":format!("{:016x}",row.seq),"text":input["text"],"sender":{"did":row.did},"sentAt":row.sent_at});
    for key in ["facets", "embed"] {
        if let Some(value) = input.get(key) {
            v[key] = value.clone();
        }
    }
    let reactions = db.prepare("SELECT r.value,r.created_at,a.atproto_did AS did FROM atproto_chat_reactions r JOIN forum_accounts a ON a.id=r.account_id WHERE r.message_id=?1 ORDER BY r.created_at,r.account_id")
        .bind_refs([&D1Type::Text(id)])?.all().await?.results::<Value>()?;
    if !reactions.is_empty() {
        v["reactions"] = json!(reactions.iter().map(|r| json!({"value":r["value"],"sender":{"did":r["did"]},"createdAt":r["created_at"]})).collect::<Vec<_>>());
    }
    Ok(Some(v))
}
pub(super) async fn message(
    env: &Env,
    convo: &str,
    id: &str,
    viewer: &str,
) -> Result<Option<Value>> {
    let Some(mut view) = message_base(env, convo, id, viewer).await? else {
        return Ok(None);
    };
    let row = env.d1("DB")?.prepare("SELECT json_extract(input_json,'$.replyTo.messageId') AS reply_id FROM atproto_chat_messages WHERE convo_id=?1 AND id=?2")
      .bind_refs([&D1Type::Text(convo),&D1Type::Text(id)])?.first::<Value>(None).await?;
    if let Some(reply) = row.as_ref().and_then(|r| r["reply_id"].as_str())
        && let Some(parent) = message_base(env, convo, reply, viewer).await?
    {
        view["replyTo"] = parent;
    }
    Ok(Some(view))
}
async fn convo_view(env: &Env, id: &str, viewer: &str) -> Result<Option<Value>> {
    let db = env.d1("DB")?;
    let row = db.prepare("SELECT c.id,c.updated_at,m.status,m.muted,m.read_seq,(SELECT COUNT(*) FROM atproto_chat_messages x WHERE x.convo_id=c.id AND x.seq>m.read_seq AND x.sender_id<>?2 AND NOT EXISTS(SELECT 1 FROM atproto_chat_hidden h WHERE h.message_id=x.id AND h.account_id=?2)) AS unread,(SELECT x.id FROM atproto_chat_messages x WHERE x.convo_id=c.id AND NOT EXISTS(SELECT 1 FROM atproto_chat_hidden h WHERE h.message_id=x.id AND h.account_id=?2) ORDER BY x.seq DESC LIMIT 1) AS last_id FROM atproto_chat_convos c JOIN atproto_chat_members m ON m.convo_id=c.id WHERE c.id=?1 AND m.account_id=?2 AND m.status<>'left'")
        .bind_refs([&D1Type::Text(id),&D1Type::Text(viewer)])?.first::<Value>(None).await?;
    let Some(row) = row else { return Ok(None) };
    let members = db.prepare("SELECT a.id,a.atproto_did,a.handle,a.display_name,a.avatar_url FROM atproto_chat_members m JOIN forum_accounts a ON a.id=m.account_id WHERE m.convo_id=?1 AND m.status<>'left' ORDER BY a.id")
        .bind_refs([&D1Type::Text(id)])?.all().await?.results::<Member>()?;
    let mut view = json!({"id":id,"rev":row["updated_at"],"kind":{"$type":"chat.bsky.convo.defs#directConvo"},"members":members.iter().map(profile).collect::<Vec<_>>(),"muted":row["muted"] == 1,"status":row["status"],"unreadCount":row["unread"]});
    if let Some(kind) = groups::group_kind(env, id).await? {
        view["kind"] = kind;
    }
    if let Some(last) = row["last_id"].as_str()
        && let Some(m) = message(env, id, last, viewer).await?
    {
        view["lastMessage"] = m;
    }
    Ok(Some(view))
}
fn valid_message(input: &Value) -> bool {
    input["text"]
        .as_str()
        .is_some_and(|s| s.len() <= 10000 && s.chars().count() <= 1000)
        && serde_json::to_vec(input).is_ok_and(|v| v.len() <= 65536)
        && input.get("facets").is_none_or(Value::is_array)
}
/// Reads the account's public declaration from the shared repository.
pub(super) async fn declaration(env: &Env, account_id: &str, collection: &str) -> Result<Value> {
    let raw = env.d1("DB")?
        .prepare("SELECT value_json FROM atproto_visible_repo_records WHERE account_id=?1 AND collection=?2 AND rkey='self'")
        .bind_refs([&D1Type::Text(account_id), &D1Type::Text(collection)])?
        .first::<String>(Some("value_json")).await?;
    Ok(raw
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_else(|| json!({})))
}

/// Checks the recipient's declared chat policy against the same follow graph.
pub(super) async fn recipient_allowed(
    env: &Env,
    sender: &str,
    recipient: &str,
    group: bool,
) -> Result<bool> {
    if sender == recipient {
        return Ok(true);
    }
    let declaration = declaration(env, recipient, "chat.bsky.actor.declaration").await?;
    let rule = if group {
        declaration["allowGroupInvites"]
            .as_str()
            .or_else(|| declaration["allowIncoming"].as_str())
    } else {
        declaration["allowIncoming"].as_str()
    }
    .unwrap_or("following");
    match rule {
        "all" => Ok(true),
        "following" => Ok(env.d1("DB")?.prepare(
            "SELECT 1 AS found FROM forum_follows WHERE follower_account_id=?1 AND followed_account_id=?2"
        ).bind_refs([&D1Type::Text(recipient), &D1Type::Text(sender)])?
         .first::<i32>(Some("found")).await?.is_some()),
        _ => Ok(false),
    }
}

fn pair_key(a: &str, b: &str) -> String {
    if a < b {
        format!("{a}:{b}")
    } else {
        format!("{b}:{a}")
    }
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let Some(token) = super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" || (actor.privileged == 0 && !token.starts_with("bdbat_")) {
        return error("Forbidden", 403);
    }
    handle_for_account(request, env, method, &actor.account_id, &actor.atproto_did).await
}

// O chamador deve autenticar a conta antes de entrar neste serviço.
pub(super) async fn handle_for_account(
    mut request: Request,
    env: &Env,
    method: &str,
    account_id: &str,
    account_did: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    let read = matches!(
        method,
        "getConvo"
            | "getConvoAvailability"
            | "getConvoForMembers"
            | "getConvoMembers"
            | "getLog"
            | "getMessages"
            | "getUnreadCounts"
            | "listConvoRequests"
            | "listConvos"
    );
    let write = matches!(
        method,
        "acceptConvo"
            | "addReaction"
            | "deleteMessageForSelf"
            | "leaveConvo"
            | "lockConvo"
            | "unlockConvo"
            | "muteConvo"
            | "removeReaction"
            | "sendMessage"
            | "sendMessageBatch"
            | "unmuteConvo"
            | "updateAllRead"
            | "updateRead"
    );
    if !read && !write {
        return error("MethodNotFound", 404);
    }
    if request.method() != if read { Method::Get } else { Method::Post } {
        return error("MethodNotAllowed", 405);
    }
    if !access_allowed(env, account_id).await? {
        return error("ChatDisabled", 403);
    }
    if !read && !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let viewer = account_id;
    let input: Value = if read {
        let pairs: Vec<_> = request.url()?.query_pairs().into_owned().collect();
        let mut value = json!({});
        for (k, v) in pairs {
            if k == "members" {
                if !value["members"].is_array() {
                    value["members"] = json!([]);
                }
                if let Some(a) = value["members"].as_array_mut() {
                    a.push(json!(v));
                }
            } else {
                value[k] = json!(v);
            }
        }
        value
    } else {
        let bytes = request.bytes().await?;
        if bytes.len() > 65536 {
            return error("PayloadTooLarge", 413);
        }
        let Ok(value) = serde_json::from_slice(&bytes) else {
            return error("InvalidRequest", 400);
        };
        value
    };
    let db = env.d1("DB")?;
    if method == "sendMessageBatch" {
        let Some(items) = input["items"]
            .as_array()
            .filter(|v| !v.is_empty() && v.len() <= 100)
        else {
            return error("InvalidRequest", 400);
        };
        let mut statements = Vec::new();
        let mut ids = Vec::new();
        for item in items {
            let Some(convo) = item["convoId"].as_str() else {
                return error("InvalidRequest", 400);
            };
            if !valid_message(&item["message"]) || convo_view(env, convo, viewer).await?.is_none() {
                return error("ConvoNotFound", 404);
            }
            let mid = uuid::Uuid::new_v4().to_string();
            let data = serde_json::to_string(&item["message"])
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            statements.push(db.prepare("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES (?1,?2,?3,?4)")
                .bind_refs([&D1Type::Text(&mid),&D1Type::Text(convo),&D1Type::Text(viewer),&D1Type::Text(&data)])?);
            ids.push((convo.to_owned(), mid));
        }
        if db.batch(statements).await.is_err() {
            return error("RecipientUnavailable", 403);
        }
        let mut messages = Vec::new();
        for (convo, mid) in ids {
            if let Some(m) = message(env, &convo, &mid, viewer).await? {
                messages.push(m);
            }
        }
        return response(json!({"items":messages}), origin.as_deref());
    }
    if matches!(method, "getConvoAvailability" | "getConvoForMembers") {
        let Some(members) = input["members"].as_array().filter(|a| a.len() == 2) else {
            return error("InvalidRequest", 400);
        };
        let Some(other_did) = members
            .iter()
            .filter_map(Value::as_str)
            .find(|s| *s != account_did)
        else {
            return error("InvalidRequest", 400);
        };
        if !members.iter().any(|m| m.as_str() == Some(account_did)) {
            return error("InvalidRequest", 400);
        }
        let other = db.prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=forum_accounts.id) OR (b.target_account_id=?2 AND b.actor_account_id=forum_accounts.id))")
            .bind_refs([&D1Type::Text(other_did),&D1Type::Text(viewer)])?.first::<Value>(None).await?;
        let Some(other_id) = other.as_ref().and_then(|v| v["id"].as_str()) else {
            return if method == "getConvoAvailability" {
                response(json!({"canChat":false}), origin.as_deref())
            } else {
                error("RecipientUnavailable", 400)
            };
        };
        let pair = pair_key(viewer, other_id);
        let existing = db
            .prepare("SELECT id FROM atproto_chat_convos WHERE pair_key=?1")
            .bind_refs([&D1Type::Text(&pair)])?
            .first::<Value>(None)
            .await?;
        let allowed = existing.is_some() || recipient_allowed(env, viewer, other_id, false).await?;
        if !allowed {
            return if method == "getConvoAvailability" {
                response(json!({"canChat":false}), origin.as_deref())
            } else {
                error("RecipientUnavailable", 403)
            };
        }
        if method == "getConvoAvailability" {
            let convo = if let Some(id) = existing.as_ref().and_then(|v| v["id"].as_str()) {
                convo_view(env, id, viewer).await?
            } else {
                None
            };
            return response(json!({"canChat":true,"convo":convo}), origin.as_deref());
        }
        let id = uuid::Uuid::new_v4().to_string();
        db.batch(vec![
            db.prepare("INSERT OR IGNORE INTO atproto_chat_convos(id,pair_key,created_by) VALUES (?1,?2,?3)").bind_refs([&D1Type::Text(&id),&D1Type::Text(&pair),&D1Type::Text(viewer)])?,
            db.prepare("INSERT OR IGNORE INTO atproto_chat_members(convo_id,account_id,status) SELECT id,?2,'accepted' FROM atproto_chat_convos WHERE pair_key=?1").bind_refs([&D1Type::Text(&pair),&D1Type::Text(viewer)])?,
            db.prepare("INSERT OR IGNORE INTO atproto_chat_members(convo_id,account_id,status) SELECT id,?2,'request' FROM atproto_chat_convos WHERE pair_key=?1").bind_refs([&D1Type::Text(&pair),&D1Type::Text(other_id)])?,
        ]).await?;
        let row = db
            .prepare("SELECT id FROM atproto_chat_convos WHERE pair_key=?1")
            .bind_refs([&D1Type::Text(&pair)])?
            .first::<Value>(None)
            .await?;
        let Some(id) = row.as_ref().and_then(|v| v["id"].as_str()) else {
            return error("ConvoNotFound", 404);
        };
        return match convo_view(env, id, viewer).await? {
            Some(v) => response(json!({"convo":v}), origin.as_deref()),
            None => error("ConvoNotFound", 404),
        };
    }
    if method == "getUnreadCounts" {
        let row = db.prepare("SELECT SUM(CASE WHEN m.status='request' THEN 1 ELSE 0 END) AS requests,SUM(CASE WHEN m.status='accepted' THEN 1 ELSE 0 END) AS accepted FROM atproto_chat_members m WHERE m.account_id=?1 AND m.status<>'left' AND EXISTS(SELECT 1 FROM atproto_chat_messages x WHERE x.convo_id=m.convo_id AND x.seq>m.read_seq AND x.sender_id<>?1)")
            .bind_refs([&D1Type::Text(viewer)])?.first::<Value>(None).await?;
        let count = |key: &str| {
            row.as_ref()
                .and_then(|r| r[key].as_i64())
                .unwrap_or(0)
                .min(100)
        };
        return response(
            json!({"unreadRequestConvos":count("requests"),"unreadAcceptedConvos":count("accepted")}),
            origin.as_deref(),
        );
    }
    if matches!(method, "listConvos" | "listConvoRequests") {
        let limit = input["limit"]
            .as_str()
            .map_or(Some(50), |s| s.parse::<i32>().ok())
            .filter(|v| (1..=100).contains(v));
        let Some(limit) = limit else {
            return error("InvalidRequest", 400);
        };
        let cursor = input["cursor"].as_str().unwrap_or("");
        let status = if method == "listConvoRequests" {
            "request"
        } else {
            input["status"].as_str().unwrap_or("")
        };
        if !matches!(status, "" | "request" | "accepted") {
            return error("InvalidRequest", 400);
        }
        let rows = db.prepare("SELECT c.id,c.updated_at FROM atproto_chat_convos c JOIN atproto_chat_members m ON m.convo_id=c.id WHERE m.account_id=?1 AND m.status<>'left' AND (?2='' OR m.status=?2) AND (?3='' OR c.updated_at || '/' || c.id < ?3) ORDER BY c.updated_at DESC,c.id DESC LIMIT ?4")
            .bind_refs([&D1Type::Text(viewer),&D1Type::Text(status),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
        let next = if rows.len() > limit as usize {
            let r = &rows[limit as usize - 1];
            Some(format!(
                "{}/{}",
                r["updated_at"].as_str().unwrap_or(""),
                r["id"].as_str().unwrap_or("")
            ))
        } else {
            None
        };
        let mut views = Vec::new();
        for row in rows.iter().take(limit as usize) {
            if let Some(v) = convo_view(env, row["id"].as_str().unwrap_or(""), viewer).await? {
                views.push(v);
            }
        }
        return response(
            if method == "listConvoRequests" {
                json!({"requests":views,"cursor":next})
            } else {
                json!({"convos":views,"cursor":next})
            },
            origin.as_deref(),
        );
    }
    if method == "updateAllRead" {
        let status = input["status"].as_str().unwrap_or("");
        if !matches!(status, "" | "request" | "accepted") {
            return error("InvalidRequest", 400);
        }
        let result = db.prepare("UPDATE atproto_chat_members SET read_seq=COALESCE((SELECT MAX(seq) FROM atproto_chat_messages x WHERE x.convo_id=atproto_chat_members.convo_id),0) WHERE account_id=?1 AND status<>'left' AND (?2='' OR status=?2)")
            .bind_refs([&D1Type::Text(viewer),&D1Type::Text(status)])?.run().await?;
        return response(
            json!({"updatedCount":result.meta()?.and_then(|m|m.changes).unwrap_or(0)}),
            origin.as_deref(),
        );
    }
    if method == "getLog" {
        let cursor = input["cursor"]
            .as_str()
            .unwrap_or("0")
            .parse::<i32>()
            .ok()
            .filter(|n| *n >= 0);
        let Some(cursor) = cursor else {
            return error("InvalidRequest", 400);
        };
        let rows=db.prepare("SELECT seq,convo_id,kind,payload_json FROM atproto_chat_events WHERE account_id=?1 AND seq>?2 ORDER BY seq LIMIT 100")
            .bind_refs([&D1Type::Text(viewer),&D1Type::Integer(cursor)])?.all().await?.results::<Value>()?;
        let mut logs = Vec::new();
        let mut next = cursor as i64;
        for row in rows {
            next = row["seq"].as_i64().unwrap_or(next);
            let kind = row["kind"].as_str().unwrap_or("");
            let mut log = json!({"$type":format!("chat.bsky.convo.defs#{kind}"),"rev":format!("{next:016x}"),"convoId":row["convo_id"]});
            let payload: Value = serde_json::from_str(row["payload_json"].as_str().unwrap_or("{}"))
                .unwrap_or(Value::Null);
            if let Some(mid) = payload["messageId"].as_str() {
                let convo = row["convo_id"].as_str().unwrap_or("");
                if kind == "logDeleteMessage" {
                    let deleted = db.prepare("SELECT x.seq,x.sent_at,a.atproto_did AS did FROM atproto_chat_messages x JOIN forum_accounts a ON a.id=x.sender_id WHERE x.id=?1 AND x.convo_id=?2")
                      .bind_refs([&D1Type::Text(mid),&D1Type::Text(convo)])?.first::<Value>(None).await?;
                    let Some(d) = deleted else { continue };
                    log["message"] = json!({"$type":"chat.bsky.convo.defs#deletedMessageView","id":mid,"rev":format!("{:016x}",d["seq"].as_i64().unwrap_or(0)),"sender":{"did":d["did"]},"sentAt":d["sent_at"]});
                } else {
                    let Some(m) = message(env, convo, mid, viewer).await? else {
                        continue;
                    };
                    log["message"] = m;
                }
                if matches!(kind, "logAddReaction" | "logRemoveReaction") {
                    let did: Option<String> = db
                        .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
                        .bind_refs([&D1Type::Text(payload["actor"].as_str().unwrap_or(""))])?
                        .first(Some("atproto_did"))
                        .await?;
                    log["reaction"] = json!({"value":payload["value"],"sender":{"did":did},"createdAt":payload["createdAt"]});
                }
            }
            logs.push(log);
        }
        return response(
            json!({"logs":logs,"cursor":next.to_string()}),
            origin.as_deref(),
        );
    }
    let Some(id) = input["convoId"].as_str().map(str::to_owned) else {
        return error("InvalidRequest", 400);
    };
    let Some(view) = convo_view(env, &id, viewer).await? else {
        return error("ConvoNotFound", 404);
    };
    let locked: Option<i64> = db
        .prepare("SELECT locked FROM atproto_chat_convos WHERE id=?1")
        .bind_refs([&D1Type::Text(&id)])?
        .first(Some("locked"))
        .await?;
    if locked == Some(1) && matches!(method, "sendMessage" | "addReaction") {
        return error("ConvoLocked", 403);
    }
    match method {
        "lockConvo" | "unlockConvo" => {
            let owner: Option<String> = db
                .prepare("SELECT owner_id FROM atproto_chat_groups WHERE convo_id=?1")
                .bind_refs([&D1Type::Text(&id)])?
                .first(Some("owner_id"))
                .await?;
            if owner.as_deref() != Some(viewer) {
                return error("InsufficientRole", 403);
            }
            db.prepare("UPDATE atproto_chat_convos SET locked=?2,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1")
                .bind_refs([&D1Type::Text(&id),&D1Type::Integer(i32::from(method=="lockConvo"))])?.run().await?;
            response(
                json!({"convo":convo_view(env,&id,viewer).await?}),
                origin.as_deref(),
            )
        }
        "getConvo" => response(json!({"convo":view}), origin.as_deref()),
        "getConvoMembers" => response(json!({"members":view["members"]}), origin.as_deref()),
        "getMessages" => {
            let limit = input["limit"]
                .as_str()
                .map_or(Some(50), |s| s.parse::<i32>().ok())
                .filter(|v| (1..=100).contains(v));
            let Some(limit) = limit else {
                return error("InvalidRequest", 400);
            };
            let cursor = input["cursor"]
                .as_str()
                .map_or(Some(i32::MAX), |s| s.parse::<i32>().ok())
                .filter(|v| *v > 0);
            let Some(cursor) = cursor else {
                return error("InvalidRequest", 400);
            };
            let rows=db.prepare("SELECT id,seq FROM atproto_chat_messages m WHERE convo_id=?1 AND seq<?2 AND NOT EXISTS(SELECT 1 FROM atproto_chat_hidden h WHERE h.message_id=m.id AND h.account_id=?3) ORDER BY seq DESC LIMIT ?4")
              .bind_refs([&D1Type::Text(&id),&D1Type::Integer(cursor),&D1Type::Text(viewer),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
            let next = if rows.len() > limit as usize {
                rows[limit as usize - 1]["seq"]
                    .as_i64()
                    .map(|n| n.to_string())
            } else {
                None
            };
            let mut messages = Vec::new();
            for row in rows.iter().take(limit as usize) {
                if let Some(m) = message(env, &id, row["id"].as_str().unwrap_or(""), viewer).await?
                {
                    messages.push(m);
                }
            }
            response(
                json!({"messages":messages,"cursor":next,"relatedProfiles":[]}),
                origin.as_deref(),
            )
        }
        "sendMessage" => {
            if !valid_message(&input["message"]) {
                return error("InvalidRequest", 400);
            }
            let other_blocked: Option<i64> = db.prepare("SELECT 1 AS found FROM atproto_chat_members m JOIN atproto_effective_blocks b ON (b.actor_account_id=?2 AND b.target_account_id=m.account_id) OR (b.target_account_id=?2 AND b.actor_account_id=m.account_id) WHERE m.convo_id=?1 LIMIT 1")
                .bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer)])?.first(Some("found")).await?;
            if other_blocked.is_some() {
                return error("RecipientUnavailable", 403);
            }
            let mid = uuid::Uuid::new_v4().to_string();
            let data = serde_json::to_string(&input["message"])
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            let inserted = db.prepare("INSERT INTO atproto_chat_messages(id,convo_id,sender_id,input_json) VALUES (?1,?2,?3,?4)")
              .bind_refs([&D1Type::Text(&mid),&D1Type::Text(&id),&D1Type::Text(viewer),&D1Type::Text(&data)])?.run().await;
            if inserted.is_err() {
                return error("RecipientUnavailable", 403);
            }
            response(
                message(env, &id, &mid, viewer)
                    .await?
                    .unwrap_or(Value::Null),
                origin.as_deref(),
            )
        }
        "muteConvo"
        | "unmuteConvo"
        | "acceptConvo"
        | "leaveConvo"
        | "updateRead"
        | "deleteMessageForSelf"
        | "addReaction"
        | "removeReaction" => {
            match method {
                "muteConvo" | "unmuteConvo" => {
                    db.prepare("UPDATE atproto_chat_members SET muted=?3 WHERE convo_id=?1 AND account_id=?2")
                      .bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer),&D1Type::Integer(i32::from(method=="muteConvo"))])?.run().await?;
                }
                "acceptConvo" | "leaveConvo" => {
                    let status = if method == "acceptConvo" {
                        "accepted"
                    } else {
                        "left"
                    };
                    db.prepare("UPDATE atproto_chat_members SET status=?3 WHERE convo_id=?1 AND account_id=?2")
                      .bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer),&D1Type::Text(status)])?.run().await?;
                    if method == "leaveConvo" {
                        return response(
                            json!({"convoId":id,"rev":view["rev"]}),
                            origin.as_deref(),
                        );
                    }
                    return response(json!({"rev":view["rev"]}), origin.as_deref());
                }
                "updateRead" => {
                    let mid = input["messageId"].as_str().unwrap_or("");
                    let result=db.prepare("UPDATE atproto_chat_members SET read_seq=MAX(read_seq,COALESCE((SELECT seq FROM atproto_chat_messages WHERE convo_id=?1 AND (?3='' OR id=?3) ORDER BY seq DESC LIMIT 1),0)) WHERE convo_id=?1 AND account_id=?2")
                      .bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer),&D1Type::Text(mid)])?.run().await?;
                    let _ = result;
                }
                _ => {
                    let Some(mid) = input["messageId"].as_str() else {
                        return error("InvalidRequest", 400);
                    };
                    if message(env, &id, mid, viewer).await?.is_none() {
                        return error("MessageNotFound", 404);
                    }
                    if method == "deleteMessageForSelf" {
                        db.prepare("INSERT OR IGNORE INTO atproto_chat_hidden(message_id,account_id) VALUES (?1,?2)")
                          .bind_refs([&D1Type::Text(mid),&D1Type::Text(viewer)])?.run().await?;
                        let row=db.prepare("SELECT m.sent_at,a.atproto_did AS did,m.seq FROM atproto_chat_messages m JOIN forum_accounts a ON a.id=m.sender_id WHERE m.id=?1")
                          .bind_refs([&D1Type::Text(mid)])?.first::<Value>(None).await?;
                        return response(
                            json!({"$type":"chat.bsky.convo.defs#deletedMessageView","id":mid,"rev":format!("{:016x}",row.as_ref().and_then(|r|r["seq"].as_i64()).unwrap_or(0)),"sender":{"did":row.as_ref().map(|r|&r["did"])},"sentAt":row.as_ref().map(|r|&r["sent_at"])}),
                            origin.as_deref(),
                        );
                    }
                    let Some(value) = input["value"]
                        .as_str()
                        .filter(|v| !v.is_empty() && v.len() <= 64)
                    else {
                        return error("InvalidRequest", 400);
                    };
                    let sql = if method == "addReaction" {
                        "INSERT OR IGNORE INTO atproto_chat_reactions(message_id,account_id,value) VALUES (?1,?2,?3)"
                    } else {
                        "DELETE FROM atproto_chat_reactions WHERE message_id=?1 AND account_id=?2 AND value=?3"
                    };
                    let changed = db
                        .prepare(sql)
                        .bind_refs([
                            &D1Type::Text(mid),
                            &D1Type::Text(viewer),
                            &D1Type::Text(value),
                        ])?
                        .run()
                        .await;
                    if changed.is_err() {
                        return error("ConvoLocked", 403);
                    }
                    return response(
                        json!({"message":message(env,&id,mid,viewer).await?}),
                        origin.as_deref(),
                    );
                }
            }
            match convo_view(env, &id, viewer).await? {
                Some(v) => response(json!({"convo":v}), origin.as_deref()),
                None => error("ConvoNotFound", 404),
            }
        }
        _ => error("MethodNotFound", 404),
    }
}

/// Report the viewer's ability to use the shared chat service.
pub(super) async fn actor_status(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    let enabled = actor.status == "active"
        && (actor.privileged == 1 || token.starts_with("bdbat_"))
        && access_allowed(env, &actor.account_id).await?;
    let mut result = response(
        json!({"chatDisabled":!enabled,"canCreateGroups":enabled,"groupMemberLimit":100}),
        origin.as_deref(),
    )?;
    result
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(result)
}

#[cfg(test)]
mod coverage_tests {
    use super::{pair_key, valid_message};
    use serde_json::json;

    #[test]
    fn direct_conversation_keys_are_order_independent() {
        assert_eq!(pair_key("alice", "bob"), pair_key("bob", "alice"));
        assert_ne!(pair_key("alice", "bob"), pair_key("alice", "carol"));
    }

    #[test]
    fn message_limits_apply_to_unicode_and_facets() {
        assert!(valid_message(&json!({"text":"Olá","facets":[]})));
        assert!(valid_message(&json!({"text":"é".repeat(1000)})));
        assert!(!valid_message(&json!({"text":"é".repeat(1001)})));
        assert!(!valid_message(&json!({"text":"hello","facets":{}})));
        assert!(!valid_message(&json!({"text":42})));
        assert!(!valid_message(
            &json!({"text":"hello","extra":"x".repeat(65536)})
        ));
    }
}

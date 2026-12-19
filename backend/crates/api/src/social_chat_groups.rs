//! Group conversations share the chat store and account identity.
use super::{Member, convo_view, error, profile, response};
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn link_view(row: &Value) -> Value {
    json!({"code":row["code"],"enabledStatus":if row["enabled"]==1 {"enabled"} else {"disabled"},
      "requireApproval":row["require_approval"]==1,"joinRule":row["join_rule"],"createdAt":row["created_at"]})
}
pub(super) async fn group_kind(env: &Env, id: &str) -> Result<Option<Value>> {
    let db = env.d1("DB")?;
    let row=db.prepare("SELECT g.name,g.created_at,c.locked,(SELECT COUNT(*) FROM atproto_chat_members m WHERE m.convo_id=g.convo_id AND m.status<>'left') AS count FROM atproto_chat_groups g JOIN atproto_chat_convos c ON c.id=g.convo_id WHERE g.convo_id=?1")
        .bind_refs([&D1Type::Text(id)])?.first::<Value>(None).await?;
    let Some(row) = row else { return Ok(None) };
    let mut kind = json!({"$type":"chat.bsky.convo.defs#groupConvo","name":row["name"],"createdAt":row["created_at"],"lockStatus":if row["locked"]==1 {"locked"} else {"unlocked"},"lockStatusModerationOverride":false,"memberCount":row["count"],"memberLimit":100});
    if let Some(link) = db
        .prepare("SELECT * FROM atproto_chat_join_links WHERE convo_id=?1")
        .bind_refs([&D1Type::Text(id)])?
        .first::<Value>(None)
        .await?
    {
        kind["joinLink"] = link_view(&link);
    }
    Ok(Some(kind))
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 500 && name.chars().count() <= 50
}
fn rule(value: &str) -> bool {
    matches!(value, "anyone" | "followedByOwner")
}

fn page_limit(input: &Value) -> Option<i32> {
    input["limit"]
        .as_str()
        .map_or(Some(50), |s| s.parse::<i32>().ok())
        .filter(|n| (1..=100).contains(n))
}

pub(crate) async fn handle_group(request: Request, env: &Env, method: &str) -> Result<Response> {
    let read = matches!(
        method,
        "getJoinLinkPreviews" | "listJoinRequests" | "listMutualGroups"
    );
    let write = matches!(
        method,
        "createGroup"
            | "editGroup"
            | "addMembers"
            | "removeMembers"
            | "createJoinLink"
            | "editJoinLink"
            | "enableJoinLink"
            | "disableJoinLink"
            | "requestJoin"
            | "withdrawJoinRequest"
            | "approveJoinRequest"
            | "rejectJoinRequest"
            | "updateJoinRequestsRead"
    );
    if !read && !write {
        return error("MethodNotFound", 404);
    }
    if request.method() != if read { Method::Get } else { Method::Post } {
        return error("MethodNotAllowed", 405);
    }
    let token = super::super::bearer_token(&request)?;
    let actor = if let Some(token) = token.as_deref() {
        let Some(actor) =
            super::super::atproto_session_from_token(token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" || (actor.privileged == 0 && !token.starts_with("bdbat_")) {
            return error("Forbidden", 403);
        }
        Some(actor.account_id)
    } else if method == "getJoinLinkPreviews" {
        None
    } else {
        return error("AuthenticationRequired", 401);
    };
    handle_group_for_account(request, env, method, actor.as_deref()).await
}

pub(crate) async fn handle_group_for_account(
    mut request: Request,
    env: &Env,
    method: &str,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    let read = matches!(
        method,
        "getJoinLinkPreviews" | "listJoinRequests" | "listMutualGroups"
    );
    let write = matches!(
        method,
        "createGroup"
            | "editGroup"
            | "addMembers"
            | "removeMembers"
            | "createJoinLink"
            | "editJoinLink"
            | "enableJoinLink"
            | "disableJoinLink"
            | "requestJoin"
            | "withdrawJoinRequest"
            | "approveJoinRequest"
            | "rejectJoinRequest"
            | "updateJoinRequestsRead"
    );
    if !read && !write {
        return error("MethodNotFound", 404);
    }
    if request.method() != if read { Method::Get } else { Method::Post } {
        return error("MethodNotAllowed", 405);
    }
    let viewer = account_id.unwrap_or("");
    if viewer.is_empty() && method != "getJoinLinkPreviews" {
        return error("AuthenticationRequired", 401);
    }
    if !viewer.is_empty() && !super::access_allowed(env, viewer).await? {
        return error("ChatDisabled", 403);
    }
    if write
        && !super::super::is_local(env)
        && !super::super::rate_limit_allowed(&request, env).await
    {
        return error("RateLimitExceeded", 429);
    }
    let input = if read {
        let mut v = json!({});
        for (k, x) in request.url()?.query_pairs() {
            if k == "codes" {
                if !v["codes"].is_array() {
                    v["codes"] = json!([]);
                }
                if let Some(a) = v["codes"].as_array_mut() {
                    a.push(json!(x));
                }
            } else {
                v[k.as_ref()] = json!(x);
            }
        }
        v
    } else {
        let bytes = request.bytes().await?;
        if bytes.len() > 65536 {
            return error("PayloadTooLarge", 413);
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return error("InvalidRequest", 400);
        };
        v
    };
    let db = env.d1("DB")?;
    if method == "createGroup" {
        let Some(name) = input["name"].as_str().filter(|n| valid_name(n)) else {
            return error("InvalidRequest", 400);
        };
        let Some(members) = input["members"].as_array().filter(|a| a.len() <= 100) else {
            return error("InvalidRequest", 400);
        };
        let mut ids = Vec::<String>::new();
        for m in members {
            let Some(did) = m.as_str() else {
                return error("InvalidRequest", 400);
            };
            let row=db.prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=forum_accounts.id) OR (b.target_account_id=?2 AND b.actor_account_id=forum_accounts.id))")
                .bind_refs([&D1Type::Text(did),&D1Type::Text(viewer)])?.first::<Value>(None).await?;
            let Some(id) = row.as_ref().and_then(|r| r["id"].as_str()) else {
                return error("RecipientUnavailable", 400);
            };
            if !super::recipient_allowed(env, viewer, id, true).await? {
                return error("RecipientUnavailable", 403);
            }
            if id != viewer && !ids.iter().any(|x| x == id) {
                ids.push(id.to_owned());
            }
        }
        if ids.len() >= 100 {
            return error("GroupFull", 400);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let mut statements=vec![
          db.prepare("INSERT INTO atproto_chat_convos(id,pair_key,created_by) VALUES (?1,?1,?2)").bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer)])?,
          db.prepare("INSERT INTO atproto_chat_groups(convo_id,owner_id,name) VALUES (?1,?2,?3)").bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer),&D1Type::Text(name)])?,
          db.prepare("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES (?1,?2,'accepted')").bind_refs([&D1Type::Text(&id),&D1Type::Text(viewer)])?
        ];
        for member in ids {
            statements.push(db.prepare("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES (?1,?2,'request')").bind_refs([&D1Type::Text(&id),&D1Type::Text(&member)])?);
        }
        db.batch(statements).await?;
        return response(
            json!({"convo":convo_view(env,&id,viewer).await?}),
            origin.as_deref(),
        );
    }
    if method == "getJoinLinkPreviews" {
        let Some(codes) = input["codes"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 50)
        else {
            return error("InvalidRequest", 400);
        };
        let mut previews = Vec::new();
        for c in codes {
            let Some(code) = c.as_str() else {
                return error("InvalidRequest", 400);
            };
            let row=db.prepare("SELECT l.*,g.name,a.atproto_did,a.handle,a.display_name,a.avatar_url,(SELECT COUNT(*) FROM atproto_chat_members m WHERE m.convo_id=l.convo_id AND m.status<>'left') AS count FROM atproto_chat_join_links l JOIN atproto_chat_groups g ON g.convo_id=l.convo_id JOIN forum_accounts a ON a.id=g.owner_id WHERE l.code=?1")
              .bind_refs([&D1Type::Text(code)])?.first::<Value>(None).await?;
            let Some(row) = row else {
                previews.push(
                    json!({"$type":"chat.bsky.group.defs#invalidJoinLinkPreviewView","code":code}),
                );
                continue;
            };
            if row["enabled"] != 1 {
                previews.push(
                    json!({"$type":"chat.bsky.group.defs#disabledJoinLinkPreviewView","code":code}),
                );
                continue;
            }
            let owner: Member = serde_json::from_value(row.clone())
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            let mut p = json!({"$type":"chat.bsky.group.defs#joinLinkPreviewView","code":code,"convoId":row["convo_id"],"name":row["name"],"owner":profile(&owner),"memberCount":row["count"],"memberLimit":100,"requireApproval":row["require_approval"]==1,"joinRule":row["join_rule"]});
            if let Some(v) = convo_view(env, row["convo_id"].as_str().unwrap_or(""), viewer).await?
            {
                p["convo"] = v;
            }
            previews.push(p);
        }
        return response(json!({"joinLinkPreviews":previews}), origin.as_deref());
    }
    if method == "listMutualGroups" {
        let Some(subject) = input["subject"].as_str() else {
            return error("InvalidRequest", 400);
        };
        let Some(limit) = page_limit(&input) else {
            return error("InvalidRequest", 400);
        };
        let rows=db.prepare("SELECT g.convo_id FROM atproto_chat_groups g JOIN atproto_chat_members v ON v.convo_id=g.convo_id AND v.account_id=?1 AND v.status='accepted' JOIN atproto_chat_members m ON m.convo_id=g.convo_id AND m.status='accepted' JOIN forum_accounts a ON a.id=m.account_id WHERE a.atproto_did=?2 AND g.convo_id>?3 ORDER BY g.convo_id LIMIT ?4")
          .bind_refs([&D1Type::Text(viewer),&D1Type::Text(subject),&D1Type::Text(input["cursor"].as_str().unwrap_or("")),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
        let cursor = if rows.len() > limit as usize {
            rows[limit as usize - 1]["convo_id"].as_str()
        } else {
            None
        };
        let mut views = Vec::new();
        for r in rows.iter().take(limit as usize) {
            if let Some(v) = convo_view(env, r["convo_id"].as_str().unwrap_or(""), viewer).await? {
                views.push(v);
            }
        }
        return response(json!({"convos":views,"cursor":cursor}), origin.as_deref());
    }
    if method == "requestJoin" {
        let Some(code) = input["code"].as_str() else {
            return error("InvalidRequest", 400);
        };
        let link=db.prepare("SELECT l.*,g.owner_id FROM atproto_chat_join_links l JOIN atproto_chat_groups g ON g.convo_id=l.convo_id JOIN forum_accounts owner ON owner.id=g.owner_id JOIN atproto_chat_convos c ON c.id=g.convo_id WHERE l.code=?1 AND l.enabled=1 AND c.locked=0 AND owner.status='active' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=g.owner_id) OR (b.target_account_id=?2 AND b.actor_account_id=g.owner_id)) AND (l.join_rule='anyone' OR EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=g.owner_id AND f.followed_account_id=?2))")
          .bind_refs([&D1Type::Text(code),&D1Type::Text(viewer)])?.first::<Value>(None).await?;
        let Some(link) = link else {
            return error("InvalidJoinLink", 404);
        };
        let id = link["convo_id"].as_str().unwrap_or("");
        if let Some(v) = convo_view(env, id, viewer).await? {
            return response(json!({"status":"joined","convo":v}), origin.as_deref());
        }
        if link["require_approval"] == 1 {
            db.prepare("INSERT OR IGNORE INTO atproto_chat_join_requests(convo_id,account_id) VALUES (?1,?2)").bind_refs([&D1Type::Text(id),&D1Type::Text(viewer)])?.run().await?;
            return response(json!({"status":"pending"}), origin.as_deref());
        }
        let count=db.prepare("SELECT COUNT(*) AS n FROM atproto_chat_members WHERE convo_id=?1 AND status<>'left'").bind_refs([&D1Type::Text(id)])?.first::<Value>(None).await?;
        if count.as_ref().and_then(|r| r["n"].as_i64()).unwrap_or(100) >= 100 {
            return error("GroupFull", 400);
        }
        db.prepare("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES (?1,?2,'accepted') ON CONFLICT(convo_id,account_id) DO UPDATE SET status='accepted',read_seq=0")
          .bind_refs([&D1Type::Text(id),&D1Type::Text(viewer)])?.run().await?;
        return response(
            json!({"status":"joined","convo":convo_view(env,id,viewer).await?}),
            origin.as_deref(),
        );
    }
    let Some(id) = input["convoId"].as_str() else {
        return error("InvalidRequest", 400);
    };
    let group = db
        .prepare("SELECT owner_id FROM atproto_chat_groups WHERE convo_id=?1")
        .bind_refs([&D1Type::Text(id)])?
        .first::<Value>(None)
        .await?;
    let Some(group) = group else {
        return error("ConvoNotFound", 404);
    };
    if method == "withdrawJoinRequest" {
        db.prepare("DELETE FROM atproto_chat_join_requests WHERE convo_id=?1 AND account_id=?2")
            .bind_refs([&D1Type::Text(id), &D1Type::Text(viewer)])?
            .run()
            .await?;
        return response(json!({}), origin.as_deref());
    }
    if group["owner_id"] != viewer {
        return error("Forbidden", 403);
    }
    match method {
        "editGroup" => {
            let Some(name) = input["name"].as_str().filter(|n| valid_name(n)) else {
                return error("InvalidRequest", 400);
            };
            db.prepare("UPDATE atproto_chat_groups SET name=?2 WHERE convo_id=?1")
                .bind_refs([&D1Type::Text(id), &D1Type::Text(name)])?
                .run()
                .await?;
        }
        "createJoinLink" | "editJoinLink" | "enableJoinLink" | "disableJoinLink" => {
            let existing = db
                .prepare("SELECT * FROM atproto_chat_join_links WHERE convo_id=?1")
                .bind_refs([&D1Type::Text(id)])?
                .first::<Value>(None)
                .await?;
            if method == "createJoinLink" {
                let Some(r) = input["joinRule"].as_str().filter(|r| rule(r)) else {
                    return error("InvalidRequest", 400);
                };
                if existing.is_some() {
                    return error("JoinLinkAlreadyExists", 409);
                }
                let code = uuid::Uuid::new_v4().simple().to_string();
                db.prepare("INSERT INTO atproto_chat_join_links(convo_id,code,join_rule,require_approval,enabled) VALUES (?1,?2,?3,?4,1)")
              .bind_refs([&D1Type::Text(id),&D1Type::Text(&code),&D1Type::Text(r),&D1Type::Integer(i32::from(input["requireApproval"]==true))])?.run().await?;
            } else {
                let Some(existing) = existing else {
                    return error("JoinLinkNotFound", 404);
                };
                let r = input["joinRule"]
                    .as_str()
                    .unwrap_or(existing["join_rule"].as_str().unwrap_or(""));
                if !rule(r) {
                    return error("InvalidRequest", 400);
                }
                let approval = input["requireApproval"]
                    .as_bool()
                    .unwrap_or(existing["require_approval"] == 1);
                let enabled = match method {
                    "enableJoinLink" => true,
                    "disableJoinLink" => false,
                    _ => existing["enabled"] == 1,
                };
                db.prepare("UPDATE atproto_chat_join_links SET join_rule=?2,require_approval=?3,enabled=?4 WHERE convo_id=?1")
              .bind_refs([&D1Type::Text(id),&D1Type::Text(r),&D1Type::Integer(i32::from(approval)),&D1Type::Integer(i32::from(enabled))])?.run().await?;
            }
            let row = db
                .prepare("SELECT * FROM atproto_chat_join_links WHERE convo_id=?1")
                .bind_refs([&D1Type::Text(id)])?
                .first::<Value>(None)
                .await?;
            return response(
                json!({"joinLink":row.as_ref().map(link_view)}),
                origin.as_deref(),
            );
        }
        "listJoinRequests" => {
            let Some(limit) = page_limit(&input) else {
                return error("InvalidRequest", 400);
            };
            let rows=db.prepare("SELECT a.atproto_did,a.handle,a.display_name,a.avatar_url,r.requested_at,r.account_id FROM atproto_chat_join_requests r JOIN forum_accounts a ON a.id=r.account_id WHERE r.convo_id=?1 AND r.account_id>?2 ORDER BY r.account_id LIMIT ?3")
              .bind_refs([&D1Type::Text(id),&D1Type::Text(input["cursor"].as_str().unwrap_or("")),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
            let cursor = if rows.len() > limit as usize {
                rows[limit as usize - 1]["account_id"].as_str()
            } else {
                None
            };
            let mut requests = Vec::new();
            for row in rows.iter().take(limit as usize) {
                let member: Member = serde_json::from_value(row.clone())
                    .map_err(|e| worker::Error::RustError(e.to_string()))?;
                requests.push(json!({"convoId":id,"requestedBy":profile(&member),"requestedAt":row["requested_at"]}));
            }
            return response(
                json!({"requests":requests,"cursor":cursor}),
                origin.as_deref(),
            );
        }
        "updateJoinRequestsRead" => {
            db.prepare("UPDATE atproto_chat_groups SET requests_read_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE convo_id=?1").bind_refs([&D1Type::Text(id)])?.run().await?;
            return response(json!({}), origin.as_deref());
        }
        "approveJoinRequest" | "rejectJoinRequest" => {
            let Some(did) = input["member"].as_str() else {
                return error("InvalidRequest", 400);
            };
            let row=db.prepare("SELECT r.account_id FROM atproto_chat_join_requests r JOIN forum_accounts a ON a.id=r.account_id WHERE r.convo_id=?1 AND a.atproto_did=?2 AND a.status='active'")
          .bind_refs([&D1Type::Text(id),&D1Type::Text(did)])?.first::<Value>(None).await?;
            let Some(member) = row.as_ref().and_then(|r| r["account_id"].as_str()) else {
                return error("RequestNotFound", 404);
            };
            if method == "approveJoinRequest" {
                let count=db.prepare("SELECT COUNT(*) AS n FROM atproto_chat_members WHERE convo_id=?1 AND status<>'left'").bind_refs([&D1Type::Text(id)])?.first::<Value>(None).await?;
                if count.as_ref().and_then(|r| r["n"].as_i64()).unwrap_or(100) >= 100 {
                    return error("GroupFull", 400);
                }
                db.prepare("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES (?1,?2,'accepted') ON CONFLICT(convo_id,account_id) DO UPDATE SET status='accepted'")
              .bind_refs([&D1Type::Text(id),&D1Type::Text(member)])?.run().await?;
            }
            db.prepare(
                "DELETE FROM atproto_chat_join_requests WHERE convo_id=?1 AND account_id=?2",
            )
            .bind_refs([&D1Type::Text(id), &D1Type::Text(member)])?
            .run()
            .await?;
            if method == "rejectJoinRequest" {
                return response(json!({}), origin.as_deref());
            }
        }
        "addMembers" | "removeMembers" => {
            let Some(members) = input["members"]
                .as_array()
                .filter(|a| !a.is_empty() && a.len() <= 100)
            else {
                return error("InvalidRequest", 400);
            };
            let mut statements = Vec::new();
            let mut added = Vec::new();
            for m in members {
                let Some(did) = m.as_str() else {
                    return error("InvalidRequest", 400);
                };
                let row=db.prepare("SELECT a.atproto_did,a.handle,a.display_name,a.avatar_url,a.id,(SELECT COUNT(*) FROM atproto_chat_members WHERE convo_id=?2 AND status<>'left') AS count FROM forum_accounts a WHERE a.atproto_did=?1 AND a.status='active' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?3 AND b.target_account_id=a.id) OR (b.target_account_id=?3 AND b.actor_account_id=a.id))")
              .bind_refs([&D1Type::Text(did),&D1Type::Text(id),&D1Type::Text(viewer)])?.first::<Value>(None).await?;
                let Some(row) = row else {
                    return error("RecipientUnavailable", 400);
                };
                let member = row["id"].as_str().unwrap_or("");
                if member == viewer {
                    return error("InvalidRequest", 400);
                }
                if method == "addMembers" {
                    if !super::recipient_allowed(env, viewer, member, true).await? {
                        return error("RecipientUnavailable", 403);
                    }
                    if row["count"].as_i64().unwrap_or(100) + members.len() as i64 > 100 {
                        return error("GroupFull", 400);
                    }
                    statements.push(db.prepare("INSERT INTO atproto_chat_members(convo_id,account_id,status) VALUES (?1,?2,'request') ON CONFLICT(convo_id,account_id) DO UPDATE SET status='request' WHERE status='left'")
                  .bind_refs([&D1Type::Text(id),&D1Type::Text(member)])?);
                    let m: Member = serde_json::from_value(row)
                        .map_err(|e| worker::Error::RustError(e.to_string()))?;
                    added.push(profile(&m));
                } else {
                    statements.push(db.prepare("UPDATE atproto_chat_members SET status='left' WHERE convo_id=?1 AND account_id=?2").bind_refs([&D1Type::Text(id),&D1Type::Text(member)])?);
                }
            }
            db.batch(statements).await?;
            let mut out = json!({"convo":convo_view(env,id,viewer).await?});
            if method == "addMembers" {
                out["addedMembers"] = json!(added);
            }
            return response(out, origin.as_deref());
        }
        _ => return error("MethodNotFound", 404),
    }
    response(
        json!({"convo":convo_view(env,id,viewer).await?}),
        origin.as_deref(),
    )
}

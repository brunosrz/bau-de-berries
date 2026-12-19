//! Private bookmarks and drafts share the platform account and native bookmark store.
use super::{atproto_session_from_token, bearer_token};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

fn valid_draft(draft: &Value) -> bool {
    let Some(posts) = draft["posts"].as_array() else {
        return false;
    };
    (1..=100).contains(&posts.len())
        && posts
            .iter()
            .all(|p| p["text"].as_str().is_some_and(|s| s.len() <= 10000))
        && draft.get("langs").is_none_or(|v| {
            v.as_array()
                .is_some_and(|a| a.len() <= 3 && a.iter().all(|x| x.is_string()))
        })
        && serde_json::to_vec(draft).is_ok_and(|b| b.len() <= 1_048_576)
}

#[derive(Deserialize)]
struct DraftRow {
    id: String,
    draft_json: String,
    created_at: String,
    updated_at: String,
}

#[derive(Deserialize)]
struct BookmarkRow {
    created_at: String,
    uri: String,
    cid: String,
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    handle_for_account(request, env, method, None).await
}

pub(super) async fn handle_for_account(
    mut request: Request,
    env: &Env,
    method: &str,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    let read = matches!(method, "getBookmarks" | "getDrafts");
    if request.method() != if read { Method::Get } else { Method::Post } {
        return error("MethodNotAllowed", 405);
    }
    let account = if let Some(id) = account_id {
        id.to_owned()
    } else {
        let Some(token) = bearer_token(&request)? else {
            return error("AuthenticationRequired", 401);
        };
        let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" {
            return error("AccountTakedown", 403);
        }
        actor.account_id
    };
    if !read && !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    let account = account.as_str();
    if read {
        let pairs: std::collections::BTreeMap<_, _> =
            request.url()?.query_pairs().into_owned().collect();
        let Some(limit) = pairs
            .get("limit")
            .map_or(Some(50), |s| s.parse::<i32>().ok())
            .filter(|v| (1..=100).contains(v))
        else {
            return error("InvalidRequest", 400);
        };
        let cursor = pairs.get("cursor").map_or("", String::as_str);
        if cursor.len() > 2048 {
            return error("InvalidRequest", 400);
        }
        if method == "getDrafts" {
            let rows = db.prepare("SELECT id,draft_json,created_at,updated_at FROM atproto_drafts WHERE account_id=?1 AND (?2='' OR id<?2) ORDER BY id DESC LIMIT ?3")
                .bind_refs([&D1Type::Text(account), &D1Type::Text(cursor), &D1Type::Integer(limit+1)])?
                .all().await?.results::<DraftRow>()?;
            let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].id.clone());
            let drafts: Vec<_> = rows.into_iter().take(limit as usize).map(|r| json!({
                "id":r.id,"draft":serde_json::from_str::<Value>(&r.draft_json).unwrap_or(Value::Null),
                "createdAt":r.created_at,"updatedAt":r.updated_at
            })).collect();
            return super::api_cors_response(
                Response::from_json(&json!({"drafts":drafts,"cursor":next}))?,
                origin.as_deref(),
            );
        }
        let decoded: Option<(String, String)> = if cursor.is_empty() {
            Some((String::new(), String::new()))
        } else {
            use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
            URL_SAFE_NO_PAD
                .decode(cursor)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
        };
        let Some((time, id)) = decoded else {
            return error("InvalidRequest", 400);
        };
        let rows = db.prepare("SELECT uri,cid,created_at FROM (SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AS uri,r.cid,b.created_at FROM forum_bookmarks b JOIN atproto_native_posts l ON l.post_id=b.post_id JOIN forum_posts p ON p.id=b.post_id JOIN forum_accounts a ON a.id=l.account_id JOIN atproto_repo_records r ON r.account_id=l.account_id AND r.collection='app.bsky.feed.post' AND r.rkey=l.rkey WHERE b.account_id=?1 UNION ALL SELECT uri,cid,created_at FROM atproto_federated_bookmarks WHERE account_id=?1) WHERE (?2='' OR created_at<?2 OR (created_at=?2 AND uri<?3)) ORDER BY created_at DESC,uri DESC LIMIT ?4")
            .bind_refs([&D1Type::Text(account),&D1Type::Text(&time),&D1Type::Text(&id),&D1Type::Integer(limit+1)])?
            .all().await?.results::<BookmarkRow>()?;
        let next = if rows.len() > limit as usize {
            use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
            let r = &rows[limit as usize - 1];
            Some(
                URL_SAFE_NO_PAD.encode(
                    serde_json::to_vec(&(&r.created_at, &r.uri))
                        .map_err(|e| worker::Error::RustError(e.to_string()))?,
                ),
            )
        } else {
            None
        };
        let mut bookmarks = Vec::new();
        for r in rows.into_iter().take(limit as usize) {
            let local =
                super::social_views::posts_by_uris(env, std::slice::from_ref(&r.uri), account)
                    .await?
                    .into_iter()
                    .next();
            let post = match local {
                Some(post) => Some(post),
                None => super::atproto_federation::post_view(env, &r.uri).await?,
            };
            let item = post.unwrap_or_else(
                || json!({"$type":"app.bsky.feed.defs#notFoundPost","uri":r.uri,"notFound":true}),
            );
            bookmarks.push(
                json!({"subject":{"uri":r.uri,"cid":r.cid},"item":item,"createdAt":r.created_at}),
            );
        }
        return super::api_cors_response(
            Response::from_json(&json!({"bookmarks":bookmarks,"cursor":next}))?,
            origin.as_deref(),
        );
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 1_048_576 {
        return error("PayloadTooLarge", 413);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    match method {
        "createBookmark" | "deleteBookmark" => {
            let Some(uri) = input["uri"].as_str().filter(|s| {
                crate::atproto_data::parse_at_uri(s)
                    .is_ok_and(|u| u.collection == "app.bsky.feed.post")
            }) else {
                return error("UnsupportedCollection", 400);
            };
            let row = db.prepare("SELECT l.post_id,r.cid FROM atproto_native_posts l JOIN forum_accounts a ON a.id=l.account_id JOIN atproto_repo_records r ON r.account_id=l.account_id AND r.rkey=l.rkey AND r.collection='app.bsky.feed.post' WHERE 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey=?1")
                .bind_refs([&D1Type::Text(uri)])?.first::<serde_json::Value>(None).await?;
            if let Some(row) = row {
                let post = row["post_id"].as_str().unwrap_or("");
                if method == "createBookmark" {
                    if input["cid"] != row["cid"] {
                        return error("InvalidRequest", 400);
                    }
                    if super::social_views::thread(env, uri, account, 0, 0)
                        .await?
                        .is_none()
                    {
                        return error("NotFound", 400);
                    }
                    db.prepare(
                        "INSERT OR IGNORE INTO forum_bookmarks(account_id,post_id) VALUES (?1,?2)",
                    )
                    .bind_refs([&D1Type::Text(account), &D1Type::Text(post)])?
                    .run()
                    .await?;
                } else {
                    db.prepare("DELETE FROM forum_bookmarks WHERE account_id=?1 AND post_id=?2")
                        .bind_refs([&D1Type::Text(account), &D1Type::Text(post)])?
                        .run()
                        .await?;
                }
            } else if method == "createBookmark" {
                let Some(post) = super::atproto_federation::post_view(env, uri).await? else {
                    return error("NotFound", 400);
                };
                let Some(cid) = input["cid"]
                    .as_str()
                    .filter(|cid| post["cid"].as_str() == Some(cid))
                else {
                    return error("InvalidRequest", 400);
                };
                db.prepare("INSERT OR IGNORE INTO atproto_federated_bookmarks(account_id,uri,cid) VALUES (?1,?2,?3)")
                    .bind_refs([&D1Type::Text(account), &D1Type::Text(uri), &D1Type::Text(cid)])?.run().await?;
            } else {
                db.prepare(
                    "DELETE FROM atproto_federated_bookmarks WHERE account_id=?1 AND uri=?2",
                )
                .bind_refs([&D1Type::Text(account), &D1Type::Text(uri)])?
                .run()
                .await?;
            }
        }
        "createDraft" | "updateDraft" => {
            let (draft, id) = if method == "updateDraft" {
                (&input["draft"]["draft"], input["draft"]["id"].as_str())
            } else {
                (&input["draft"], None)
            };
            if !valid_draft(draft) {
                return error("InvalidRequest", 400);
            }
            let value = serde_json::to_string(draft)
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            if method == "updateDraft" {
                let Some(id) = id.filter(|s| crate::atproto_repo::valid_tid(s)) else {
                    return error("InvalidRequest", 400);
                };
                db.prepare("UPDATE atproto_drafts SET draft_json=?3,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE account_id=?1 AND id=?2")
                    .bind_refs([&D1Type::Text(account),&D1Type::Text(id),&D1Type::Text(&value)])?.run().await?;
            } else {
                let clock = uuid::Uuid::new_v4().as_u128() as u16;
                let Some(id) = super::atproto_records_worker::tid(
                    worker::Date::now().as_millis() * 1000,
                    "",
                    clock,
                ) else {
                    return error("InvalidRequest", 400);
                };
                let result=db.prepare("INSERT INTO atproto_drafts(account_id,id,draft_json,created_at,updated_at) SELECT ?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE (SELECT COUNT(*) FROM atproto_drafts WHERE account_id=?1)<100")
                    .bind_refs([&D1Type::Text(account),&D1Type::Text(&id),&D1Type::Text(&value)])?.run().await?;
                if result.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
                    return error("DraftLimitReached", 400);
                }
                return super::api_cors_response(
                    Response::from_json(&json!({"id":id}))?,
                    origin.as_deref(),
                );
            }
        }
        "deleteDraft" => {
            let Some(id) = input["id"]
                .as_str()
                .filter(|s| crate::atproto_repo::valid_tid(s))
            else {
                return error("InvalidRequest", 400);
            };
            db.prepare("DELETE FROM atproto_drafts WHERE account_id=?1 AND id=?2")
                .bind_refs([&D1Type::Text(account), &D1Type::Text(id)])?
                .run()
                .await?;
        }
        _ => return error("NotFound", 404),
    }
    super::api_cors_response(Response::empty()?, origin.as_deref())
}

pub(super) async fn mute_thread(request: Request, env: &Env, enabled: bool) -> Result<Response> {
    mute_thread_for_account(request, env, enabled, None).await
}

pub(super) async fn mute_thread_for_account(
    mut request: Request,
    env: &Env,
    enabled: bool,
    account: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    let account_id = if let Some(id) = account {
        id.to_owned()
    } else {
        let Some(token) = bearer_token(&request)? else {
            return error("AuthenticationRequired", 401);
        };
        let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" {
            return error("AccountTakedown", 403);
        }
        actor.account_id
    };
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return error("PayloadTooLarge", 413);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(uri) = input["root"].as_str().filter(|s| {
        crate::atproto_data::parse_at_uri(s).is_ok_and(|u| u.collection == "app.bsky.feed.post")
    }) else {
        return error("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    let post: Option<String>=db.prepare("SELECT l.post_id FROM atproto_native_posts l JOIN forum_accounts a ON a.id=l.account_id JOIN forum_posts p ON p.id=l.post_id WHERE 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey=?1 AND p.status='published' UNION ALL SELECT p.id AS post_id FROM forum_posts p JOIN forum_accounts a ON a.id=p.author_account_id WHERE p.status='published' AND a.status='active' AND 'at://' || a.atproto_did || '/app.bsky.feed.post/' || p.id=?1 LIMIT 1")
        .bind_refs([&D1Type::Text(uri)])?.first(Some("post_id")).await?;
    if let Some(post) = post {
        let sql = if enabled {
            "INSERT OR IGNORE INTO atproto_thread_mutes(account_id,post_id) VALUES (?1,?2)"
        } else {
            "DELETE FROM atproto_thread_mutes WHERE account_id=?1 AND post_id=?2"
        };
        db.prepare(sql)
            .bind_refs([&D1Type::Text(&account_id), &D1Type::Text(&post)])?
            .run()
            .await?;
    } else if enabled {
        return error("NotFound", 400);
    }
    super::api_cors_response(Response::empty()?, origin.as_deref())
}

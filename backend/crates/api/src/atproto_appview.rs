//! Public AppView projections over the shared social data and signed records.
use super::{atproto_session_from_token, bearer_token, request_origin_allowed};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Post {
    uri: String,
    cid: String,
    value_json: String,
    did: String,
    handle: String,
    display_name: String,
    avatar: Option<String>,
    indexed_at: String,
    id: String,
    likes: i64,
    replies: i64,
    reposts: i64,
    quotes: i64,
}

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error": name, "message": name}))?.with_status(status))
}

fn view(post: &Post) -> Result<Value> {
    let record: Value = serde_json::from_str(&post.value_json)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut author = json!({"did":post.did, "handle":format!("{}.social.baudeberries.com",post.handle), "displayName":post.display_name});
    if let Some(avatar) = &post.avatar {
        author["avatar"] = json!(avatar);
    }
    Ok(
        json!({"uri":post.uri, "cid":post.cid, "author":author, "record":record,
        "indexedAt":post.indexed_at, "likeCount":post.likes, "replyCount":post.replies,
        "repostCount":post.reposts, "quoteCount":post.quotes}),
    )
}

pub async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let pairs: Vec<(String, String)> = request.url()?.query_pairs().into_owned().collect();
    let params: BTreeMap<_, _> = pairs.iter().cloned().collect();
    let viewer = if let Some(token) = bearer_token(&request)? {
        let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        Some(session.account_id)
    } else {
        None
    };
    if method == "getTimeline" && viewer.is_none() {
        return error("AuthenticationRequired", 401);
    }
    let limit = params
        .get("limit")
        .map_or(Some(50), |n| n.parse::<u32>().ok())
        .filter(|n| (1..=100).contains(n));
    let Some(limit) = limit else {
        return error("InvalidRequest", 400);
    };
    let uris: Vec<_> = pairs
        .iter()
        .filter(|(key, _)| key == "uris")
        .map(|(_, v)| v.clone())
        .collect();
    if method == "getPosts" && (uris.is_empty() || uris.len() > 25) {
        return error("InvalidRequest", 400);
    }
    if method == "getAuthorFeed" && !params.contains_key("actor") {
        return error("InvalidRequest", 400);
    }
    if method == "searchPosts"
        && params
            .get("q")
            .is_none_or(|q| q.trim().is_empty() || q.len() > 1000)
    {
        return error("InvalidRequest", 400);
    }
    let cursor: Option<(String, String)> = match params.get("cursor") {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
        {
            Some(cursor) => Some(cursor),
            None => return error("InvalidRequest", 400),
        },
        None => None,
    };
    let cursor_time = cursor.as_ref().map_or("", |c| c.0.as_str());
    let cursor_id = cursor.as_ref().map_or("", |c| c.1.as_str());
    let uri_json =
        serde_json::to_string(&uris).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let db = env.d1("DB")?;
    let sql = "SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AS uri, r.cid, r.value_json, a.atproto_did AS did, a.handle, a.display_name, a.avatar_url AS avatar, strftime('%Y-%m-%dT%H:%M:%fZ', p.published_at) AS indexed_at, p.id, (SELECT COUNT(*) FROM forum_reactions x WHERE x.post_id = p.id) AS likes, (SELECT COUNT(*) FROM forum_comments x WHERE x.post_id = p.id AND x.status = 'published') AS replies, (SELECT COUNT(*) FROM forum_reposts x WHERE x.post_id = p.id) AS reposts, (SELECT COUNT(*) FROM forum_posts x WHERE x.quote_post_id = p.id AND x.status = 'published') AS quotes FROM atproto_native_posts l JOIN forum_posts p ON p.id = l.post_id JOIN forum_accounts a ON a.id = l.account_id JOIN atproto_repo_records r ON r.account_id = l.account_id AND r.rkey = l.rkey AND r.collection = 'app.bsky.feed.post' WHERE p.status = 'published' AND a.status = 'active' AND (?1 = '' OR NOT EXISTS (SELECT 1 FROM forum_blocks b WHERE (b.actor_account_id = ?1 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?1))) AND (?2 <> 'getPosts' OR ('at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey) IN (SELECT value FROM json_each(?3))) AND (?2 <> 'getAuthorFeed' OR a.atproto_did = ?4 OR a.handle = ?4 OR a.handle || '.social.baudeberries.com' = ?4) AND (?2 <> 'getTimeline' OR a.id = ?1 OR EXISTS (SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?1 AND f.followed_account_id = a.id)) AND (?2 <> 'searchPosts' OR instr(lower(p.title || ' ' || p.body_markdown), lower(?5)) > 0) AND (?6 = '' OR p.published_at < ?6 OR (p.published_at = ?6 AND p.id < ?7)) ORDER BY p.published_at DESC, p.id DESC LIMIT ?8";
    let rows = db
        .prepare(sql)
        .bind_refs([
            &D1Type::Text(viewer.as_deref().unwrap_or("")),
            &D1Type::Text(method),
            &D1Type::Text(&uri_json),
            &D1Type::Text(params.get("actor").map_or("", String::as_str)),
            &D1Type::Text(params.get("q").map_or("", String::as_str)),
            &D1Type::Text(cursor_time),
            &D1Type::Text(cursor_id),
            &D1Type::Integer(limit as i32 + 1),
        ])?
        .all()
        .await?
        .results::<Post>()?;
    let has_more = rows.len() > limit as usize;
    let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
    let next = if has_more {
        rows.last().map(|p| {
            // SQLite's native timestamp is used for the keyset comparison.
            let time = p
                .indexed_at
                .replace('T', " ")
                .trim_end_matches('Z')
                .trim_end_matches(".000")
                .to_owned();
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&(time, &p.id)).unwrap_or_default())
        })
    } else {
        None
    };
    let posts = rows.iter().map(view).collect::<Result<Vec<_>>>()?;
    let output = match method {
        "getPosts" => json!({"posts":posts}),
        "searchPosts" => json!({"posts":posts,"cursor":next}),
        _ => {
            json!({"feed":posts.into_iter().map(|post| json!({"post":post})).collect::<Vec<_>>(),"cursor":next})
        }
    };
    super::api_cors_response(Response::from_json(&output)?, origin.as_deref())
}

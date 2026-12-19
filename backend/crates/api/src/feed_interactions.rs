//! Feed feedback. Store only bounded event aggregates, never arbitrary client payloads.
#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
use serde_json::{Value, json};
#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
use worker::{D1Type, Env, Method, Request, Response, Result};

const EVENTS: &[&str] = &[
    "requestLess",
    "requestMore",
    "clickthroughItem",
    "clickthroughAuthor",
    "clickthroughReposter",
    "clickthroughEmbed",
    "interactionSeen",
    "interactionLike",
    "interactionRepost",
    "interactionReply",
    "interactionQuote",
    "interactionShare",
    "interactionFollow",
    "interactionUnspecced",
];

fn valid_event(value: &str) -> bool {
    value
        .strip_prefix("app.bsky.feed.defs#")
        .is_some_and(|e| EVENTS.contains(&e))
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn handle(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let fail = |name: &str, status| {
        super::api_cors_response(
            Response::from_json(&json!({"error":name}))?.with_status(status),
            origin.as_deref(),
        )
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return fail("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return fail("InvalidToken", 401);
    };
    if actor.status != "active" {
        return fail("AccountTakedown", 403);
    }
    if token.starts_with("bdbat_") {
        let hash = super::hash_token(&token);
        let grant = env
            .d1("DB")?
            .prepare("SELECT scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0")
            .bind_refs([&D1Type::Text(&hash)])?
            .first::<Value>(None)
            .await?;
        if !grant
            .as_ref()
            .and_then(|g| g["scope"].as_str())
            .is_some_and(|scope| scope.split_whitespace().any(|s| s == "transition:generic"))
        {
            return fail("InsufficientScope", 403);
        }
    } else if actor.privileged != 1 {
        return fail("Forbidden", 403);
    }
    handle_for_account(request, env, &actor.account_id).await
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn handle_for_account(
    mut request: Request,
    env: &Env,
    account_id: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let fail = |name: &str, status| {
        super::api_cors_response(
            Response::from_json(&json!({"error":name}))?.with_status(status),
            origin.as_deref(),
        )
    };
    let bytes = request.bytes().await?;
    if bytes.len() > 65536 {
        return fail("PayloadTooLarge", 413);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return fail("InvalidRequest", 400);
    };
    let feed = input["feed"].as_str().unwrap_or("");
    if !feed.is_empty()
        && !crate::atproto_data::parse_at_uri(feed)
            .is_ok_and(|p| p.collection == "app.bsky.feed.generator")
    {
        return fail("InvalidFeed", 400);
    }
    let db = env.d1("DB")?;
    if !feed.is_empty() {
        let exists = db.prepare("SELECT 1 AS found FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE a.status='active' AND r.collection='app.bsky.feed.generator' AND ('at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey)=?1 AND json_extract(r.value_json,'$.did')='did:web:api.baudeberries.com'")
            .bind_refs([&D1Type::Text(feed)])?.first::<Value>(None).await?;
        if exists.is_none() {
            return fail("UnknownFeed", 400);
        }
    }
    let Some(items) = input["interactions"].as_array().filter(|a| a.len() <= 100) else {
        return fail("InvalidRequest", 400);
    };
    let mut rows = Vec::new();
    for item in items {
        let (Some(uri), Some(event)) = (item["item"].as_str(), item["event"].as_str()) else {
            return fail("InvalidRequest", 400);
        };
        if !valid_event(event)
            || !crate::atproto_data::parse_at_uri(uri)
                .is_ok_and(|p| p.collection == "app.bsky.feed.post")
            || item["reqId"].as_str().is_some_and(|v| v.len() > 100)
            || item["feedContext"].as_str().is_some_and(|v| v.len() > 2000)
            || item["viewContext"].as_str().is_some_and(|v| v.len() > 64)
        {
            return fail("InvalidRequest", 400);
        }
        rows.push(json!({"item":uri,"event":event}));
    }
    let encoded =
        serde_json::to_string(&rows).map_err(|e| worker::Error::RustError(e.to_string()))?;
    // Only retain feedback for publicly indexed posts. Unknown items are ignored.
    db.batch(vec![
      db.prepare("DELETE FROM atproto_feed_interactions WHERE account_id=?1 AND feed=?2 AND EXISTS(
        SELECT 1 FROM json_each(?3) j WHERE json_extract(j.value,'$.item')=atproto_feed_interactions.item AND (
        (json_extract(j.value,'$.event')='app.bsky.feed.defs#requestMore' AND atproto_feed_interactions.event='app.bsky.feed.defs#requestLess') OR
        (json_extract(j.value,'$.event')='app.bsky.feed.defs#requestLess' AND atproto_feed_interactions.event='app.bsky.feed.defs#requestMore')))")
        .bind_refs([&D1Type::Text(account_id), &D1Type::Text(feed), &D1Type::Text(&encoded)])?,
      db.prepare("INSERT INTO atproto_feed_interactions(account_id,feed,item,event)
      SELECT ?1,?2,json_extract(j.value,'$.item'),json_extract(j.value,'$.event') FROM json_each(?3) j
      WHERE EXISTS(SELECT 1 FROM atproto_native_posts n JOIN forum_posts p ON p.id=n.post_id JOIN forum_accounts a ON a.id=n.account_id WHERE p.status='published' AND a.status='active' AND ('at://' || a.atproto_did || '/app.bsky.feed.post/' || n.rkey)=json_extract(j.value,'$.item'))
      ON CONFLICT(account_id,feed,item,event) DO UPDATE SET count=MIN(count+1,1000),updated_at=CURRENT_TIMESTAMP")
      .bind_refs([&D1Type::Text(account_id),&D1Type::Text(feed),&D1Type::Text(&encoded)])?,
    ]).await?;
    super::api_cors_response(Response::from_json(&json!({}))?, origin.as_deref())
}

#[cfg(test)]
mod tests {
    #[test]
    fn feedback_events_are_allowlisted() {
        assert!(super::valid_event("app.bsky.feed.defs#requestLess"));
        assert!(!super::valid_event("requestLess"));
        assert!(!super::valid_event("app.bsky.feed.defs#unknown"));
    }
}

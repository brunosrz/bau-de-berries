//! Notification views projected from the platform's notification and signed record stores.
use super::{atproto_session_from_token, bearer_token};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Notification {
    id: String,
    created_at: String,
    indexed_ms: i64,
    is_read: i64,
    reason: String,
    uri: String,
    cid: String,
    value_json: String,
    did: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    subject: Option<String>,
}

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

pub(super) async fn activity(request: Request, env: &Env, put: bool) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if request.method() != if put { Method::Post } else { Method::Get } {
        return error("MethodNotAllowed", 405);
    }
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" {
        return error("AccountTakedown", 403);
    }
    activity_for_account(request, env, put, &actor.account_id).await
}

pub(super) async fn activity_for_account(
    mut request: Request,
    env: &Env,
    put: bool,
    account_id: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() != if put { Method::Post } else { Method::Get } {
        return error("MethodNotAllowed", 405);
    }
    if put && !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    let output = if put {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Input {
            subject: String,
            activity_subscription: Subscription,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Subscription {
            post: bool,
            reply: bool,
        }
        if request
            .headers()
            .get("Content-Length")?
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|v| v > 4096)
        {
            return error("InvalidRequest", 400);
        }
        let bytes = request.bytes().await?;
        let Ok(input) = serde_json::from_slice::<Input>(&bytes) else {
            return error("InvalidRequest", 400);
        };
        if bytes.len() > 4096 {
            return error("InvalidRequest", 400);
        }
        #[derive(Deserialize)]
        struct Subject {
            id: String,
        }
        let subject = db.prepare("SELECT a.id FROM forum_accounts a WHERE a.atproto_did=?1 AND a.status='active' AND a.id<>?2 AND EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?2 AND f.followed_account_id=a.id) AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=a.id) OR (b.actor_account_id=a.id AND b.target_account_id=?2))")
            .bind_refs([&worker::D1Type::Text(&input.subject), &worker::D1Type::Text(account_id)])?
            .first::<Subject>(None).await?;
        let Some(subject) = subject else {
            return error("InvalidSubject", 400);
        };
        let post = i32::from(input.activity_subscription.post);
        let reply = i32::from(input.activity_subscription.reply);
        if post != 0 || reply != 0 {
            let declaration = super::social_chat::declaration(
                env,
                &subject.id,
                "app.bsky.notification.declaration",
            )
            .await?;
            match declaration["allowSubscriptions"]
                .as_str()
                .unwrap_or("followers")
            {
                "followers" => {}
                "mutuals" => {
                    let mutual = db.prepare("SELECT 1 AS found FROM forum_follows WHERE follower_account_id=?1 AND followed_account_id=?2")
                        .bind_refs([&worker::D1Type::Text(&subject.id), &worker::D1Type::Text(account_id)])?
                        .first::<i32>(Some("found")).await?;
                    if mutual.is_none() {
                        return error("SubscriptionsDisabled", 403);
                    }
                }
                _ => return error("SubscriptionsDisabled", 403),
            }
        }
        if post == 0 && reply == 0 {
            db.prepare(
                "DELETE FROM atproto_activity_subscriptions WHERE account_id=?1 AND subject_id=?2",
            )
            .bind_refs([
                &worker::D1Type::Text(account_id),
                &worker::D1Type::Text(&subject.id),
            ])?
            .run()
            .await?;
        } else {
            db.prepare("INSERT INTO atproto_activity_subscriptions(account_id,subject_id,posts,replies) VALUES (?1,?2,?3,?4) ON CONFLICT(account_id,subject_id) DO UPDATE SET posts=excluded.posts,replies=excluded.replies")
                .bind_refs([&worker::D1Type::Text(account_id), &worker::D1Type::Text(&subject.id), &worker::D1Type::Integer(post), &worker::D1Type::Integer(reply)])?.run().await?;
        }
        json!({"subject":input.subject,"activitySubscription":{"post":post!=0,"reply":reply!=0}})
    } else {
        let params: BTreeMap<_, _> = request.url()?.query_pairs().into_owned().collect();
        let Some(limit) = params
            .get("limit")
            .map_or(Some(50), |v| v.parse::<i32>().ok())
            .filter(|v| (1..=100).contains(v))
        else {
            return error("InvalidRequest", 400);
        };
        let cursor = params.get("cursor").map_or("", String::as_str);
        #[derive(Deserialize)]
        struct Subject {
            did: String,
            handle: String,
            display_name: String,
            avatar_url: Option<String>,
        }
        let rows = db.prepare("SELECT a.atproto_did AS did,a.handle,a.display_name,a.avatar_url FROM atproto_activity_subscriptions s JOIN forum_accounts a ON a.id=s.subject_id WHERE s.account_id=?1 AND a.status='active' AND a.atproto_did>?2 AND EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=a.id) ORDER BY a.atproto_did LIMIT ?3")
            .bind_refs([&worker::D1Type::Text(account_id), &worker::D1Type::Text(cursor), &worker::D1Type::Integer(limit+1)])?
            .all().await?.results::<Subject>()?;
        let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].did.clone());
        let subjects:Vec<_> = rows.into_iter().take(limit as usize).map(|s| {
            let mut v=json!({"did":s.did,"handle":format!("{}.social.baudeberries.com",s.handle),"displayName":s.display_name});
            if let Some(avatar)=s.avatar_url { v["avatar"]=json!(avatar); }
            v
        }).collect();
        json!({"subscriptions":subjects,"cursor":next})
    };
    super::api_cors_response(Response::from_json(&output)?, origin.as_deref())
}

pub(super) async fn list(request: Request, env: &Env) -> Result<Response> {
    list_mode(request, env, false).await
}

pub(super) async fn grouped(request: Request, env: &Env) -> Result<Response> {
    list_mode(request, env, true).await
}

fn notification_group_key(n: &Notification) -> String {
    match n.reason.as_str() {
        "like" | "repost" => format!("{}:{}", n.reason, n.subject.as_deref().unwrap_or(&n.uri)),
        "follow" | "subscribed-post" => n.reason.clone(),
        _ => format!("{}:{}", n.reason, n.id),
    }
}

fn notification_group(rows: &[&Notification]) -> serde_json::Value {
    let first = &rows[0];
    let kind = match first.reason.as_str() {
        "like" | "repost" => {
            let items: Vec<_> = rows.iter().map(|n| json!({"actor":n.did})).collect();
            json!({"$type":format!("app.bsky.notification.getGroupedNotifications#{}Group",first.reason),
              "post":first.subject.as_ref().unwrap_or(&first.uri),"items":items})
        }
        "follow" => json!({"$type":"app.bsky.notification.getGroupedNotifications#followGroup",
            "items":rows.iter().map(|n|json!({"actor":n.did})).collect::<Vec<_>>() }),
        "subscribed-post" => {
            json!({"$type":"app.bsky.notification.getGroupedNotifications#subscribedPostGroup",
            "items":rows.iter().map(|n|json!({"actor":n.did,"post":n.uri})).collect::<Vec<_>>() })
        }
        "reply" if first.subject.is_some() => {
            json!({"$type":"app.bsky.notification.getGroupedNotifications#replyNotification",
            "post":first.uri,"parent":first.subject})
        }
        _ => {
            json!({"$type":"app.bsky.notification.getGroupedNotifications#mentionNotification","post":first.uri})
        }
    };
    json!({"id":first.id,"isRead":rows.iter().all(|n|n.is_read!=0),
        "indexedAt":first.created_at.replace(' ',"T")+"Z","count":rows.len(),"kind":kind})
}

async fn list_mode(request: Request, env: &Env, grouped: bool) -> Result<Response> {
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
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" {
        return error("AccountTakedown", 403);
    }
    let pairs: Vec<(String, String)> = request.url()?.query_pairs().into_owned().collect();
    let params: BTreeMap<_, _> = pairs.iter().cloned().collect();
    if params.contains_key("seenAt") {
        return error("InvalidRequest", 400);
    }
    let Some(limit) = params
        .get("limit")
        .map_or(Some(50), |s| s.parse::<i32>().ok())
        .filter(|n| (1..=100).contains(n))
    else {
        return error("InvalidRequest", 400);
    };
    let feed = if grouped {
        params.get("feed").map_or("all", String::as_str)
    } else {
        "all"
    };
    if !matches!(
        feed,
        "all" | "people-i-follow" | "conversations" | "followers" | "activity"
    ) {
        return error("InvalidRequest", 400);
    }
    let limit = if grouped {
        if !params.contains_key("limit") {
            30
        } else {
            limit
        }
    } else {
        limit
    };
    if grouped && limit > 50 {
        return error("InvalidRequest", 400);
    }
    let cursor: (String, String) = match params.get("cursor") {
        Some(c) if c.len() <= 1024 => match URL_SAFE_NO_PAD
            .decode(c)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        {
            Some(v) => v,
            None => return error("InvalidRequest", 400),
        },
        Some(_) => return error("InvalidRequest", 400),
        None => (String::new(), String::new()),
    };
    let reasons: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "reasons")
        .map(|(_, v)| v)
        .collect();
    let reasons =
        serde_json::to_string(&reasons).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let sql="WITH events AS (
      SELECT n.*, a.atproto_did AS did, a.handle,a.display_name,a.avatar_url,
       CASE n.kind WHEN 'follow' THEN 'app.bsky.graph.follow' WHEN 'reaction' THEN 'app.bsky.feed.like'
         WHEN 'repost' THEN 'app.bsky.feed.repost' ELSE 'app.bsky.feed.post' END AS collection,
       CASE n.kind WHEN 'follow' THEN f.rkey WHEN 'reaction' THEN e.rkey WHEN 'repost' THEN e.rkey
         WHEN 'subscribed-post' THEN COALESCE(c.rkey,sp.rkey) ELSE c.rkey END AS rkey,
       CASE n.kind WHEN 'reaction' THEN 'like' WHEN 'comment' THEN 'reply' ELSE n.kind END AS reason,
       'at://' || pa.atproto_did || '/app.bsky.feed.post/' || p.rkey AS subject
      FROM atproto_visible_notifications n JOIN forum_accounts a ON a.id=n.actor_account_id
      LEFT JOIN atproto_native_follows f ON f.account_id=n.actor_account_id AND f.target_id=n.recipient_account_id
      LEFT JOIN atproto_native_engagement e ON e.account_id=n.actor_account_id AND e.post_id=n.post_id
        AND e.kind=CASE n.kind WHEN 'reaction' THEN 'like' WHEN 'repost' THEN 'repost' ELSE '' END
      LEFT JOIN atproto_native_comments c ON c.comment_id=n.comment_id AND c.account_id=n.actor_account_id
      LEFT JOIN atproto_native_posts sp ON sp.post_id=n.post_id AND sp.account_id=n.actor_account_id
      LEFT JOIN forum_comments nc ON nc.id=n.comment_id
      LEFT JOIN atproto_native_posts p ON p.post_id=COALESCE(n.post_id,nc.post_id)
      LEFT JOIN forum_accounts pa ON pa.id=p.account_id
      WHERE n.recipient_account_id=?1 AND a.status='active' AND n.kind IN ('follow','reaction','repost','comment','mention','subscribed-post')
       AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE
        (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.actor_account_id=a.id AND b.target_account_id=?1))
    ) SELECT n.id,n.created_at,CAST((julianday(n.created_at)-2440587.5)*86400000 AS INTEGER) AS indexed_ms,CASE WHEN n.read_at IS NOT NULL OR julianday(n.created_at)<=julianday(
        COALESCE((SELECT seen_at FROM atproto_notification_state WHERE account_id=?1),'1970-01-01')) THEN 1 ELSE 0 END AS is_read,
      n.reason,'at://' || n.did || '/' || n.collection || '/' || n.rkey AS uri,r.cid,r.value_json,
      n.did,n.handle,n.display_name,n.avatar_url,n.subject
      FROM events n JOIN atproto_visible_repo_records r ON r.account_id=n.actor_account_id AND r.collection=n.collection AND r.rkey=n.rkey
      WHERE (?2='' OR n.created_at<?2 OR (n.created_at=?2 AND n.id<?3))
       AND (json_array_length(?4)=0 OR n.reason IN (SELECT value FROM json_each(?4)))
       AND (?6='all' OR (?6='followers' AND n.reason='follow')
         OR (?6='conversations' AND n.reason IN ('reply','mention'))
         OR (?6='activity' AND n.reason='subscribed-post')
         OR (?6='people-i-follow' AND EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=n.actor_account_id)))
      ORDER BY n.created_at DESC,n.id DESC LIMIT ?5";
    let rows = env
        .d1("DB")?
        .prepare(sql)
        .bind_refs([
            &D1Type::Text(&actor.account_id),
            &D1Type::Text(&cursor.0),
            &D1Type::Text(&cursor.1),
            &D1Type::Text(&reasons),
            &D1Type::Integer(if grouped { 501 } else { limit + 1 }),
            &D1Type::Text(feed),
        ])?
        .all()
        .await?
        .results::<Notification>()?;
    if grouped {
        let items: Vec<_> = rows
            .iter()
            .map(|row| crate::notification_grouping::Item {
                key: notification_group_key(row),
                indexed_ms: row.indexed_ms,
                groupable: crate::notification_grouping::groupable(&row.reason, feed),
            })
            .collect();
        let page = crate::notification_grouping::group(
            &items,
            limit as usize,
            worker::Date::now().as_millis() as i64,
        );
        let consumed = page.consumed;
        let groups: Vec<_> = page
            .groups
            .iter()
            .map(|indices| {
                let members: Vec<_> = indices.iter().map(|&i| &rows[i]).collect();
                notification_group(&members)
            })
            .collect();
        let next = if consumed < rows.len() && consumed > 0 {
            let row = &rows[consumed - 1];
            Some(
                URL_SAFE_NO_PAD.encode(
                    serde_json::to_vec(&(&row.created_at, &row.id))
                        .map_err(|e| worker::Error::RustError(e.to_string()))?,
                ),
            )
        } else {
            None
        };
        let mut result = super::api_cors_response(
            Response::from_json(&json!({"groups":groups,"cursor":next}))?,
            origin.as_deref(),
        )?;
        result
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        return Ok(result);
    }
    let next = if rows.len() > limit as usize {
        let row = &rows[limit as usize - 1];
        Some(
            URL_SAFE_NO_PAD.encode(
                serde_json::to_vec(&(&row.created_at, &row.id))
                    .map_err(|e| worker::Error::RustError(e.to_string()))?,
            ),
        )
    } else {
        None
    };
    let notifications:Vec<_>=rows.into_iter().take(limit as usize).map(|n| {
        let mut author=json!({"did":n.did,"handle":format!("{}.social.baudeberries.com",n.handle),"displayName":n.display_name});
        if let Some(avatar)=n.avatar_url { author["avatar"]=json!(avatar); }
        let mut value=json!({"uri":n.uri,"cid":n.cid,"author":author,"reason":n.reason,
            "record":serde_json::from_str::<serde_json::Value>(&n.value_json).unwrap_or(serde_json::Value::Null),
            "isRead":n.is_read!=0,"indexedAt":n.created_at.replace(' ',"T")+"Z"});
        if let Some(subject)=n.subject { value["reasonSubject"]=json!(subject); }
        value
    }).collect();
    let mut response = super::api_cors_response(
        Response::from_json(&json!({"notifications":notifications,"cursor":next}))?,
        origin.as_deref(),
    )?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

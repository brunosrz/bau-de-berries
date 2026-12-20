//! Feed generator metadata and local feed algorithms over signed records.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

const SERVICE_DID: &str = "did:web:api.baudeberries.com";
fn fail(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}
fn generator_view(row: &Value) -> Result<Value> {
    let record: Value = serde_json::from_str(row["value_json"].as_str().unwrap_or(""))
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut creator = json!({"did":row["did"],"handle":format!("{}.social.baudeberries.com",row["handle"].as_str().unwrap_or("")),"displayName":row["display_name"]});
    if !row["avatar_url"].is_null() {
        creator["avatar"] = row["avatar_url"].clone();
    }
    let mut view = json!({"uri":row["uri"],"cid":row["cid"],"did":record["did"],"creator":creator,
      "displayName":record["displayName"],"indexedAt":row["created_at"],"likeCount":row["likes"]});
    for key in [
        "description",
        "descriptionFacets",
        "contentMode",
        "acceptsInteractions",
    ] {
        if let Some(value) = record.get(key) {
            view[key] = value.clone();
        }
    }
    Ok(view)
}
pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    handle_for_account(request, env, method, None).await
}

pub(super) async fn handle_for_account(
    request: Request,
    env: &Env,
    method: &str,
    account: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return fail("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    let pairs: Vec<(String, String)> = request.url()?.query_pairs().into_owned().collect();
    let params: BTreeMap<_, _> = pairs.iter().cloned().collect();
    let limit = params
        .get("limit")
        .map_or(
            Some(if method.starts_with("getSuggestedFeeds") {
                10
            } else {
                50
            }),
            |v| v.parse::<i32>().ok(),
        )
        .filter(|v| {
            (1..=if method.starts_with("getSuggestedFeeds") {
                25
            } else {
                100
            })
                .contains(v)
        });
    let Some(limit) = limit else {
        return fail("InvalidRequest", 400);
    };
    let mut viewer = account.unwrap_or_default().to_owned();
    if account.is_none()
        && let Some(token) = super::bearer_token(&request)?
    {
        let Some(actor) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return fail("InvalidToken", 401);
        };
        if actor.status != "active" {
            return fail("AccountTakedown", 403);
        }
        viewer = actor.account_id;
    }
    if method == "getSuggestedFeedsSkeleton"
        && let Some(did) = params.get("viewer")
    {
        let actor = if viewer.is_empty() {
            None
        } else {
            env.d1("DB")?
                .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
                .bind_refs([&D1Type::Text(&viewer)])?
                .first::<Value>(None)
                .await?
        };
        if actor.as_ref().and_then(|a| a["atproto_did"].as_str()) != Some(did.as_str()) {
            return fail("Forbidden", 403);
        }
    }
    let db = env.d1("DB")?;
    let base = "SELECT 'at://' || a.atproto_did || '/app.bsky.feed.generator/' || r.rkey AS uri,r.cid,r.value_json,a.atproto_did AS did,a.handle,a.display_name,a.avatar_url,strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at) AS created_at,(SELECT COUNT(*) FROM atproto_visible_repo_records l WHERE l.collection='app.bsky.feed.like' AND json_extract(l.value_json,'$.subject.uri')='at://' || a.atproto_did || '/app.bsky.feed.generator/' || r.rkey) AS likes FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE r.collection='app.bsky.feed.generator' AND a.status='active' AND (?1='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.target_account_id=?1 AND b.actor_account_id=a.id)))";
    let local = |row: &Value| {
        serde_json::from_str::<Value>(row["value_json"].as_str().unwrap_or(""))
            .is_ok_and(|v| v["did"] == SERVICE_DID)
    };
    let body = match method {
        "describeFeedGenerator" => {
            let rows = db
                .prepare(format!("{base} ORDER BY uri LIMIT 1000"))
                .bind_refs([&D1Type::Text(&viewer)])?
                .all()
                .await?
                .results::<Value>()?;
            json!({"did":SERVICE_DID,"feeds":rows.iter().filter(|r|local(r)).map(|r|json!({"uri":r["uri"]})).collect::<Vec<_>>()})
        }
        "getFeedGenerator" | "getFeedGenerators" => {
            let uris: Vec<_> = if method == "getFeedGenerator" {
                params.get("feed").into_iter().cloned().collect()
            } else {
                pairs
                    .iter()
                    .filter(|(k, _)| k == "feeds")
                    .map(|(_, v)| v.clone())
                    .collect()
            };
            if uris.is_empty() || uris.len() > 25 {
                return fail("InvalidRequest", 400);
            }
            let encoded = serde_json::to_string(&uris)
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            let rows=db.prepare(format!("{base} AND ('at://' || a.atproto_did || '/app.bsky.feed.generator/' || r.rkey) IN (SELECT value FROM json_each(?2))"))
          .bind_refs([&D1Type::Text(&viewer),&D1Type::Text(&encoded)])?.all().await?.results::<Value>()?;
            let mut views = Vec::new();
            for row in &rows {
                let mut view = generator_view(row)?;
                view["$type"] = json!("app.bsky.feed.defs#generatorView");
                views.push(view);
            }
            if method == "getFeedGenerator" {
                let Some(view) = views.first() else {
                    return fail("UnknownFeed", 400);
                };
                json!({"view":view,"isOnline":rows.first().is_some_and(local),"isValid":rows.first().is_some_and(local)})
            } else {
                json!({"feeds":views})
            }
        }
        "getActorFeeds"
        | "getSuggestedFeeds"
        | "getSuggestedFeedsSkeleton"
        | "getPopularFeedGenerators" => {
            let actor = params.get("actor").map_or("", String::as_str);
            if method == "getActorFeeds" && actor.is_empty() {
                return fail("InvalidRequest", 400);
            }
            let cursor = params.get("cursor").map_or("", String::as_str);
            let query = params.get("query").map_or("", String::as_str);
            let rows=db.prepare(format!("{base} AND (?2='' OR a.atproto_did=?2 OR a.handle=?2 OR a.handle || '.social.baudeberries.com'=?2) AND (?3='' OR ('at://' || a.atproto_did || '/app.bsky.feed.generator/' || r.rkey)>?3) AND (?4='' OR instr(lower(json_extract(r.value_json,'$.displayName')),lower(?4))>0) ORDER BY uri LIMIT ?5"))
          .bind_refs([&D1Type::Text(&viewer),&D1Type::Text(actor),&D1Type::Text(cursor),&D1Type::Text(query),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
            let next = if rows.len() > limit as usize {
                rows[limit as usize - 1]["uri"].as_str()
            } else {
                None
            };
            if method == "getSuggestedFeedsSkeleton" {
                json!({"feeds":rows.iter().take(limit as usize).map(|r| r["uri"].clone()).collect::<Vec<_>>()})
            } else {
                let feeds = rows
                    .iter()
                    .take(limit as usize)
                    .map(generator_view)
                    .collect::<Result<Vec<_>>>()?;
                if method == "getSuggestedFeeds" {
                    json!({"feeds":feeds})
                } else {
                    json!({"feeds":feeds,"cursor":next})
                }
            }
        }
        "getFeedSkeleton" | "getFeed" => {
            let Some(uri) = params.get("feed") else {
                return fail("InvalidRequest", 400);
            };
            let row=db.prepare(format!("{base} AND ('at://' || a.atproto_did || '/app.bsky.feed.generator/' || r.rkey)=?2"))
          .bind_refs([&D1Type::Text(&viewer),&D1Type::Text(uri)])?.first::<Value>(None).await?;
            if !row.as_ref().is_some_and(local) {
                return fail("UnknownFeed", 400);
            }
            let cursor = params.get("cursor").map_or("", String::as_str);
            let rows = db.prepare("WITH candidates AS (
              SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || n.rkey AS uri,
                p.published_at,p.id,
                EXISTS(SELECT 1 FROM atproto_feed_interactions i WHERE i.account_id=?2 AND (i.feed='' OR i.feed=?4)
                  AND i.item='at://' || a.atproto_did || '/app.bsky.feed.post/' || n.rkey
                  AND i.event='app.bsky.feed.defs#requestMore') AS preferred
              FROM atproto_native_posts n JOIN forum_posts p ON p.id=n.post_id JOIN forum_accounts a ON a.id=n.account_id
              WHERE p.status='published' AND a.status='active'
                AND (?2='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=a.id) OR (b.target_account_id=?2 AND b.actor_account_id=a.id)))
                AND (?2='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?2 AND m.target_account_id=a.id))
                AND (?2='' OR NOT EXISTS(SELECT 1 FROM atproto_feed_interactions i WHERE i.account_id=?2 AND (i.feed='' OR i.feed=?4)
                  AND i.item='at://' || a.atproto_did || '/app.bsky.feed.post/' || n.rkey AND i.event='app.bsky.feed.defs#requestLess'))
            ) SELECT uri,preferred || '/' || published_at || '/' || id AS position FROM candidates
              WHERE (?1='' OR preferred || '/' || published_at || '/' || id<?1)
              ORDER BY preferred DESC,published_at DESC,id DESC LIMIT ?3")
              .bind_refs([&D1Type::Text(cursor), &D1Type::Text(&viewer), &D1Type::Integer(limit+1), &D1Type::Text(uri)])?
              .all().await?.results::<Value>()?;
            let next = if rows.len() > limit as usize {
                rows[limit as usize - 1]["position"].as_str()
            } else {
                None
            };
            if method == "getFeed" {
                let uris: Vec<String> = rows
                    .iter()
                    .take(limit as usize)
                    .filter_map(|r| r["uri"].as_str().map(str::to_owned))
                    .collect();
                let posts: Vec<_> = super::social_views::posts_by_uris(env, &uris, &viewer)
                    .await?
                    .into_iter()
                    .map(|post| json!({"post":post}))
                    .collect();
                json!({"feed":posts,"cursor":next})
            } else {
                json!({"feed":rows.iter().take(limit as usize).map(|r|json!({"post":r["uri"]})).collect::<Vec<_>>(),"cursor":next})
            }
        }
        _ => return fail("MethodNotFound", 404),
    };
    let mut result = super::api_cors_response(Response::from_json(&body)?, origin.as_deref())?;
    result
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(result)
}

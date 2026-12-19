//! Local trend discovery from published, signed post tags.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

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
    let fail = |name: &str, status| -> Result<Response> {
        let mut response = super::api_cors_response(
            Response::from_json(&json!({"error":name,"message":name}))?.with_status(status),
            origin.as_deref(),
        )?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return fail("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    let limit = request
        .url()?
        .query_pairs()
        .find(|(k, _)| k == "limit")
        .map_or(Some(10), |(_, v)| v.parse::<i32>().ok())
        .filter(|n| (1..=25).contains(n));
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
    let db = env.d1("DB")?;
    let rows=db.prepare("WITH posts AS (
      SELECT p.id,p.published_at,a.id AS account_id,a.atproto_did,a.handle,a.display_name,a.avatar_url,r.value_json
      FROM atproto_native_posts n JOIN forum_posts p ON p.id=n.post_id
      JOIN forum_accounts a ON a.id=n.account_id JOIN atproto_visible_repo_records r ON r.account_id=n.account_id AND r.rkey=n.rkey AND r.collection='app.bsky.feed.post'
      WHERE p.status='published' AND a.status='active' AND julianday(p.published_at)>=julianday('now','-48 hours')
      AND (?1='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.target_account_id=?1 AND b.actor_account_id=a.id)))
      AND (?1='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?1 AND m.target_account_id=a.id))
    ), tags AS (
      SELECT p.id,lower(trim(t.value)) AS tag FROM posts p,json_each(p.value_json,'$.tags') t WHERE t.type='text'
      UNION
      SELECT p.id,lower(trim(json_extract(f.value,'$.tag'))) FROM posts p,json_each(p.value_json,'$.facets') facet,
        json_each(facet.value,'$.features') f WHERE json_extract(f.value,'$.$type')='app.bsky.richtext.facet#tag'
    ) SELECT t.tag,COUNT(DISTINCT t.id) AS count,MIN(p.published_at) AS started
      FROM tags t JOIN posts p ON p.id=t.id WHERE length(t.tag) BETWEEN 1 AND 64
      GROUP BY t.tag ORDER BY count DESC,started DESC,t.tag LIMIT ?2")
      .bind_refs([&D1Type::Text(&viewer),&D1Type::Integer(limit)])?.all().await?.results::<Value>()?;
    let mut trends = Vec::new();
    for row in rows {
        let tag = row["tag"].as_str().unwrap_or("");
        let link = format!(
            "/search?{}",
            url::form_urlencoded::Serializer::new(String::new())
                .append_pair("q", &format!("#{tag}"))
                .finish()
        );
        let mut trend = json!({"topic":tag,"displayName":format!("#{tag}"),"link":link,
          "startedAt":row["started"].as_str().unwrap_or("").replace(' ',"T").trim_end_matches('Z').to_owned()+"Z",
          "postCount":row["count"],"status":"hot"});
        let actors=db.prepare("SELECT DISTINCT a.atproto_did AS did,a.handle,a.display_name,a.avatar_url FROM atproto_native_posts n JOIN forum_posts p ON p.id=n.post_id JOIN forum_accounts a ON a.id=n.account_id JOIN atproto_visible_repo_records r ON r.account_id=n.account_id AND r.rkey=n.rkey AND r.collection='app.bsky.feed.post' WHERE p.status='published' AND a.status='active' AND julianday(p.published_at)>=julianday('now','-48 hours') AND (?2='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=a.id) OR (b.target_account_id=?2 AND b.actor_account_id=a.id))) AND (?2='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?2 AND m.target_account_id=a.id)) AND (EXISTS(SELECT 1 FROM json_each(r.value_json,'$.tags') t WHERE lower(trim(t.value))=?1) OR EXISTS(SELECT 1 FROM json_each(r.value_json,'$.facets') facet,json_each(facet.value,'$.features') f WHERE json_extract(f.value,'$.$type')='app.bsky.richtext.facet#tag' AND lower(trim(json_extract(f.value,'$.tag')))=?1)) ORDER BY a.atproto_did LIMIT 5")
          .bind_refs([&D1Type::Text(tag),&D1Type::Text(&viewer)])?.all().await?.results::<Value>()?;
        if method == "getTrendsSkeleton" {
            trend["dids"] = json!(actors.iter().map(|a| &a["did"]).collect::<Vec<_>>());
        } else if method == "getTrends" {
            trend["actors"]=json!(actors.iter().map(|a| {
                let mut profile=json!({"did":a["did"],"handle":format!("{}.social.baudeberries.com",a["handle"].as_str().unwrap_or("")),"displayName":a["display_name"]});
                if !a["avatar_url"].is_null() {profile["avatar"]=a["avatar_url"].clone();}
                profile
            }).collect::<Vec<_>>());
        } else {
            let topic = json!({"topic":trend["topic"],"displayName":trend["displayName"],"link":trend["link"]});
            trends.push(topic);
            continue;
        }
        trends.push(trend);
    }
    let body = if method == "getTrendingTopics" {
        json!({"topics":trends,"suggested":[]})
    } else {
        json!({"trends":trends})
    };
    let mut result = super::api_cors_response(Response::from_json(&body)?, origin.as_deref())?;
    result
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(result)
}

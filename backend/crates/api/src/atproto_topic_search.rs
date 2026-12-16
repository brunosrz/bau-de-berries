//! Topic prefix search over visible, indexed posts.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let reply = |body: Value, status| {
        let mut response = super::api_cors_response(
            Response::from_json(&body)?.with_status(status),
            origin.as_deref(),
        )?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    let query = params.get("q").map(String::as_str).unwrap_or("").trim();
    let limit = params
        .get("limit")
        .map_or(Some(10), |v| v.parse::<i32>().ok());
    let Some(limit) = limit
        .filter(|v| (1..=100).contains(v))
        .filter(|_| query.len() <= 1000 && query.chars().count() <= 100)
    else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let mut viewer = String::new();
    if let Some(token) = super::bearer_token(&request)? {
        let Some(actor) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return reply(json!({"error":"InvalidToken"}), 401);
        };
        if actor.status != "active" {
            return reply(json!({"error":"AccountTakedown"}), 403);
        }
        viewer = actor.account_id;
    }
    let rows = env
        .d1("DB")?
        .prepare(include_str!("atproto_topic_search.sql"))
        .bind_refs([
            &D1Type::Text(&viewer),
            &D1Type::Text(query),
            &D1Type::Integer(limit),
        ])?
        .all()
        .await?
        .results::<Value>()?;
    let topics: Vec<_> = rows
        .iter()
        .map(|r| {
            json!({
                "value":r["value"], "postCount":r["post_count"], "postCountWindow":r["window_count"]
            })
        })
        .collect();
    reply(json!({"topics":topics}), 200)
}

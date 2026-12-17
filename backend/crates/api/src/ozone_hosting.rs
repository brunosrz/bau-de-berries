//! Privileged access to identity history. Password material is never recorded.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Event {
    id: i32,
    event: String,
    details: String,
    actor_did: String,
    created_at: String,
}

pub(super) async fn handle(req: Request, env: &Env) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, s| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(s), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    if !super::request_origin_allowed(o, env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, OPTIONS");
    }
    if req.method() != Method::Get {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return reply(json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() || actor.status != "active" {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id,
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed
    {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let pairs: Vec<_> = req.url()?.query_pairs().into_owned().collect();
    let one = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let Some(did) = one("did").filter(|d| crate::atproto_data::document_url(d).is_some()) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(limit) = one("limit")
        .map_or(Some(50), |v| v.parse::<i32>().ok())
        .filter(|v| (1..=100).contains(v))
    else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(cursor) = one("cursor")
        .map_or(Some(i32::MAX), |v| v.parse::<i32>().ok())
        .filter(|v| *v > 0)
    else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let events: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "events")
        .map(|(_, v)| v)
        .collect();
    if events.len() > 100 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let encoded = json!(events).to_string();
    let rows = db.prepare("SELECT h.id,h.event,h.details,h.actor_did,h.created_at FROM atproto_account_history h JOIN forum_accounts a ON a.id=h.account_id WHERE a.atproto_did=?1 AND h.id<?2 AND (json_array_length(?3)=0 OR h.event IN (SELECT value FROM json_each(?3))) ORDER BY h.id DESC LIMIT ?4")
      .bind_refs([&D1Type::Text(did),&D1Type::Integer(cursor),&D1Type::Text(&encoded),&D1Type::Integer(limit+1)])?
      .all().await?.results::<Event>()?;
    let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].id.to_string());
    let events: Vec<_> = rows
        .into_iter()
        .take(limit as usize)
        .map(|r| {
            let mut details =
                serde_json::from_str::<Value>(&r.details).unwrap_or_else(|_| json!({}));
            if let Some(obj) = details.as_object_mut() {
                obj.retain(|_, v| !v.is_null());
            }
            details["$type"] = json!(format!("tools.ozone.hosting.getAccountHistory#{}", r.event));
            json!({"details":details,"createdBy":r.actor_did,"createdAt":r.created_at})
        })
        .collect();
    let mut body = json!({"events":events});
    if let Some(next) = next {
        body["cursor"] = json!(next);
    }
    reply(body, 200)
}

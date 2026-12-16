//! Age assurance state. Signup declarations never constitute verified age.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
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
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    let write = matches!(method, "begin" | "initAgeAssurance");
    if req.method() != if write { Method::Post } else { Method::Get } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    if method == "getConfig" {
        // The age-assurance namespace has no configured verification regions yet.
        let path = req.url()?.path().to_owned();
        return if path.contains(".ageassurance.") {
            reply(json!({"regions":[]}), 200)
        } else {
            reply(json!({"checkEmailConfirmed":true,"liveNow":[]}), 200)
        };
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.status != "active" {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if write {
        // An external verifier is required. Never mark a declaration as assured.
        return reply(
            json!({"error":"MethodNotImplemented","message":"Age verification provider is not configured"}),
            501,
        );
    }
    if method == "getAgeAssuranceState" {
        return reply(json!({"status":"unknown"}), 200);
    }
    let params: Vec<_> = req
        .url()?
        .query_pairs()
        .filter(|(k, _)| k == "countryCode")
        .map(|(_, v)| v.into_owned())
        .collect();
    if params.len() != 1
        || params[0].len() != 2
        || !params[0].bytes().all(|c| c.is_ascii_uppercase())
    {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let row = env.d1("DB")?.prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ',created_at) AS created_at FROM forum_accounts WHERE id=?1")
        .bind_refs([&D1Type::Text(&actor.account_id)])?.first::<Value>(None).await?;
    let mut metadata = json!({});
    if let Some(row) = row {
        if row["created_at"].is_string() {
            metadata["accountCreatedAt"] = row["created_at"].clone();
        }
    }
    reply(
        json!({"state":{"status":"unknown","access":"unknown"},"metadata":metadata}),
        200,
    )
}

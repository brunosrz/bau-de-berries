//! Administratively reserved managed handles.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), o);
    if !super::request_origin_allowed(o, env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    let write = method == "addReservedHandle";
    if req.method() == Method::Options {
        return super::api_preflight(
            o,
            if write {
                "POST, OPTIONS"
            } else {
                "GET, OPTIONS"
            },
        );
    }
    if req.method() != if write { Method::Post } else { Method::Get } {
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
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if !write {
        return reply(json!({"activated":true}), 200);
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
    let bytes = req.bytes().await?;
    if bytes.len() > 1024 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(label) = input["handle"]
        .as_str()
        .and_then(super::atproto_handles::managed_label)
    else {
        return reply(json!({"error":"InvalidHandle"}), 400);
    };
    let result=db.prepare("INSERT OR IGNORE INTO atproto_reserved_handles(handle,reserved_by) SELECT ?1,?2 WHERE NOT EXISTS(SELECT 1 FROM forum_accounts WHERE handle=?1)")
      .bind_refs([&D1Type::Text(label),&D1Type::Text(&actor.atproto_did)])?.run().await?;
    if result.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        let exists = db
            .prepare("SELECT 1 ok FROM atproto_reserved_handles WHERE handle=?1")
            .bind_refs([&D1Type::Text(label)])?
            .first::<Value>(None)
            .await?
            .is_some();
        if !exists {
            return reply(json!({"error":"HandleNotAvailable"}), 409);
        }
    }
    reply(json!({}), 200)
}

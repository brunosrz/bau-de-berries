//! Administrative handle changes use the same namespace policy as account owners.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(origin: Option<&str>, body: Value, status: u16) -> Result<Response> {
    super::api_cors_response(Response::from_json(&body)?.with_status(status), origin)
}

pub(super) async fn handle(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(o, "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return reply(o, json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return reply(o, json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return reply(o, json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(o, json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let subject = crate::authorization::SubjectAttributes {
        account_id: actor.account_id.clone(),
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &subject,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed
    {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(did) = input["did"]
        .as_str()
        .filter(|s| s.starts_with("did:") && s.len() <= 2048)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(label) = input["handle"]
        .as_str()
        .and_then(super::atproto_handles::managed_label)
    else {
        return reply(o, json!({"error":"InvalidHandle"}), 400);
    };
    let found = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(did)])?
        .first::<String>(Some("id"))
        .await?;
    let Some(id) = found else {
        return reply(o, json!({"error":"AccountNotFound"}), 400);
    };
    match super::atproto_handles::change(env, &id, label, Some(&actor.account_id)).await? {
        super::atproto_handles::Change::Done => (),
        super::atproto_handles::Change::Unavailable => {
            return reply(o, json!({"error":"HandleNotAvailable"}), 409);
        }
        super::atproto_handles::Change::Pending => {
            return reply(o, json!({"error":"DirectoryUpdatePending"}), 503);
        }
    }
    reply(o, json!({}), 200)
}

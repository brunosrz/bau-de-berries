//! Audited administrative email delivery to verified account addresses.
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
    if bytes.len() > 32768 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(did) = input["recipientDid"]
        .as_str()
        .filter(|s| s.starts_with("did:") && s.len() <= 2048)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if input["senderDid"].as_str() != Some(actor.atproto_did.as_str()) {
        return reply(o, json!({"error":"InvalidSender"}), 400);
    }
    let Some(content) = input["content"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 20000)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let subject = match input.get("subject") {
        None => "Mensagem do Baú de Berries",
        Some(v) => match v
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 256 && !s.contains(['\r', '\n']))
        {
            Some(s) => s,
            None => return reply(o, json!({"error":"InvalidRequest"}), 400),
        },
    };
    let email=db.prepare("SELECT email FROM forum_accounts WHERE atproto_did=?1 AND status='active' AND email_verified_at IS NOT NULL")
      .bind_refs([&D1Type::Text(did)])?.first::<String>(Some("email")).await?;
    let Some(email) = email else {
        return reply(o, json!({"error":"AccountNotFound"}), 400);
    };
    let audit = uuid::Uuid::new_v4().to_string();
    db.prepare("INSERT INTO atproto_admin_audit(id,actor_account_id,target_did,action) VALUES (?1,?2,?3,'sendEmail')")
      .bind_refs([&D1Type::Text(&audit),&D1Type::Text(&actor.account_id),&D1Type::Text(did)])?.run().await?;
    if super::is_local(env) {
        return reply(o, json!({"sent":true}), 200);
    }
    let from = env.var("EMAIL_FROM")?.to_string();
    let key = env.secret("RESEND_API_KEY")?.to_string();
    // Send plain text only, so moderator-provided content cannot inject HTML.
    let payload = json!({"from":from,"to":[email],"subject":subject,"text":content});
    let sent = super::send_resend_email(&key, &audit, payload)
        .await
        .is_ok();
    reply(o, json!({"sent":sent}), 200)
}

//! Email challenges for the shared account. Only privileged sessions can manage email.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(origin: Option<&str>, body: Value, status: u16) -> Result<Response> {
    let mut response =
        super::api_cors_response(Response::from_json(&body)?.with_status(status), origin)?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
fn error(origin: Option<&str>, name: &str, status: u16) -> Result<Response> {
    reply(origin, json!({"error":name,"message":name}), status)
}

/// Envia um código de uso único sem registrar o valor nos logs.
pub(super) async fn deliver_code(
    env: &Env,
    email: &str,
    token: &str,
    hash: &str,
    subject: &str,
) -> Result<()> {
    let from = env.var("EMAIL_FROM")?.to_string();
    let key = env.secret("RESEND_API_KEY")?.to_string();
    let headers = worker::Headers::new();
    headers.set("Authorization", &format!("Bearer {key}"))?;
    headers.set("Content-Type", "application/json")?;
    headers.set("Idempotency-Key", hash)?;
    let text = format!(
        "Seu código de confirmação do Baú de Berries é {token}. Ele expira em 15 minutos. Se você não solicitou esta ação, ignore esta mensagem."
    );
    let html = format!(
        "<p>Seu código de confirmação do Baú de Berries é <strong>{token}</strong>.</p><p>Ele expira em 15 minutos. Se você não solicitou esta ação, ignore esta mensagem.</p>"
    );
    let body = crate::resend_confirmation_payload(&from, email, subject, &text, &html);
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(worker::wasm_bindgen::JsValue::from_str(
            &body.to_string(),
        )));
    let request = Request::new_with_init("https://api.resend.com/emails", &init)?;
    let response = worker::Fetch::Request(request).send().await?;
    if !crate::resend_request_succeeded(response.status_code()) {
        return Err(worker::Error::RustError("Email delivery failed".into()));
    }
    Ok::<(), worker::Error>(())
}

async fn challenge(env: &Env, id: &str, purpose: &str, email: &str) -> Result<Option<String>> {
    let db = env.d1("DB")?;
    let token = super::new_token();
    let hash = super::hash_token(&token);
    db.batch(vec![
        db.prepare("DELETE FROM account_email_challenges WHERE (account_id=?1 AND purpose=?2) OR expires_at<=CURRENT_TIMESTAMP")
            .bind_refs([&D1Type::Text(id), &D1Type::Text(purpose)])?,
        db.prepare("INSERT INTO account_email_challenges(token_hash,account_id,purpose,email,expires_at) VALUES (?1,?2,?3,?4,datetime('now','+15 minutes'))")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Text(id), &D1Type::Text(purpose), &D1Type::Text(email)])?,
    ]).await?;
    if super::is_local(env) {
        return Ok(Some(token));
    }
    let sent = deliver_code(
        env,
        email,
        &token,
        &hash,
        "Confirmação de e-mail do Baú de Berries",
    )
    .await;
    if sent.is_err() {
        db.prepare("DELETE FROM account_email_challenges WHERE token_hash=?1")
            .bind_refs([&D1Type::Text(&hash)])?
            .run()
            .await?;
        return Err(worker::Error::RustError("Email delivery failed".into()));
    }
    Ok(None)
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    handle_with_session(request, env, method, false).await
}

// O GraphQL usa a sessão compartilhada e a mesma política de desafios.
#[cfg(target_arch = "wasm32")]
pub(super) async fn handle_shared(request: Request, env: &Env, method: &str) -> Result<Response> {
    handle_with_session(request, env, method, true).await
}

async fn handle_with_session(
    mut request: Request,
    env: &Env,
    method: &str,
    shared: bool,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error(origin.as_deref(), "OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error(origin.as_deref(), "MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error(origin.as_deref(), "RateLimitExceeded", 429);
    }
    let (account_id, account_email) = if shared {
        let Some(user) = super::authenticated_user(&request, env).await? else {
            return error(origin.as_deref(), "AuthenticationRequired", 401);
        };
        if !user.active || !super::csrf_is_valid(&request, &user)? {
            return error(origin.as_deref(), "Forbidden", 403);
        }
        let row = env
            .d1("DB")?
            .prepare("SELECT email FROM forum_accounts WHERE id=?1 AND status='active'")
            .bind_refs([&D1Type::Text(&user.account.id)])?
            .first::<Value>(None)
            .await?;
        let email = row
            .as_ref()
            .and_then(|r| r["email"].as_str())
            .map(str::to_owned);
        (user.account.id, email)
    } else {
        let Some(token) = super::bearer_token(&request)? else {
            return error(origin.as_deref(), "AuthenticationRequired", 401);
        };
        let Some(session) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error(origin.as_deref(), "AuthenticationRequired", 401);
        };
        if session.status != "active" {
            return error(origin.as_deref(), "Forbidden", 403);
        }
        if token.starts_with("bdbat_") {
            let hash = super::hash_token(&token);
            let grant = env.d1("DB")?.prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(super::unix_timestamp() as i32)])?
            .first::<super::atproto_oauth_worker::ResourceGrant>(None).await?;
            if !grant
                .is_some_and(|g| crate::atproto_oauth::permits_account(&g.scope, "email", "manage"))
            {
                return error(origin.as_deref(), "InsufficientScope", 403);
            }
        } else if session.privileged != 1 || session.app_password_id.is_some() {
            return error(origin.as_deref(), "Forbidden", 403);
        }
        (session.account_id, session.email)
    };
    let bytes = request.bytes().await?;
    if bytes.len() > 2048 {
        return error(origin.as_deref(), "PayloadTooLarge", 413);
    }
    let input: Value = if bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => return error(origin.as_deref(), "InvalidRequest", 400),
        }
    };
    let db = env.d1("DB")?;
    let id = &account_id;
    match method {
        "requestEmailConfirmation" | "requestEmailUpdate" => {
            let Some(email) = account_email.as_deref() else {
                return error(origin.as_deref(), "EmailNotFound", 400);
            };
            let purpose = if method == "requestEmailUpdate" {
                "update"
            } else {
                "confirm"
            };
            let local = match challenge(env, id, purpose, email).await {
                Ok(v) => v,
                Err(_) => return error(origin.as_deref(), "EmailDeliveryFailed", 502),
            };
            let mut body = if purpose == "update" {
                json!({"tokenRequired":true})
            } else {
                json!({})
            };
            if let Some(token) = local {
                body["localToken"] = json!(token);
            }
            reply(origin.as_deref(), body, 200)
        }
        "requestInitialEmail" if shared => {
            if account_email.is_some() {
                return error(origin.as_deref(), "EmailAlreadySet", 409);
            }
            let Some(email) = input["email"]
                .as_str()
                .and_then(crate::account_auth::normalize_email)
            else {
                return error(origin.as_deref(), "InvalidEmail", 400);
            };
            let taken = db
                .prepare("SELECT id FROM forum_accounts WHERE email=?1 AND id<>?2")
                .bind_refs([&D1Type::Text(&email), &D1Type::Text(id)])?
                .first::<Value>(None)
                .await?;
            if taken.is_some() {
                return error(origin.as_deref(), "EmailUnavailable", 409);
            }
            let local = match challenge(env, id, "confirm", &email).await {
                Ok(v) => v,
                Err(_) => return error(origin.as_deref(), "EmailDeliveryFailed", 502),
            };
            let mut body = json!({});
            if let Some(token) = local {
                body["localToken"] = json!(token);
            }
            reply(origin.as_deref(), body, 200)
        }
        "updateEmail" => {
            if input
                .get("emailAuthFactor")
                .is_some_and(|v| v.as_bool() == Some(true))
            {
                return error(origin.as_deref(), "UnsupportedEmailAuthFactor", 400);
            }
            let Some(email) = input["email"]
                .as_str()
                .and_then(crate::account_auth::normalize_email)
            else {
                return error(origin.as_deref(), "InvalidEmail", 400);
            };
            let Some(token) = input["token"]
                .as_str()
                .filter(|v| (32..=128).contains(&v.len()))
            else {
                return error(origin.as_deref(), "TokenRequired", 400);
            };
            let hash = super::hash_token(token);
            // Consume the old-address proof before issuing a new-address challenge.
            let consumed = db.prepare("DELETE FROM account_email_challenges WHERE token_hash=?1 AND account_id=?2 AND purpose='update' AND expires_at>CURRENT_TIMESTAMP RETURNING token_hash")
                .bind_refs([&D1Type::Text(&hash), &D1Type::Text(id)])?.first::<Value>(None).await?;
            if consumed.is_none() {
                return error(origin.as_deref(), "InvalidToken", 400);
            }
            let taken = db
                .prepare("SELECT id FROM forum_accounts WHERE email=?1 AND id<>?2")
                .bind_refs([&D1Type::Text(&email), &D1Type::Text(id)])?
                .first::<Value>(None)
                .await?;
            if taken.is_some() {
                return error(origin.as_deref(), "EmailUnavailable", 409);
            }
            let local = match challenge(env, id, "confirm", &email).await {
                Ok(v) => v,
                Err(_) => return error(origin.as_deref(), "EmailDeliveryFailed", 502),
            };
            let mut body = json!({});
            if let Some(token) = local {
                body["localToken"] = json!(token);
            }
            reply(origin.as_deref(), body, 200)
        }
        "confirmEmail" => {
            let Some(email) = input["email"]
                .as_str()
                .and_then(crate::account_auth::normalize_email)
            else {
                return error(origin.as_deref(), "InvalidEmail", 400);
            };
            let Some(token) = input["token"]
                .as_str()
                .filter(|v| (32..=128).contains(&v.len()))
            else {
                return error(origin.as_deref(), "InvalidToken", 400);
            };
            let hash = super::hash_token(token);
            // The same transaction verifies ownership, updates the shared login identity,
            // revokes other sessions and consumes the challenge.
            let results = db.batch(vec![
                db.prepare("UPDATE forum_accounts SET email=?1,email_verified_at=CURRENT_TIMESTAMP,provider_subject=CASE WHEN provider='email' THEN ?1 ELSE provider_subject END WHERE id=?2 AND status='active' AND NOT EXISTS(SELECT 1 FROM forum_accounts other WHERE other.email=?1 AND other.id<>?2) AND EXISTS(SELECT 1 FROM account_email_challenges WHERE token_hash=?3 AND account_id=?2 AND purpose='confirm' AND email=?1 AND expires_at>CURRENT_TIMESTAMP)")
                    .bind_refs([&D1Type::Text(&email), &D1Type::Text(id), &D1Type::Text(&hash)])?,
                db.prepare("DELETE FROM forum_sessions WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_email_challenges WHERE token_hash=?2 AND account_id=?1 AND purpose='confirm' AND email=?3 AND expires_at>CURRENT_TIMESTAMP) AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND email=?3)")
                    .bind_refs([&D1Type::Text(id), &D1Type::Text(&hash), &D1Type::Text(&email)])?,
                db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_email_challenges WHERE token_hash=?2 AND account_id=?1 AND purpose='confirm' AND email=?3 AND expires_at>CURRENT_TIMESTAMP) AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND email=?3)")
                    .bind_refs([&D1Type::Text(id), &D1Type::Text(&hash), &D1Type::Text(&email)])?,
                db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_email_challenges WHERE token_hash=?2 AND account_id=?1 AND purpose='confirm' AND email=?3 AND expires_at>CURRENT_TIMESTAMP) AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND email=?3)")
                    .bind_refs([&D1Type::Text(id), &D1Type::Text(&hash), &D1Type::Text(&email)])?,
                db.prepare("DELETE FROM account_password_reset_tokens WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_email_challenges WHERE token_hash=?2 AND account_id=?1 AND purpose='confirm' AND email=?3 AND expires_at>CURRENT_TIMESTAMP) AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND email=?3)")
                    .bind_refs([&D1Type::Text(id), &D1Type::Text(&hash), &D1Type::Text(&email)])?,
                db.prepare("DELETE FROM account_email_challenges WHERE token_hash=?1 AND account_id=?2 AND purpose='confirm' AND email=?3 AND expires_at>CURRENT_TIMESTAMP AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?2 AND email=?3)")
                    .bind_refs([&D1Type::Text(&hash), &D1Type::Text(id), &D1Type::Text(&email)])?,
            ]).await?;
            if results
                .first()
                .and_then(|r| r.meta().ok().flatten())
                .and_then(|m| m.changes)
                .is_none_or(|changes| changes == 0)
            {
                return error(origin.as_deref(), "InvalidToken", 400);
            }
            reply(origin.as_deref(), json!({}), 200)
        }
        _ => error(origin.as_deref(), "MethodNotAllowed", 405),
    }
}

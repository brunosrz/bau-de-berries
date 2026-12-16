//! Password recovery for the shared Baú account.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(origin: Option<&str>, value: Value) -> Result<Response> {
    let mut response = super::api_cors_response(Response::from_json(&value)?, origin)?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
fn error(origin: Option<&str>, name: &str, status: u16) -> Result<Response> {
    super::api_cors_response(
        Response::from_json(&json!({"error":name,"message":name}))?.with_status(status),
        origin,
    )
}
pub(super) async fn handle(mut request: Request, env: &Env, reset: bool) -> Result<Response> {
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
    let bytes = request.bytes().await?;
    if bytes.len() > 2048 {
        return error(origin.as_deref(), "PayloadTooLarge", 413);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return error(origin.as_deref(), "InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    if !reset {
        let Some(email) = input["email"]
            .as_str()
            .and_then(crate::account_auth::normalize_email)
        else {
            return error(origin.as_deref(), "InvalidRequest", 400);
        };
        let account=db.prepare("SELECT id FROM forum_accounts WHERE email=?1 AND provider='email' AND email_verified_at IS NOT NULL AND status='active'")
          .bind_refs([&D1Type::Text(&email)])?.first::<Value>(None).await?;
        let Some(id) = account.as_ref().and_then(|a| a["id"].as_str()) else {
            return reply(origin.as_deref(), json!({}));
        };
        let token = super::new_token();
        let hash = super::hash_token(&token);
        db.batch(vec![
          db.prepare("DELETE FROM account_password_reset_tokens WHERE account_id=?1 OR expires_at<=CURRENT_TIMESTAMP").bind_refs([&D1Type::Text(id)])?,
          db.prepare("INSERT INTO account_password_reset_tokens(token_hash,account_id,expires_at) VALUES (?1,?2,datetime('now','+15 minutes'))").bind_refs([&D1Type::Text(&hash),&D1Type::Text(id)])?,
        ]).await?;
        let base = super::site_return_origin(env, origin.as_deref())
            .unwrap_or_else(|| "https://www.baudeberries.com".into());
        let link = format!("{base}/login#resetToken={token}");
        if super::is_local(env) {
            return reply(origin.as_deref(), json!({"localResetUrl":link}));
        }
        if super::send_email_confirmation(
            env,
            &email,
            &link,
            "Redefinição de senha do Baú de Berries",
            "Use este link em até 15 minutos para redefinir sua senha: {verificationUrl}",
        )
        .await
        .is_err()
        {
            db.prepare("DELETE FROM account_password_reset_tokens WHERE token_hash=?1")
                .bind_refs([&D1Type::Text(&hash)])?
                .run()
                .await?;
        }
        return reply(origin.as_deref(), json!({}));
    }
    let Some(token) = input["token"]
        .as_str()
        .filter(|t| (32..=128).contains(&t.len()))
    else {
        return error(origin.as_deref(), "InvalidToken", 400);
    };
    let Some(password) = input["password"]
        .as_str()
        .filter(|p| (12..=1024).contains(&p.len()) && !p.chars().any(char::is_control))
    else {
        return error(origin.as_deref(), "InvalidPassword", 400);
    };
    let token_hash = super::hash_token(token);
    let row=db.prepare("SELECT account_id FROM account_password_reset_tokens WHERE token_hash=?1 AND expires_at>CURRENT_TIMESTAMP")
      .bind_refs([&D1Type::Text(&token_hash)])?.first::<Value>(None).await?;
    let Some(id) = row.as_ref().and_then(|r| r["account_id"].as_str()) else {
        return error(origin.as_deref(), "InvalidToken", 400);
    };
    let hash = crate::account_auth::hash_password(password, &super::new_token());
    // The token predicate makes concurrent attempts mutually exclusive in the D1 batch.
    let results=db.batch(vec![
      db.prepare("UPDATE forum_accounts SET password_hash=?1 WHERE id=?2 AND status='active' AND EXISTS(SELECT 1 FROM account_password_reset_tokens WHERE token_hash=?3 AND account_id=?2 AND expires_at>CURRENT_TIMESTAMP)")
        .bind_refs([&D1Type::Text(&hash),&D1Type::Text(id),&D1Type::Text(&token_hash)])?,
      db.prepare("DELETE FROM forum_sessions WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_password_reset_tokens WHERE token_hash=?2 AND account_id=?1 AND expires_at>CURRENT_TIMESTAMP)")
        .bind_refs([&D1Type::Text(id),&D1Type::Text(&token_hash)])?,
      db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_password_reset_tokens WHERE token_hash=?2 AND account_id=?1 AND expires_at>CURRENT_TIMESTAMP)")
        .bind_refs([&D1Type::Text(id),&D1Type::Text(&token_hash)])?,
      db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM account_password_reset_tokens WHERE token_hash=?2 AND account_id=?1 AND expires_at>CURRENT_TIMESTAMP)")
        .bind_refs([&D1Type::Text(id),&D1Type::Text(&token_hash)])?,
      db.prepare("DELETE FROM account_password_reset_tokens WHERE token_hash=?1 AND expires_at>CURRENT_TIMESTAMP").bind_refs([&D1Type::Text(&token_hash)])?,
    ]).await?;
    if results
        .first()
        .and_then(|r| r.meta().ok().flatten())
        .and_then(|m| m.changes)
        .is_none_or(|changes| changes == 0)
    {
        return error(origin.as_deref(), "InvalidToken", 400);
    }
    reply(origin.as_deref(), json!({}))
}

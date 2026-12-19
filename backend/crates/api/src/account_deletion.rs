//! Email-confirmed deletion of the shared account.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(origin: Option<&str>, value: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&value)?.with_status(status), origin)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}
fn error(origin: Option<&str>, name: &str, status: u16) -> Result<Response> {
    reply(origin, json!({"error":name,"message":name}), status)
}

#[derive(Deserialize)]
struct Account {
    id: String,
    email: Option<String>,
    password_hash: Option<String>,
    provider: String,
}

pub(super) async fn handle(mut request: Request, env: &Env, delete: bool) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return error(o, "OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(o, "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error(o, "MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error(o, "RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    if !delete {
        let Some(token) = super::bearer_token(&request)? else {
            return error(o, "AuthenticationRequired", 401);
        };
        let Some(actor) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error(o, "InvalidToken", 401);
        };
        if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
            return error(o, "Forbidden", 403);
        }
        let row = db.prepare("SELECT id,atproto_did,email,password_hash,provider FROM forum_accounts WHERE id=?1 AND status='active' AND email_verified_at IS NOT NULL AND provider='email'")
          .bind_refs([&D1Type::Text(&actor.account_id)])?.first::<Account>(None).await?;
        let Some(account) = row else {
            return error(o, "AccountNotFound", 400);
        };
        let Some(email) = account.email else {
            return error(o, "AccountNotFound", 400);
        };
        let token = super::new_token();
        let hash = super::hash_token(&token);
        db.batch(vec![
          db.prepare("DELETE FROM atproto_account_deletion_tokens WHERE account_id=?1 OR expires_at<=CURRENT_TIMESTAMP").bind_refs([&D1Type::Text(&account.id)])?,
          db.prepare("INSERT INTO atproto_account_deletion_tokens(token_hash,account_id,expires_at) VALUES (?1,?2,datetime('now','+15 minutes'))").bind_refs([&D1Type::Text(&hash),&D1Type::Text(&account.id)])?,
        ]).await?;
        let base = super::site_return_origin(env, o)
            .unwrap_or_else(|| "https://www.baudeberries.com".into());
        let link = format!("{base}/dashboard#deleteAccountToken={token}");
        if super::is_local(env) {
            return reply(o, json!({"localDeleteToken":token}), 200);
        }
        if super::send_email_confirmation(
            env,
            &email,
            &link,
            "Confirme a exclusão da conta Baú de Berries",
            "Para excluir sua conta, abra este link em até 15 minutos: {verificationUrl}",
        )
        .await
        .is_err()
        {
            db.prepare("DELETE FROM atproto_account_deletion_tokens WHERE token_hash=?1")
                .bind_refs([&D1Type::Text(&hash)])?
                .run()
                .await?;
            return error(o, "EmailSendFailed", 503);
        }
        return reply(o, json!({}), 200);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return error(o, "InvalidRequest", 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return error(o, "InvalidRequest", 400);
    };
    let Some(did) = input["did"]
        .as_str()
        .filter(|v| v.starts_with("did:") && v.len() <= 2048)
    else {
        return error(o, "InvalidRequest", 400);
    };
    let Some(token) = input["token"]
        .as_str()
        .filter(|v| (32..=128).contains(&v.len()))
    else {
        return error(o, "InvalidToken", 400);
    };
    let Some(password) = input["password"].as_str().filter(|v| v.len() <= 1024) else {
        return error(o, "InvalidRequest", 400);
    };
    let hash = super::hash_token(token);
    let row = db.prepare("SELECT a.id,a.atproto_did,a.email,a.password_hash,a.provider FROM forum_accounts a JOIN atproto_account_deletion_tokens t ON t.account_id=a.id WHERE a.atproto_did=?1 AND t.token_hash=?2 AND t.expires_at>CURRENT_TIMESTAMP AND a.status='active'")
      .bind_refs([&D1Type::Text(did),&D1Type::Text(&hash)])?.first::<Account>(None).await?;
    let Some(account) = row else {
        return error(o, "InvalidToken", 400);
    };
    if account.provider != "email"
        || !account
            .password_hash
            .as_deref()
            .is_some_and(|p| crate::account_auth::verify_password(password, p))
    {
        return error(o, "InvalidPassword", 400);
    }
    if !erase_account(env, &account.id, &hash).await? {
        return error(o, "AccountDeletionConflict", 409);
    }
    reply(o, json!({}), 200)
}

/// Exclui a conta e seus dados após validar o desafio dentro da transação.
async fn erase_account(env: &Env, id: &str, hash: &str) -> Result<bool> {
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Object {
        object_key: String,
    }
    let objects = db.prepare("SELECT object_key FROM forum_media WHERE owner_account_id=?1 UNION SELECT object_key FROM atproto_blobs WHERE account_id=?1")
      .bind_refs([&D1Type::Text(id)])?.all().await?.results::<Object>()?;
    // Guard the token and the last administrator inside the transaction.
    let guard = "EXISTS(SELECT 1 FROM atproto_account_deletion_tokens WHERE account_id=?1 AND token_hash=?2 AND expires_at>CURRENT_TIMESTAMP) AND (NOT EXISTS(SELECT 1 FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin') OR (SELECT COUNT(DISTINCT account_id) FROM site_account_roles WHERE role_key='site_admin')>1)";
    db.batch(vec![
      db.prepare(format!("UPDATE forum_posts SET status='deleted',author_display_name='Conta removida',author_avatar_url=NULL,updated_at=CURRENT_TIMESTAMP WHERE author_account_id=?1 AND {guard}")).bind_refs([&D1Type::Text(id),&D1Type::Text(hash)])?,
      db.prepare(format!("DELETE FROM forum_accounts WHERE id=?1 AND {guard}")).bind_refs([&D1Type::Text(id),&D1Type::Text(hash)])?,
    ]).await?;
    let exists = db
        .prepare("SELECT id FROM forum_accounts WHERE id=?1")
        .bind_refs([&D1Type::Text(id)])?
        .first::<String>(Some("id"))
        .await?
        .is_some();
    if exists {
        return Ok(false);
    }
    let bucket = env.bucket("OBJECTS")?;
    for object in objects {
        let _ = bucket.delete(&object.object_key).await;
    }
    Ok(true)
}

/// Solicita a confirmação por e-mail para a conta da sessão compartilhada.
#[cfg(target_arch = "wasm32")]
pub(super) async fn request_shared(env: &Env, id: &str) -> Result<Value> {
    let db = env.d1("DB")?;
    let row = db.prepare("SELECT email FROM forum_accounts WHERE id=?1 AND status='active' AND email_verified_at IS NOT NULL")
        .bind_refs([&D1Type::Text(id)])?.first::<Value>(None).await?;
    let Some(email) = row.as_ref().and_then(|r| r["email"].as_str()) else {
        return Err(worker::Error::RustError("VerifiedEmailRequired".into()));
    };
    let token = super::new_token();
    let hash = super::hash_token(&token);
    db.batch(vec![
        db.prepare("DELETE FROM atproto_account_deletion_tokens WHERE account_id=?1 OR expires_at<=CURRENT_TIMESTAMP")
            .bind_refs([&D1Type::Text(id)])?,
        db.prepare("INSERT INTO atproto_account_deletion_tokens(token_hash,account_id,expires_at) VALUES (?1,?2,datetime('now','+15 minutes'))")
            .bind_refs([&D1Type::Text(&hash),&D1Type::Text(id)])?,
    ]).await?;
    if super::is_local(env) {
        return Ok(json!({"localToken":token}));
    }
    if super::account_email_challenges::deliver_code(
        env,
        email,
        &token,
        &hash,
        "Confirmação de exclusão da conta Baú de Berries",
    )
    .await
    .is_err()
    {
        db.prepare("DELETE FROM atproto_account_deletion_tokens WHERE token_hash=?1")
            .bind_refs([&D1Type::Text(&hash)])?
            .run()
            .await?;
        return Err(worker::Error::RustError("EmailDeliveryFailed".into()));
    }
    Ok(json!({}))
}

/// Exige sessão, CSRF e código de e-mail. Contas com senha também exigem a senha.
#[cfg(target_arch = "wasm32")]
pub(super) async fn delete_shared(
    env: &Env,
    id: &str,
    token: &str,
    password: &str,
) -> Result<&'static str> {
    let db = env.d1("DB")?;
    let hash = super::hash_token(token);
    let account = db.prepare("SELECT a.id,a.atproto_did,a.email,a.password_hash,a.provider FROM forum_accounts a JOIN atproto_account_deletion_tokens t ON t.account_id=a.id WHERE a.id=?1 AND t.token_hash=?2 AND t.expires_at>CURRENT_TIMESTAMP AND a.status='active' AND a.email_verified_at IS NOT NULL")
        .bind_refs([&D1Type::Text(id), &D1Type::Text(&hash)])?.first::<Account>(None).await?;
    let Some(account) = account else {
        return Ok("INVALID_TOKEN");
    };
    if account.provider == "email"
        && !account
            .password_hash
            .as_deref()
            .is_some_and(|p| crate::account_auth::verify_password(password, p))
    {
        return Ok("INVALID_PASSWORD");
    }
    if !erase_account(env, id, &hash).await? {
        return Ok("ACCOUNT_DELETION_CONFLICT");
    }
    Ok("OK")
}

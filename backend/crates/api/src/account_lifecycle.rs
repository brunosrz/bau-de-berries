//! Reversible account deactivation, with a restricted activation session.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(origin: Option<&str>, name: &str, status: u16) -> Result<Response> {
    super::api_cors_response(
        Response::from_json(&json!({"error":name,"message":name}))?.with_status(status),
        origin,
    )
}

pub(super) async fn handle(mut request: Request, env: &Env, activate: bool) -> Result<Response> {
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
    let Some(token) = super::bearer_token(&request)? else {
        return error(o, "AuthenticationRequired", 401);
    };
    let session = if activate {
        super::atproto_session_from_token_including_inactive(&token, env, "com.atproto.access")
            .await?
    } else {
        super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    };
    let Some(actor) = session else {
        return error(o, "InvalidToken", 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return error(o, "Forbidden", 403);
    }
    let db = env.d1("DB")?;
    let id = D1Type::Text(&actor.account_id);
    if activate {
        let result = db.prepare("UPDATE forum_accounts SET status='active' WHERE id=?1 AND status='suspended' AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1) AND NOT EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND (takedown=1 OR deactivated=1))")
          .bind_refs([&id])?.run().await?;
        if result.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return error(o, "AccountNotDeactivated", 400);
        }
        db.prepare("DELETE FROM atproto_account_deactivations WHERE account_id=?1")
            .bind_refs([&id])?
            .run()
            .await?;
    } else {
        let bytes = request.bytes().await?;
        if bytes.len() > 4096 {
            return error(o, "InvalidRequest", 400);
        }
        let input: Value = if bytes.is_empty() {
            json!({})
        } else {
            match serde_json::from_slice(&bytes) {
                Ok(v) => v,
                Err(_) => return error(o, "InvalidRequest", 400),
            }
        };
        let delete_after = match input.get("deleteAfter") {
            None => String::new(),
            Some(v) => match v.as_str().filter(|s| {
                s.len() <= 64
                    && s.contains('T')
                    && (s.ends_with('Z')
                        || s.get(10..)
                            .is_some_and(|v| v.contains('+') || v.contains('-')))
            }) {
                Some(s) => s.to_owned(),
                None => return error(o, "InvalidRequest", 400),
            },
        };
        if !delete_after.is_empty() {
            let valid = db
                .prepare("SELECT datetime(?1) AS parsed")
                .bind_refs([&D1Type::Text(&delete_after)])?
                .first::<Value>(None)
                .await?;
            if valid.as_ref().is_none_or(|v| v["parsed"].is_null()) {
                return error(o, "InvalidRequest", 400);
            }
        }
        let guard = "EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND status='active') AND (NOT EXISTS(SELECT 1 FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin') OR (SELECT COUNT(DISTINCT r.account_id) FROM site_account_roles r JOIN forum_accounts a ON a.id=r.account_id WHERE r.role_key='site_admin' AND a.status='active')>1)";
        let result = db.batch(vec![
          db.prepare(format!("INSERT INTO atproto_account_deactivations(account_id,delete_after) SELECT ?1,nullif(?2,'') WHERE {guard} ON CONFLICT(account_id) DO NOTHING")).bind_refs([&id,&D1Type::Text(&delete_after)])?,
          db.prepare("UPDATE forum_accounts SET status='suspended' WHERE id=?1 AND status='active' AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
          db.prepare("DELETE FROM forum_sessions WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
          db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
          db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
        ]).await?;
        if result
            .first()
            .and_then(|r| r.meta().ok().flatten())
            .and_then(|m| m.changes)
            .unwrap_or(0)
            == 0
        {
            return error(o, "AccountDeactivationConflict", 409);
        }
    }
    super::api_cors_response(Response::from_json(&json!({}))?, o)
}

/// Desativa a identidade compartilhada e revoga todas as sessões.
#[cfg(target_arch = "wasm32")]
pub(super) async fn deactivate_shared(env: &Env, account: &str) -> Result<bool> {
    let db = env.d1("DB")?;
    let id = D1Type::Text(account);
    let guard = "EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND status='active') AND (NOT EXISTS(SELECT 1 FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin') OR (SELECT COUNT(DISTINCT r.account_id) FROM site_account_roles r JOIN forum_accounts a ON a.id=r.account_id WHERE r.role_key='site_admin' AND a.status='active')>1)";
    let result = db.batch(vec![
        db.prepare(format!("INSERT INTO atproto_account_deactivations(account_id,delete_after) SELECT ?1,NULL WHERE {guard} ON CONFLICT(account_id) DO NOTHING")).bind_refs([&id])?,
        db.prepare("UPDATE forum_accounts SET status='suspended' WHERE id=?1 AND status='active' AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
        db.prepare("DELETE FROM forum_sessions WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
        db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
        db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1)").bind_refs([&id])?,
    ]).await?;
    Ok(result
        .first()
        .and_then(|r| r.meta().ok().flatten())
        .and_then(|m| m.changes)
        .unwrap_or(0)
        > 0)
}

/// Reativa somente contas suspensas pelo próprio titular após autenticação válida.
pub(super) async fn reactivate_after_login(env: &Env, account: &str) -> Result<bool> {
    let db = env.d1("DB")?;
    let id = D1Type::Text(account);
    let result = db.batch(vec![
        db.prepare("UPDATE forum_accounts SET status='active' WHERE id=?1 AND status='suspended' AND EXISTS(SELECT 1 FROM atproto_account_deactivations WHERE account_id=?1) AND NOT EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND (takedown=1 OR deactivated=1))").bind_refs([&id])?,
        db.prepare("DELETE FROM atproto_account_deactivations WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND status='active')").bind_refs([&id])?,
    ]).await?;
    Ok(result
        .first()
        .and_then(|r| r.meta().ok().flatten())
        .and_then(|m| m.changes)
        .unwrap_or(0)
        > 0)
}

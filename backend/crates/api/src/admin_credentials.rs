//! Administrative credential revocation through the site's authorization policy.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(mut req: Request, env: &Env) -> Result<Response> {
    let fail =
        |error: &str, status| Ok(Response::from_json(&json!({"error":error}))?.with_status(status));
    if req.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return fail("InvalidToken", 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return fail("Forbidden", 403);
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
        return fail("Forbidden", 403);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 4096 {
        return fail("InvalidRequest", 413);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return fail("InvalidRequest", 400);
    };
    let Some(account) = input["account"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 2048)
    else {
        return fail("InvalidRequest", 400);
    };
    let target = db.prepare("SELECT id,atproto_did FROM forum_accounts WHERE atproto_did=?1 OR handle=?1 OR email=?1 LIMIT 1")
        .bind_refs([&D1Type::Text(account)])?.first::<Value>(None).await?;
    let Some(target) = target else {
        return fail("AccountNotFound", 400);
    };
    let Some(id) = target["id"].as_str() else {
        return fail("InternalError", 500);
    };
    let did = target["atproto_did"].as_str().unwrap_or(account);
    let audit = uuid::Uuid::new_v4().to_string();
    let id = D1Type::Text(id);
    db.batch(vec![
        db.prepare("UPDATE forum_accounts SET password_hash=NULL WHERE id=?1").bind_refs([&id])?,
        db.prepare("DELETE FROM forum_sessions WHERE account_id=?1").bind_refs([&id])?,
        db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND revoked_at IS NULL").bind_refs([&id])?,
        db.prepare("UPDATE atproto_app_passwords SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND revoked_at IS NULL").bind_refs([&id])?,
        db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1").bind_refs([&id])?,
        db.prepare("DELETE FROM account_password_reset_tokens WHERE account_id=?1").bind_refs([&id])?,
        db.prepare("INSERT INTO atproto_admin_audit(id,actor_account_id,target_did,action) VALUES (?1,?2,?3,'revokeAccountCredentials')")
            .bind_refs([&D1Type::Text(&audit), &D1Type::Text(&actor.account_id), &D1Type::Text(did)])?,
    ]).await?;
    Ok(Response::empty()?)
}

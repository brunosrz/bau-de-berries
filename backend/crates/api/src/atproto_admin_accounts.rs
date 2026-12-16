//! Account inspection through the site's existing authorization policy.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name}))?.with_status(status))
}

#[derive(Deserialize)]
struct Account {
    id: String,
    atproto_did: String,
    handle: String,
    email: Option<String>,
    email_confirmed_at: Option<String>,
    indexed_at: String,
}

fn view(account: Account) -> Value {
    let mut result = json!({
        "did":account.atproto_did,
        "handle":format!("{}.social.baudeberries.com",account.handle),
        "indexedAt":account.indexed_at
    });
    if let Some(email) = account.email {
        result["email"] = json!(email);
    }
    if let Some(date) = account.email_confirmed_at {
        result["emailConfirmedAt"] = json!(date);
    }
    result
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    // OAuth clients and app passwords cannot inherit site administration rights.
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return error("Forbidden", 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let subject = crate::authorization::SubjectAttributes {
        account_id: actor.account_id,
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &subject,
        crate::authorization::Action::ReadAccounts,
        None,
        None,
    )
    .allowed
    {
        return error("Forbidden", 403);
    }
    let url = request.url()?;
    let pairs: Vec<_> = url.query_pairs().collect();
    let one = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_ref())
    };
    const SELECT: &str = "SELECT id,atproto_did,handle,email,strftime('%Y-%m-%dT%H:%M:%fZ',email_verified_at) AS email_confirmed_at,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) AS indexed_at FROM forum_accounts";
    let rows = match method {
        "getAccountInfo" => {
            let Some(did) = one("did").filter(|v| v.starts_with("did:") && v.len() <= 2048) else {
                return error("InvalidRequest", 400);
            };
            let row = db
                .prepare(&format!("{SELECT} WHERE atproto_did = ?1"))
                .bind_refs([&D1Type::Text(did)])?
                .first::<Account>(None)
                .await?;
            return match row {
                Some(row) => Response::from_json(&view(row)),
                None => error("AccountNotFound", 400),
            };
        }
        "getAccountInfos" => {
            let dids: Vec<_> = pairs
                .iter()
                .filter(|(k, _)| k == "dids")
                .map(|(_, v)| v.as_ref())
                .collect();
            if dids.is_empty()
                || dids.len() > 100
                || dids
                    .iter()
                    .any(|v| !v.starts_with("did:") || v.len() > 2048)
            {
                return error("InvalidRequest", 400);
            }
            let ids = json!(dids).to_string();
            db.prepare(&format!(
                "{SELECT} WHERE atproto_did IN (SELECT value FROM json_each(?1)) ORDER BY id"
            ))
            .bind_refs([&D1Type::Text(&ids)])?
            .all()
            .await?
            .results::<Account>()?
        }
        "searchAccounts" => {
            let limit = match one("limit").unwrap_or("50").parse::<i32>() {
                Ok(n) if (1..=100).contains(&n) => n,
                _ => return error("InvalidRequest", 400),
            };
            let cursor = one("cursor").unwrap_or("");
            let email = one("email").unwrap_or("");
            if cursor.len() > 256 || email.len() > 320 {
                return error("InvalidRequest", 400);
            }
            let count = limit + 1;
            let rows = db.prepare(&format!("{SELECT} WHERE id > ?1 AND (?2 = '' OR lower(email) = lower(?2)) ORDER BY id LIMIT ?3"))
                .bind_refs([&D1Type::Text(cursor),&D1Type::Text(email),&D1Type::Integer(count)])?.all().await?.results::<Account>()?;
            let next = if rows.len() > limit as usize {
                rows.get(limit as usize - 1).map(|r| r.id.clone())
            } else {
                None
            };
            let accounts: Vec<_> = rows.into_iter().take(limit as usize).map(view).collect();
            let mut result = json!({"accounts":accounts});
            if let Some(cursor) = next {
                result["cursor"] = json!(cursor);
            }
            return Response::from_json(&result);
        }
        _ => return error("MethodNotImplemented", 404),
    };
    Response::from_json(&json!({"infos":rows.into_iter().map(view).collect::<Vec<_>>() }))
}

/// Reset a local account credential using the same password policy and session
/// revocation as the account recovery flow.
pub(super) async fn update_password(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return error("Forbidden", 403);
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
        return error("Forbidden", 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 8192 {
        return error("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(did) = input["did"]
        .as_str()
        .filter(|s| s.starts_with("did:") && s.len() <= 2048 && !s.contains(char::is_whitespace))
    else {
        return error("InvalidRequest", 400);
    };
    let Some(password) = input["password"]
        .as_str()
        .filter(|p| (12..=1024).contains(&p.len()) && !p.chars().any(char::is_control))
    else {
        return error("InvalidPassword", 400);
    };
    let target = db.prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND provider='email' AND status='active'")
        .bind_refs([&D1Type::Text(did)])?.first::<String>(Some("id")).await?;
    let Some(id) = target else {
        return error("AccountNotFound", 400);
    };
    let hash = crate::account_auth::hash_password(password, &super::new_token());
    let audit = uuid::Uuid::new_v4().to_string();
    let results = db.batch(vec![
        db.prepare("UPDATE forum_accounts SET password_hash=?1 WHERE id=?2 AND status='active' AND provider='email'")
          .bind_refs([&D1Type::Text(&hash), &D1Type::Text(&id)])?,
        db.prepare("DELETE FROM forum_sessions WHERE account_id=?1").bind_refs([&D1Type::Text(&id)])?,
        db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND revoked_at IS NULL").bind_refs([&D1Type::Text(&id)])?,
        db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1").bind_refs([&D1Type::Text(&id)])?,
        db.prepare("UPDATE atproto_app_passwords SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND revoked_at IS NULL").bind_refs([&D1Type::Text(&id)])?,
        db.prepare("DELETE FROM account_password_reset_tokens WHERE account_id=?1").bind_refs([&D1Type::Text(&id)])?,
        db.prepare("INSERT INTO atproto_admin_audit(id,actor_account_id,target_did,action) VALUES (?1,?2,?3,'updateAccountPassword')")
          .bind_refs([&D1Type::Text(&audit), &D1Type::Text(&actor.account_id), &D1Type::Text(did)])?,
    ]).await?;
    if results
        .first()
        .and_then(|r| r.meta().ok().flatten())
        .and_then(|m| m.changes)
        != Some(1)
    {
        return error("AccountNotFound", 400);
    }
    super::api_cors_response(Response::from_json(&json!({}))?, origin.as_deref())
}

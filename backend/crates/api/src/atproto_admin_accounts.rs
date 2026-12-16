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
    status: String,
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
    if account.status != "active" {
        result["deactivatedAt"] = json!(account.indexed_at);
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
    const SELECT: &str = "SELECT id,atproto_did,handle,email,strftime('%Y-%m-%dT%H:%M:%fZ',email_verified_at) AS email_confirmed_at,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) AS indexed_at,status FROM forum_accounts";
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

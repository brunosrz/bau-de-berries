//! Administrative account deletion using the site's authorization policy.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(mut req: Request, env: &Env) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(
            Response::from_json(&v)?.with_status(status),
            origin.as_deref(),
        )?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    let err = |name: &str, status| reply(json!({"error":name}), status);
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return err("OriginNotAllowed", 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if req.method() != Method::Post {
        return err("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return err("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return err("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return err("InvalidToken", 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return err("Forbidden", 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id.clone(),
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
        return err("Forbidden", 403);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 4096 {
        return err("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return err("InvalidRequest", 400);
    };
    let Some(did) = input["did"]
        .as_str()
        .filter(|s| s.starts_with("did:") && s.len() <= 2048)
    else {
        return err("InvalidRequest", 400);
    };
    #[derive(Deserialize)]
    struct Target {
        id: String,
    }
    let target = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1")
        .bind_refs([&D1Type::Text(did)])?
        .first::<Target>(None)
        .await?;
    let Some(target) = target else {
        return err("AccountNotFound", 400);
    };
    let keys=db.prepare("SELECT object_key FROM forum_media WHERE owner_account_id=?1 UNION SELECT object_key FROM atproto_blobs WHERE account_id=?1")
      .bind_refs([&D1Type::Text(&target.id)])?.all().await?.results::<super::SocialMediaKey>()?;
    let guard = "(NOT EXISTS(SELECT 1 FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin') OR (SELECT count(DISTINCT account_id) FROM site_account_roles WHERE role_key='site_admin')>1)";
    let audit = uuid::Uuid::new_v4().to_string();
    let results=db.batch(vec![
      db.prepare(&format!("INSERT INTO atproto_admin_audit(id,actor_account_id,target_did,action) SELECT ?2,?3,?4,'deleteAccount' WHERE EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1) AND {guard}"))
        .bind_refs([&D1Type::Text(&target.id),&D1Type::Text(&audit),&D1Type::Text(&actor.account_id),&D1Type::Text(did)])?,
      db.prepare(&format!("UPDATE forum_posts SET status='deleted',author_display_name='Conta removida',author_avatar_url=NULL,updated_at=CURRENT_TIMESTAMP WHERE author_account_id=?1 AND {guard}"))
        .bind_refs([&D1Type::Text(&target.id)])?,
      db.prepare(&format!("DELETE FROM forum_accounts WHERE id=?1 AND {guard}")).bind_refs([&D1Type::Text(&target.id)])?
    ]).await?;
    if results
        .last()
        .and_then(|r| r.meta().ok().flatten())
        .and_then(|m| m.changes)
        .unwrap_or(0)
        == 0
    {
        return err("AccountDeletionConflict", 409);
    }
    if let Ok(bucket) = env.bucket("OBJECTS") {
        for key in keys {
            let _ = bucket.delete(&key.object_key).await;
        }
    }
    reply(json!({}), 200)
}

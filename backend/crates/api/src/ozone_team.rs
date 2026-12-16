//! Ozone roles are scoped to the moderation service and never grant site roles.
use crate::authorization::{Permission, SiteRole};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use worker::{D1Database, D1Type, Env, Method, Request, Response, Result};

fn role_token(role: &str) -> Option<&'static str> {
    match role {
        "admin" => Some("tools.ozone.team.defs#roleAdmin"),
        "moderator" => Some("tools.ozone.team.defs#roleModerator"),
        "triage" => Some("tools.ozone.team.defs#roleTriage"),
        "verifier" => Some("tools.ozone.team.defs#roleVerifier"),
        _ => None,
    }
}
fn parse_role(token: &str) -> Option<&'static str> {
    ["admin", "moderator", "triage", "verifier"]
        .into_iter()
        .find(|r| role_token(r) == Some(token))
}
pub(super) async fn role(db: &D1Database, id: &str) -> Result<Option<String>> {
    db.prepare(
        "SELECT role FROM ozone_effective_team WHERE account_id=?1 AND disabled=0 AND deleted=0",
    )
    .bind_refs([&D1Type::Text(id)])?
    .first::<String>(Some("role"))
    .await
}

/// This projection is used exclusively by Ozone handlers. It never changes site authorization.
pub(super) async fn permissions(
    db: &D1Database,
    id: &str,
) -> Result<(Vec<SiteRole>, HashSet<Permission>)> {
    let (roles, _) = super::account_roles_and_permissions(db, id).await?;
    let mut permissions = HashSet::new();
    match role(db, id).await?.as_deref() {
        Some("admin") => {
            permissions.insert(Permission::SocialReportManage);
            permissions.insert(Permission::SiteAccountsRead);
            permissions.insert(Permission::SiteAccountsDelete);
        }
        Some("moderator" | "triage") => {
            permissions.insert(Permission::SocialReportManage);
            permissions.insert(Permission::SiteAccountsRead);
        }
        _ => {}
    }
    Ok((roles, permissions))
}
pub(super) async fn guard(req: &Request, env: &Env, path: &str) -> Result<Option<Response>> {
    let origin = req.headers().get("Origin")?;
    let reject = |status| {
        super::api_cors_response(
            Response::from_json(&json!({"error":"Forbidden"}))?.with_status(status),
            origin.as_deref(),
        )
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return Ok(Some(reject(403)?));
    }
    if req.method() == Method::Options {
        return Ok(None);
    }
    let Some(token) = super::bearer_token(req)? else {
        return Ok(Some(reject(401)?));
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return Ok(Some(reject(401)?));
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() || actor.status != "active" {
        return Ok(Some(reject(403)?));
    }
    let db = env.d1("DB")?;
    let current = role(&db, &actor.account_id).await?;
    let allowed = match current.as_deref() {
        Some("triage" | "verifier") if path.starts_with("/xrpc/tools.ozone.setting.") => true,
        Some("admin" | "moderator") => true,
        Some("triage") => {
            req.method() == Method::Get && !path.starts_with("/xrpc/tools.ozone.team.")
        }
        Some("verifier") => path.starts_with("/xrpc/tools.ozone.verification."),
        _ => false,
    };
    if !allowed {
        return Ok(Some(reject(403)?));
    }
    db.prepare("INSERT INTO ozone_team_activity(account_id,last_active) VALUES (?1,CURRENT_TIMESTAMP) ON CONFLICT(account_id) DO UPDATE SET last_active=excluded.last_active WHERE last_active<datetime('now','-1 minute')")
      .bind_refs([&D1Type::Text(&actor.account_id)])?.run().await?;
    Ok(None)
}

#[derive(Deserialize)]
struct Member {
    did: String,
    role: String,
    disabled: i32,
    created_at: Option<String>,
    updated_at: Option<String>,
    updated_by: Option<String>,
}
const SELECT: &str = "SELECT did,role,disabled,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) created_at,strftime('%Y-%m-%dT%H:%M:%fZ',updated_at) updated_at,updated_by FROM ozone_effective_team";
fn view(m: Member) -> Value {
    let mut v = json!({"did":m.did,"role":role_token(&m.role),"disabled":m.disabled!=0});
    if let Some(t) = m.created_at {
        v["createdAt"] = json!(t);
    }
    if let Some(t) = m.updated_at {
        v["updatedAt"] = json!(t);
    }
    if let Some(d) = m.updated_by {
        v["lastUpdatedBy"] = json!(d);
    }
    v
}
pub(super) async fn member_by_did(db: &D1Database, did: &str) -> Result<Option<Value>> {
    Ok(db
        .prepare(&format!("{SELECT} WHERE did=?1"))
        .bind_refs([&D1Type::Text(did)])?
        .first::<Member>(None)
        .await?
        .map(view))
}
pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    if !super::request_origin_allowed(o, env) {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, POST, OPTIONS");
    }
    let read = matches!(method, "listMembers" | "listOnlineMembers");
    if req.method() != if read { Method::Get } else { Method::Post } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    let db = env.d1("DB")?;
    if actor.privileged != 1
        || actor.app_password_id.is_some()
        || actor.status != "active"
        || role(&db, &actor.account_id).await?.as_deref() != Some("admin")
    {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if read {
        let p: Vec<_> = req.url()?.query_pairs().into_owned().collect();
        let one = |k: &str| {
            p.iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.as_str())
                .unwrap_or("")
        };
        let limit = if one("limit").is_empty() {
            Some(50)
        } else {
            one("limit").parse::<i32>().ok()
        };
        let offset = if one("cursor").is_empty() {
            Some(0)
        } else {
            one("cursor").parse::<i32>().ok()
        };
        let (Some(limit), Some(offset)) = (limit, offset) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        if !(1..=100).contains(&limit)
            || !(0..=1000000).contains(&offset)
            || !matches!(one("disabled"), "" | "true" | "false")
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        if method == "listOnlineMembers" {
            let rows=db.prepare("SELECT t.did,strftime('%Y-%m-%dT%H:%M:%fZ',a.last_active) lastActive FROM ozone_effective_team t JOIN ozone_team_activity a ON a.account_id=t.account_id WHERE t.disabled=0 AND t.deleted=0 AND a.last_active>datetime('now','-5 minutes') ORDER BY a.last_active DESC LIMIT ?1")
              .bind_refs([&D1Type::Integer(limit)])?.all().await?.results::<Value>()?;
            return reply(json!({"members":rows}), 200);
        }
        let roles: Vec<_> = p
            .iter()
            .filter(|(k, _)| k == "roles")
            .map(|(_, v)| v.as_str())
            .collect();
        if roles.iter().any(|r| parse_role(r).is_none()) {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let roles = serde_json::to_string(&roles).unwrap_or_default();
        let sql = format!(
            "{SELECT} WHERE deleted=0 AND (?1='' OR did LIKE '%'||?1||'%') AND
          (?2='' OR disabled=CASE ?2 WHEN 'true' THEN 1 ELSE 0 END) AND
          (?3='[]' OR role IN (SELECT CASE value
           WHEN 'tools.ozone.team.defs#roleAdmin' THEN 'admin'
           WHEN 'tools.ozone.team.defs#roleModerator' THEN 'moderator'
           WHEN 'tools.ozone.team.defs#roleTriage' THEN 'triage'
           WHEN 'tools.ozone.team.defs#roleVerifier' THEN 'verifier' END FROM json_each(?3)))
          ORDER BY did LIMIT ?4 OFFSET ?5"
        );
        let rows = db
            .prepare(&sql)
            .bind_refs([
                &D1Type::Text(one("q")),
                &D1Type::Text(one("disabled")),
                &D1Type::Text(&roles),
                &D1Type::Integer(limit + 1),
                &D1Type::Integer(offset),
            ])?
            .all()
            .await?
            .results::<Member>()?;
        let more = rows.len() > limit as usize;
        let mut out =
            json!({"members":rows.into_iter().take(limit as usize).map(view).collect::<Vec<_>>()});
        if more {
            out["cursor"] = json!((offset + limit).to_string());
        }
        return reply(out, 200);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 16384 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(did) = input["did"]
        .as_str()
        .filter(|s| crate::atproto_data::document_url(s).is_some())
    else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let target = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(did)])?
        .first::<String>(Some("id"))
        .await?;
    let Some(target) = target else {
        return reply(json!({"error":"MemberNotFound"}), 400);
    };
    let global_admin=db.prepare("SELECT 1 found FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin' AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP)")
      .bind_refs([&D1Type::Text(&target)])?.first::<i32>(Some("found")).await?.is_some();
    let current = db
        .prepare("SELECT role,disabled FROM ozone_effective_team WHERE account_id=?1 AND deleted=0")
        .bind_refs([&D1Type::Text(&target)])?
        .first::<Value>(None)
        .await?;
    if method == "addMember" && current.is_some() {
        return reply(json!({"error":"MemberAlreadyExists"}), 400);
    }
    if method != "addMember" && current.is_none() {
        return reply(json!({"error":"MemberNotFound"}), 400);
    }
    if global_admin || target == actor.account_id && method == "deleteMember" {
        return reply(
            json!({"error":if method=="deleteMember" && target==actor.account_id {"CannotDeleteSelf"} else {"Forbidden"}}),
            400,
        );
    }
    let requested = match input.get("role") {
        Some(v) => match v.as_str().and_then(parse_role) {
            Some(r) => Some(r),
            None => return reply(json!({"error":"InvalidRequest"}), 400),
        },
        None => None,
    };
    if method == "addMember" && requested.is_none() {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let role_value = requested
        .or_else(|| current.as_ref().and_then(|v| v["role"].as_str()))
        .unwrap_or("moderator");
    let disabled = match input.get("disabled") {
        Some(v) => match v.as_bool() {
            Some(b) => i32::from(b),
            None => return reply(json!({"error":"InvalidRequest"}), 400),
        },
        None => current
            .as_ref()
            .and_then(|v| v["disabled"].as_i64())
            .unwrap_or(0) as i32,
    };
    let deleted = i32::from(method == "deleteMember");
    let audit = uuid::Uuid::new_v4().to_string();
    // Recheck authority and protected site administrators inside the same D1 transaction.
    let results=db.batch(vec![
      db.prepare("INSERT INTO ozone_team_members(account_id,role,disabled,deleted,updated_by) SELECT ?1,?2,?3,?4,?5 WHERE EXISTS(SELECT 1 FROM ozone_effective_team WHERE account_id=?6 AND role='admin' AND disabled=0 AND deleted=0) AND NOT EXISTS(SELECT 1 FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin' AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP)) ON CONFLICT(account_id) DO UPDATE SET role=excluded.role,disabled=excluded.disabled,deleted=excluded.deleted,updated_by=excluded.updated_by,updated_at=CURRENT_TIMESTAMP RETURNING account_id")
       .bind_refs([&D1Type::Text(&target),&D1Type::Text(role_value),&D1Type::Integer(disabled),&D1Type::Integer(deleted),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&actor.account_id)])?,
      db.prepare("INSERT INTO ozone_team_audit(id,actor_did,target_did,action,role,disabled) SELECT ?1,?2,?3,?4,?5,?6 WHERE EXISTS(SELECT 1 FROM ozone_team_members WHERE account_id=?7 AND updated_by=?2)")
       .bind_refs([&D1Type::Text(&audit),&D1Type::Text(&actor.atproto_did),&D1Type::Text(did),&D1Type::Text(method),&D1Type::Text(role_value),&D1Type::Integer(disabled),&D1Type::Text(&target)])?
    ]).await?;
    if results[0].results::<Value>()?.is_empty() {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if deleted == 1 {
        return reply(json!({}), 200);
    }
    let member = db
        .prepare(&format!("{SELECT} WHERE account_id=?1"))
        .bind_refs([&D1Type::Text(&target)])?
        .first::<Member>(None)
        .await?;
    match member {
        Some(m) => reply(view(m), 200),
        None => reply(json!({"error":"MemberNotFound"}), 400),
    }
}

//! Ozone service discovery for the shared Baú deployment.
use serde_json::json;
use worker::{Env, Method, Request, Response, Result};

pub(super) async fn handle(req: Request, env: &Env, method: &str) -> Result<Response> {
    use crate::authorization::{Action, SubjectAttributes, authorize};
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |body, status| {
        let mut response =
            super::api_cors_response(Response::from_json(&body)?.with_status(status), o)?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(o, env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, OPTIONS");
    }
    if req.method() != Method::Get {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::ozone_team::permissions(&db, &actor.account_id).await?;
    let principal = SubjectAttributes {
        account_id: actor.account_id,
        active: actor.status == "active",
        roles: roles.into_iter().collect(),
        permissions,
    };
    let admin = authorize(&principal, Action::ManageAccountCredentials, None, None).allowed;
    let moderator = authorize(&principal, Action::ManageReports, None, None).allowed;
    if !admin && !moderator {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if method == "getCapabilities" {
        return reply(json!({"notifications":{"channels":["inApp"]}}), 200);
    }
    let role = match super::ozone_team::role(&db, &principal.account_id)
        .await?
        .as_deref()
    {
        Some("admin") => "tools.ozone.team.defs#roleAdmin",
        Some("triage") => "tools.ozone.team.defs#roleTriage",
        _ => "tools.ozone.team.defs#roleModerator",
    };
    let url = if super::is_local(env) {
        req.url()?.origin().ascii_serialization()
    } else {
        "https://api.baudeberries.com".to_owned()
    };
    reply(
        json!({"appview":{"url":url},"pds":{"url":url},"chat":{"url":url},"viewer":{"role":role}}),
        200,
    )
}

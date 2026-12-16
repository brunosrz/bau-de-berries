//! Public curated suggestions, managed with the site's administrative authorization.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(mut req: Request, env: &Env, write: bool) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let reply = |body: Value, status| {
        let mut response = super::api_cors_response(
            Response::from_json(&body)?.with_status(status),
            origin.as_deref(),
        )?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if req.method() != if write { Method::Post } else { Method::Get } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let db = env.d1("DB")?;
    if !write {
        let rows = db.prepare("SELECT s.tag,s.subject_type,s.subject FROM atproto_tagged_suggestions s
          WHERE NOT EXISTS(SELECT 1 FROM atproto_subject_status t WHERE t.subject_key=s.subject AND (t.takedown=1 OR t.deactivated=1))
          AND ((s.subject_type='actor' AND EXISTS(SELECT 1 FROM atproto_public_actors a WHERE a.did=s.subject))
          OR (s.subject_type='feed' AND EXISTS(SELECT 1 FROM atproto_public_feed_generators f WHERE f.uri=s.subject)))
          ORDER BY s.position,s.tag,s.subject_type,s.subject")
          .all().await?.results::<Value>()?;
        return reply(
            json!({"suggestions":rows.iter().map(|r| json!({"tag":r["tag"],"subjectType":r["subject_type"],"subject":r["subject"]})).collect::<Vec<_>>()}),
            200,
        );
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id,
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
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 65536 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(items) = input["suggestions"].as_array().filter(|v| v.len() <= 100) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let mut seen = std::collections::BTreeSet::new();
    for item in items {
        let (Some(tag), Some(kind), Some(subject)) = (
            item["tag"].as_str(),
            item["subjectType"].as_str(),
            item["subject"].as_str(),
        ) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        if tag.trim().is_empty()
            || tag.len() > 80
            || subject.len() > 2048
            || !matches!(kind, "actor" | "feed")
            || !seen.insert((tag.to_owned(), kind.to_owned(), subject.to_owned()))
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let exists = if kind == "actor" {
            db.prepare("SELECT 1 AS ok FROM atproto_public_actors WHERE did=?1 AND NOT EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?1 AND (takedown=1 OR deactivated=1))")
                .bind_refs([&D1Type::Text(subject)])?.first::<Value>(None).await?
        } else {
            db.prepare("SELECT 1 AS ok FROM atproto_public_feed_generators WHERE uri=?1 AND NOT EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?1 AND (takedown=1 OR deactivated=1))")
                .bind_refs([&D1Type::Text(subject)])?.first::<Value>(None).await?
        };
        if exists.is_none() {
            return reply(json!({"error":"InvalidSubject"}), 400);
        }
    }
    let encoded = input["suggestions"].to_string();
    db.batch(vec![
        db.prepare("DELETE FROM atproto_tagged_suggestions"),
        db.prepare("INSERT INTO atproto_tagged_suggestions(tag,subject_type,subject,position) SELECT json_extract(value,'$.tag'),json_extract(value,'$.subjectType'),json_extract(value,'$.subject'),CAST(key AS INTEGER) FROM json_each(?1)")
            .bind_refs([&D1Type::Text(&encoded)])?,
    ]).await?;
    reply(json!({}), 200)
}

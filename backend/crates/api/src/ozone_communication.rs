//! Administrative communication templates shared by moderation workflows.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(origin: Option<&str>, body: Value, status: u16) -> Result<Response> {
    let mut response =
        super::api_cors_response(Response::from_json(&body)?.with_status(status), origin)?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

#[derive(Deserialize)]
struct Template {
    id: String,
    name: String,
    subject: String,
    content_markdown: String,
    lang: Option<String>,
    disabled: i32,
    last_updated_by: String,
    created_at: String,
    updated_at: String,
}

fn view(row: Template) -> Value {
    let mut value = json!({"id":row.id,"name":row.name,"subject":row.subject,
        "contentMarkdown":row.content_markdown,"disabled":row.disabled != 0,
        "lastUpdatedBy":row.last_updated_by,"createdAt":row.created_at,"updatedAt":row.updated_at});
    if let Some(lang) = row.lang {
        value["lang"] = json!(lang);
    }
    value
}

fn valid_text(value: &Value, max: usize) -> bool {
    value
        .as_str()
        .is_some_and(|s| !s.trim().is_empty() && s.len() <= max && !s.contains('\0'))
}

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, POST, OPTIONS");
    }
    let list = method == "listTemplates";
    if req.method() != if list { Method::Get } else { Method::Post } {
        return reply(o, json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return reply(o, json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(o, json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(o, json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id,
        active: actor.status == "active",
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
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    if list {
        let rows = db
            .prepare("SELECT * FROM ozone_communication_templates ORDER BY name,id")
            .all()
            .await?
            .results::<Template>()?;
        return reply(
            o,
            json!({"communicationTemplates":rows.into_iter().map(view).collect::<Vec<_>>() }),
            200,
        );
    }
    let bytes = req.bytes().await?;
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if bytes.len() > 131072 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let did = &actor.atproto_did;
    if method == "createTemplate" {
        if !valid_text(&input["name"], 128)
            || !valid_text(&input["subject"], 512)
            || !valid_text(&input["contentMarkdown"], 65536)
            || input.get("lang").is_some_and(|v| !valid_text(v, 64))
        {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let lang = input["lang"].as_str().unwrap_or("");
        let row = db.prepare("INSERT INTO ozone_communication_templates(id,name,subject,content_markdown,lang,last_updated_by) VALUES (?1,?2,?3,?4,NULLIF(?5,''),?6) ON CONFLICT(name) DO NOTHING RETURNING *")
            .bind_refs([&D1Type::Text(&id),&D1Type::Text(input["name"].as_str().unwrap()),&D1Type::Text(input["subject"].as_str().unwrap()),&D1Type::Text(input["contentMarkdown"].as_str().unwrap()),&D1Type::Text(lang),&D1Type::Text(did)])?
            .first::<Template>(None).await?;
        return match row {
            Some(row) => reply(o, view(row), 200),
            None => reply(o, json!({"error":"DuplicateTemplateName"}), 400),
        };
    }
    let Some(id) = input["id"]
        .as_str()
        .filter(|s| s.len() <= 128 && !s.is_empty())
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if method == "deleteTemplate" {
        db.prepare("DELETE FROM ozone_communication_templates WHERE id=?1")
            .bind_refs([&D1Type::Text(id)])?
            .run()
            .await?;
        return Response::empty();
    }
    for (field, max) in [
        ("name", 128),
        ("subject", 512),
        ("contentMarkdown", 65536),
        ("lang", 64),
    ] {
        if input.get(field).is_some_and(|v| !valid_text(v, max)) {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
    }
    if input.get("disabled").is_some_and(|v| !v.is_boolean()) {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let duplicate = db.prepare("SELECT id FROM ozone_communication_templates WHERE name=json_extract(?1,'$.name') AND id<>?2")
        .bind_refs([&D1Type::Text(&input.to_string()),&D1Type::Text(id)])?.first::<Value>(None).await?;
    if duplicate.is_some() {
        return reply(o, json!({"error":"DuplicateTemplateName"}), 400);
    }
    let row = db.prepare("UPDATE ozone_communication_templates SET name=COALESCE(json_extract(?1,'$.name'),name),subject=COALESCE(json_extract(?1,'$.subject'),subject),content_markdown=COALESCE(json_extract(?1,'$.contentMarkdown'),content_markdown),lang=COALESCE(json_extract(?1,'$.lang'),lang),disabled=COALESCE(json_extract(?1,'$.disabled'),disabled),last_updated_by=?2,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?3 RETURNING *")
        .bind_refs([&D1Type::Text(&input.to_string()),&D1Type::Text(did),&D1Type::Text(id)])?.first::<Template>(None).await?;
    match row {
        Some(row) => reply(o, view(row), 200),
        None => reply(o, json!({"error":"TemplateNotFound"}), 400),
    }
}

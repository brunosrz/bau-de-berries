//! Owner-submitted appeals against shared moderation events.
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
        return err("Forbidden", 403);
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
    if actor.status != "active" {
        return err("AccountTakedown", 403);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 32768 {
        return err("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return err("InvalidRequest", 400);
    };
    let subject = &input["subject"];
    if !super::atproto_moderation::valid_subject(subject) {
        return err("InvalidAppealSubject", 400);
    }
    let key = subject["uri"]
        .as_str()
        .or_else(|| subject["did"].as_str())
        .unwrap_or("");
    if key != actor.atproto_did && !key.starts_with(&format!("at://{}/", actor.atproto_did)) {
        return err("InvalidAppealSubject", 400);
    }
    let reason = match input.get("reason") {
        None | Some(Value::Null) => "",
        Some(v) => match v
            .as_str()
            .filter(|s| s.len() <= 20000 && s.chars().count() <= 2000)
        {
            Some(s) => s,
            None => return err("InvalidRequest", 400),
        },
    };
    let tool = input.get("modTool").filter(|v| !v.is_null());
    if tool.is_some_and(|v| {
        v["name"]
            .as_str()
            .is_none_or(|s| s.is_empty() || s.len() > 256)
    }) {
        return err("InvalidRequest", 400);
    }
    let action = &input["action"];
    let id = action["id"].as_i64().unwrap_or(0);
    let label = action["val"].as_str().unwrap_or("");
    if !action.is_null()
        && !(id > 0 || !label.is_empty() || action.as_object().is_some_and(|v| v.is_empty()))
    {
        return err("InvalidAppealSubject", 400);
    }
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Event {
        id: i64,
        open: i32,
    }
    let event=db.prepare("SELECT id,CASE WHEN julianday(created_at,'+6 months','floor')>julianday('now') THEN 1 ELSE 0 END open
      FROM ozone_moderation_events WHERE subject_key=?1 AND state='applied'
      AND (event_type='modEventTakedown' OR (event_type='modEventLabel' AND coalesce(json_array_length(event_json,'$.createLabelVals'),0)>0))
      AND (?2=0 OR id=?2) AND (?3='' OR EXISTS(SELECT 1 FROM json_each(event_json,'$.createLabelVals') WHERE value=?3))
      AND (?4=0 OR event_type='modEventTakedown') ORDER BY id DESC LIMIT 1")
      .bind_refs([&D1Type::Text(key),&D1Type::Text(&id.to_string()),&D1Type::Text(label),
       &D1Type::Integer(if action.is_object() && action.as_object().is_some_and(|v|v.is_empty()){1}else{0})])?
      .first::<Event>(None).await?;
    let Some(event) = event else {
        return err(
            if id > 0 || !label.is_empty() {
                "AlreadyAppealed"
            } else {
                "NotAppealable"
            },
            403,
        );
    };
    if event.open == 0 {
        return err("AppealWindowExpired", 403);
    }
    let report_id = uuid::Uuid::new_v4().to_string();
    let subject_json = subject.to_string();
    let tool_json = tool.map(Value::to_string).unwrap_or_default();
    // The conditional insert serializes duplicate checks with creation on D1.
    let inserted=db.prepare("INSERT INTO forum_reports(id,reporter_account_id,subject_json,reason_type,reason,mod_tool_json,appealed_event_id)
      SELECT ?1,?2,?3,'com.atproto.moderation.defs#reasonAppeal',nullif(?4,''),nullif(?5,''),?6
      WHERE NOT EXISTS(SELECT 1 FROM forum_reports WHERE appealed_event_id=?6)
      AND NOT EXISTS(SELECT 1 FROM forum_reports WHERE reason_type='com.atproto.moderation.defs#reasonAppeal'
        AND coalesce(json_extract(subject_json,'$.uri'),json_extract(subject_json,'$.did'))=?7
        AND (status IN ('open','reviewing') OR coalesce(reviewed_at,created_at)>=(SELECT created_at FROM ozone_moderation_events WHERE id=?6)))")
      .bind_refs([&D1Type::Text(&report_id),&D1Type::Text(&actor.account_id),&D1Type::Text(&subject_json),
      &D1Type::Text(reason),&D1Type::Text(&tool_json),&D1Type::Text(&event.id.to_string()),&D1Type::Text(key)])?.run().await?;
    if inserted.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        return err("AlreadyAppealed", 403);
    }
    let params = vec![("subject".to_string(), key.to_string())];
    let (mut view, status) = super::ozone_inbox_views::handle(
        &db,
        env,
        &actor.account_id,
        "getActionedSubject",
        &params,
    )
    .await?;
    if status != 200 {
        return reply(view, status);
    }
    if let Some(action) = view["actions"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["id"].as_i64() == Some(event.id)))
        .cloned()
    {
        view["latestAction"] = action;
    }
    if let Some(obj) = view.as_object_mut() {
        obj.remove("actions");
    }
    reply(view, 200)
}

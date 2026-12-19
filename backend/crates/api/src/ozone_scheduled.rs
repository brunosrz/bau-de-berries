//! Durable account moderation scheduling. Only site administrators may schedule takedowns.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(o: Option<&str>, v: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}

#[derive(Deserialize)]
struct Job {
    id: String,
    did: String,
    actor_id: String,
    actor_did: String,
    action_json: String,
    tool_json: Option<String>,
    execute_at: Option<String>,
    execute_after: Option<String>,
    execute_until: Option<String>,
    status: String,
    execution_event_id: Option<i64>,
    failure: Option<String>,
    created_at: String,
    updated_at: String,
}
const SELECT: &str = "SELECT id,did,actor_id,actor_did,action_json,tool_json,execute_at,execute_after,execute_until,status,execution_event_id,failure,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) created_at,strftime('%Y-%m-%dT%H:%M:%fZ',updated_at) updated_at FROM ozone_scheduled_moderation";

fn view(j: Job) -> Option<Value> {
    let mut v = json!({"id":j.id,"did":j.did,"createdBy":j.actor_did,"createdAt":j.created_at,
      "updatedAt":j.updated_at,"status":if j.status=="running" {"pending"} else {&j.status},
      "action":{"$type":"tools.ozone.moderation.scheduleAction#takedown"},
      "eventData":serde_json::from_str::<Value>(&j.action_json).ok()?});
    if let Some(t) = j.execute_at {
        v["executeAt"] = json!(t);
    }
    if let Some(t) = j.execute_after {
        v["executeAfter"] = json!(t);
    }
    if let Some(t) = j.execute_until {
        v["executeUntil"] = json!(t);
        v["randomizeExecution"] = json!(true);
    }
    if let Some(id) = j.execution_event_id {
        v["executionEventId"] = json!(id);
    }
    if let Some(f) = j.failure {
        v["lastFailureReason"] = json!(f);
    }
    Some(v)
}

pub(super) async fn handle(mut request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(o, "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return reply(o, json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return reply(o, json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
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
    let (roles, permissions) = super::ozone_team::permissions(&db, &actor.account_id).await?;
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
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 32768 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if method == "listScheduledActions" {
        let statuses = super::ozone_events::strings(input.get("statuses"), 4);
        let subjects = super::ozone_events::strings(input.get("subjects"), 100);
        let Some(statuses) = statuses.filter(|a| {
            !a.is_empty()
                && a.iter()
                    .all(|s| matches!(s.as_str(), "pending" | "executed" | "cancelled" | "failed"))
        }) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let Some(subjects) = subjects else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let limit = input["limit"].as_i64().unwrap_or(50);
        let cursor = input["cursor"].as_str().unwrap_or("0").parse::<i32>().ok();
        let Some(cursor) = cursor.filter(|n| *n >= 0) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        if !(1..=100).contains(&limit) {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let rows=db.prepare(format!("{SELECT} WHERE (status IN (SELECT value FROM json_each(?1)) OR (status='running' AND 'pending' IN (SELECT value FROM json_each(?1)))) AND (json_array_length(?2)=0 OR did IN (SELECT value FROM json_each(?2))) AND (?3='' OR julianday(due_at)>julianday(?3)) AND (?4='' OR julianday(due_at)<julianday(?4)) ORDER BY created_at DESC,id DESC LIMIT ?5 OFFSET ?6"))
          .bind_refs([&D1Type::Text(&json!(statuses).to_string()),&D1Type::Text(&json!(subjects).to_string()),
            &D1Type::Text(input["startsAfter"].as_str().unwrap_or("")),&D1Type::Text(input["endsBefore"].as_str().unwrap_or("")),
            &D1Type::Integer(limit as i32+1),&D1Type::Integer(cursor)])?.all().await?.results::<Job>()?;
        let more = rows.len() > limit as usize;
        let mut result = json!({"actions":rows.into_iter().take(limit as usize).filter_map(view).collect::<Vec<_>>()});
        if more {
            result["cursor"] = json!((cursor + limit as i32).to_string());
        }
        return reply(o, result, 200);
    }
    let Some(subjects) =
        super::ozone_events::strings(input.get("subjects"), 100).filter(|a| !a.is_empty())
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if subjects
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len()
        != subjects.len()
    {
        return reply(o, json!({"error":"DuplicateSubjects"}), 400);
    }
    if method == "scheduleAction" && input["createdBy"].as_str() != Some(actor.atproto_did.as_str())
    {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let mut succeeded = Vec::new();
    let mut failed = Vec::new();
    if method == "cancelScheduledActions" {
        for did in subjects {
            db.prepare("UPDATE ozone_scheduled_moderation SET status='cancelled',updated_at=CURRENT_TIMESTAMP,failure=nullif(?2,'') WHERE did=?1 AND status='pending'")
              .bind_refs([&D1Type::Text(&did),&D1Type::Text(input["comment"].as_str().unwrap_or(""))])?.run().await?;
            succeeded.push(did);
        }
    } else {
        let action = &input["action"];
        let scheduling = &input["scheduling"];
        let at = scheduling["executeAt"].as_str().unwrap_or("");
        let after = scheduling["executeAfter"].as_str().unwrap_or("");
        let until = scheduling["executeUntil"].as_str().unwrap_or("");
        if action.get("emailContent").is_some() != action.get("emailSubject").is_some()
            || action.get("emailContent").is_some_and(|v| {
                v.as_str()
                    .is_none_or(|s| s.trim().is_empty() || s.len() > 20000)
            })
            || action.get("emailSubject").is_some_and(|v| {
                v.as_str()
                    .is_none_or(|s| s.is_empty() || s.len() > 256 || s.contains(['\r', '\n']))
            })
        {
            return reply(o, json!({"error":"InvalidConfiguration"}), 400);
        }
        if action["$type"].as_str() != Some("tools.ozone.moderation.scheduleAction#takedown")
            || (at.is_empty() && (after.is_empty() || until.is_empty()))
            || (!at.is_empty() && (!after.is_empty() || !until.is_empty()))
            || action["durationInHours"]
                .as_i64()
                .is_some_and(|n| !(1..=8760).contains(&n))
        {
            return reply(o, json!({"error":"InvalidConfiguration"}), 400);
        }
        let valid=db.prepare("SELECT 1 AS ok WHERE julianday(coalesce(nullif(?1,''),nullif(?2,'')))>julianday('now') AND (?1<>'' OR (julianday(?3)>=julianday(?2)))")
          .bind_refs([&D1Type::Text(at),&D1Type::Text(after),&D1Type::Text(until)])?.first::<Value>(None).await?.is_some();
        if !valid {
            return reply(o, json!({"error":"InvalidConfiguration"}), 400);
        }
        for did in subjects {
            let exists=db.prepare("SELECT 1 AS found FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
              .bind_refs([&D1Type::Text(&did)])?.first::<Value>(None).await?.is_some();
            if !exists {
                failed.push(
                    json!({"subject":did,"error":"Account not found","errorCode":"InvalidSubject"}),
                );
                continue;
            }
            let id = uuid::Uuid::new_v4().to_string();
            db.prepare("INSERT INTO ozone_scheduled_moderation(id,did,actor_id,actor_did,action_json,tool_json,execute_at,execute_after,execute_until,due_at)
              VALUES (?1,?2,?3,?4,?5,nullif(?6,''),nullif(?7,''),nullif(?8,''),nullif(?9,''),
                CASE WHEN ?7<>'' THEN datetime(?7) ELSE datetime(unixepoch(?8)+abs(random()%max(1,unixepoch(?9)-unixepoch(?8))),'unixepoch') END)")
              .bind_refs([&D1Type::Text(&id),&D1Type::Text(&did),&D1Type::Text(&actor.account_id),&D1Type::Text(&actor.atproto_did),
                &D1Type::Text(&action.to_string()),&D1Type::Text(&input.get("modTool").map(Value::to_string).unwrap_or_default()),
                &D1Type::Text(at),&D1Type::Text(after),&D1Type::Text(until)])?.run().await?;
            succeeded.push(did);
        }
    }
    reply(o, json!({"succeeded":succeeded,"failed":failed}), 200)
}

pub(super) async fn maintain(env: &Env) -> Result<()> {
    let db = env.d1("DB")?;
    let jobs=db.prepare(format!("{SELECT} WHERE (status='pending' AND due_at<=CURRENT_TIMESTAMP) OR (status='running' AND lease_until<=CURRENT_TIMESTAMP) ORDER BY due_at LIMIT 10"))
      .all().await?.results::<Job>()?;
    for j in jobs {
        let claim=db.prepare("UPDATE ozone_scheduled_moderation SET status='running',lease_until=datetime('now','+5 minutes'),updated_at=CURRENT_TIMESTAMP WHERE id=?1 AND (status='pending' OR (status='running' AND lease_until<=CURRENT_TIMESTAMP)) RETURNING id")
          .bind_refs([&D1Type::Text(&j.id)])?.first::<String>(Some("id")).await?;
        if claim.is_none() {
            continue;
        }
        let active=db.prepare("SELECT 1 AS found FROM forum_accounts WHERE id=?1 AND atproto_did=?2 AND status='active'")
          .bind_refs([&D1Type::Text(&j.actor_id),&D1Type::Text(&j.actor_did)])?.first::<Value>(None).await?.is_some();
        // A deleted account or a revoked last role must fail this job without
        // aborting the rest of the queue.
        let has_role = active && db.prepare("SELECT 1 AS found FROM site_account_roles WHERE account_id=?1 AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP) LIMIT 1")
            .bind_refs([&D1Type::Text(&j.actor_id)])?.first::<Value>(None).await?.is_some();
        let (roles, permissions) = if has_role {
            super::ozone_team::permissions(&db, &j.actor_id).await?
        } else {
            (Vec::new(), Default::default())
        };
        let principal = crate::authorization::SubjectAttributes {
            account_id: j.actor_id.clone(),
            active,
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
            db.prepare("UPDATE ozone_scheduled_moderation SET status='failed',failure='Forbidden',updated_at=CURRENT_TIMESTAMP WHERE id=?1")
              .bind_refs([&D1Type::Text(&j.id)])?.run().await?;
            continue;
        }
        let Ok(mut action) = serde_json::from_str::<Value>(&j.action_json) else {
            continue;
        };
        action["$type"] = json!("tools.ozone.moderation.defs#modEventTakedown");
        let mut input = json!({"createdBy":j.actor_did,"subject":{"$type":"com.atproto.admin.defs#repoRef","did":j.did},"event":action,"externalId":j.id});
        if let Some(tool) = j
            .tool_json
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        {
            input["modTool"] = tool;
        }
        let outcome =
            super::ozone_events::emit(&db, env, &input, &j.actor_id, &j.actor_did, &principal)
                .await?;
        let event_id=match outcome{
            Ok(v)=>v["id"].as_i64(),
            Err(("DuplicateExternalId",_))=>db.prepare("SELECT id FROM ozone_moderation_events WHERE subject_key=?1 AND external_id=?2 AND state='applied'")
              .bind_refs([&D1Type::Text(&j.did),&D1Type::Text(&j.id)])?.first::<i64>(Some("id")).await?,
            Err(_)=>None,
        };
        if event_id.is_none() {
            let pending=db.prepare("SELECT 1 AS found FROM ozone_moderation_events WHERE subject_key=?1 AND external_id=?2 AND state='pending'")
              .bind_refs([&D1Type::Text(&j.did),&D1Type::Text(&j.id)])?.first::<Value>(None).await?.is_some();
            if pending {
                continue;
            }
        }
        if let Some(event_id) = event_id {
            let data: Value = serde_json::from_str(&j.action_json).unwrap_or(Value::Null);
            if let (Some(subject), Some(content)) =
                (data["emailSubject"].as_str(), data["emailContent"].as_str())
            {
                let email = json!({"createdBy":j.actor_did,"subject":{"$type":"com.atproto.admin.defs#repoRef","did":j.did},
                  "event":{"$type":"tools.ozone.moderation.defs#modEventEmail","subjectLine":subject,"content":content},"externalId":j.id});
                let delivered = super::ozone_events::emit(
                    &db,
                    env,
                    &email,
                    &j.actor_id,
                    &j.actor_did,
                    &principal,
                )
                .await?;
                if delivered.is_err() && !matches!(delivered, Err(("DuplicateExternalId", _))) {
                    db.prepare("UPDATE ozone_scheduled_moderation SET status='failed',execution_event_id=?2,failure='EmailDeliveryFailed',updated_at=CURRENT_TIMESTAMP,lease_until=NULL WHERE id=?1")
                      .bind_refs([&D1Type::Text(&j.id),&D1Type::Integer(event_id as i32)])?.run().await?;
                    continue;
                }
            }
        }
        db.prepare("UPDATE ozone_scheduled_moderation SET status=CASE WHEN ?2>0 THEN 'executed' ELSE 'failed' END,execution_event_id=nullif(?2,0),failure=CASE WHEN ?2>0 THEN NULL ELSE 'ExecutionFailed' END,updated_at=CURRENT_TIMESTAMP,lease_until=NULL WHERE id=?1")
          .bind_refs([&D1Type::Text(&j.id),&D1Type::Integer(event_id.unwrap_or(0) as i32)])?.run().await?;
    }
    Ok(())
}

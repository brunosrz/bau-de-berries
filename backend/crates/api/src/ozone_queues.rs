//! Moderation queues and access assignments over the shared report store.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(o: Option<&str>, v: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}

#[derive(Deserialize)]
struct Queue {
    id: i64,
    name: String,
    config_json: String,
    created_by: String,
    created_at: String,
    updated_at: String,
    enabled: i32,
    strict_access: i32,
    deleted_at: Option<String>,
    pending_count: i64,
}
const SELECT: &str = "SELECT q.id,q.name,q.config_json,q.created_by,strftime('%Y-%m-%dT%H:%M:%fZ',q.created_at) AS created_at,strftime('%Y-%m-%dT%H:%M:%fZ',q.updated_at) AS updated_at,q.enabled,q.strict_access,strftime('%Y-%m-%dT%H:%M:%fZ',q.deleted_at) AS deleted_at,(SELECT count(*) FROM forum_reports r WHERE r.queue_id=q.id AND r.status IN ('open','reviewing')) AS pending_count FROM moderation_queues q";
fn view(q: Queue) -> Value {
    let mut v: Value = serde_json::from_str(&q.config_json).unwrap_or_else(|_| json!({}));
    v["id"] = json!(q.id);
    v["name"] = json!(q.name);
    v["createdBy"] = json!(q.created_by);
    v["createdAt"] = json!(q.created_at);
    v["updatedAt"] = json!(q.updated_at);
    v["enabled"] = json!(q.enabled != 0);
    v["strictAccess"] = json!(q.strict_access != 0);
    v["stats"] = json!({"pendingCount":q.pending_count});
    if let Some(d) = q.deleted_at {
        v["deletedAt"] = json!(d);
    }
    v
}

fn config(input: &Value, old: Option<Value>) -> Option<Value> {
    let mut c = old.unwrap_or_else(|| json!({}));
    for key in [
        "subjectTypes",
        "reportTypes",
        "reporterTags",
        "accountTags",
        "recommendedPolicies",
        "recommendedLabels",
    ] {
        if let Some(v) = input.get(key) {
            let a = v.as_array()?;
            if a.len() > 25
                || a.iter()
                    .any(|x| x.as_str().is_none_or(|s| s.is_empty() || s.len() > 256))
            {
                return None;
            }
            if key == "subjectTypes"
                && a.iter().any(|v| {
                    !matches!(
                        v.as_str(),
                        Some("account" | "record" | "message" | "conversation")
                    )
                })
            {
                return None;
            }
            c[key] = v.clone();
        }
    }
    for key in ["collection", "description"] {
        if let Some(v) = input.get(key) {
            if v.as_str().is_none_or(|s| s.len() > 2048) {
                return None;
            }
            c[key] = v.clone();
        }
    }
    Some(c)
}

pub(super) async fn handle(mut request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    let read = matches!(method, "listQueues" | "getAssignments");
    if request.method() == Method::Options {
        return super::api_preflight(o, "GET, POST, OPTIONS");
    }
    if request.method() != if read { Method::Get } else { Method::Post } {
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
        account_id: actor.account_id,
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    let admin = crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed;
    if !crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ManageReports,
        None,
        None,
    )
    .allowed
        || (!read && !admin)
    {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    if read {
        let p: Vec<_> = request.url()?.query_pairs().into_owned().collect();
        let one = |k: &str| p.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        if method == "getAssignments" {
            let Some(limit) = one("limit")
                .map_or(Some(50), |v| v.parse::<i32>().ok())
                .filter(|n| (1..=100).contains(n))
            else {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            };
            let Some(cursor) = one("cursor")
                .map_or(Some(0), |v| v.parse::<i32>().ok())
                .filter(|n| *n >= 0)
            else {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            };
            let active = match one("onlyActive") {
                None | Some("true") => 1,
                Some("false") => 0,
                _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
            };
            let ids = p
                .iter()
                .filter(|(k, _)| k == "queueIds")
                .map(|(_, v)| v.parse::<i64>())
                .collect::<std::result::Result<Vec<_>, _>>();
            let Ok(ids) = ids else {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            };
            let dids: Vec<_> = p
                .iter()
                .filter(|(k, _)| k == "dids")
                .map(|(_, v)| v)
                .collect();
            if ids.len() > 100
                || ids.iter().any(|id| *id <= 0)
                || dids.len() > 100
                || dids.iter().any(|d| !d.starts_with("did:"))
            {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            }
            let rows = db.prepare("SELECT a.id,a.queue_id,a.moderator_did,strftime('%Y-%m-%dT%H:%M:%fZ',a.start_at) start_at,strftime('%Y-%m-%dT%H:%M:%fZ',a.end_at) end_at
                FROM moderation_queue_assignments a JOIN moderation_queues q ON q.id=a.queue_id
                WHERE a.id>?1 AND (?2=0 OR a.end_at IS NULL)
                AND (json_array_length(?3)=0 OR a.queue_id IN (SELECT value FROM json_each(?3)))
                AND (json_array_length(?4)=0 OR a.moderator_did IN (SELECT value FROM json_each(?4)))
                AND (?5=1 OR q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments mine WHERE mine.queue_id=q.id AND mine.moderator_did=?6 AND mine.end_at IS NULL))
                ORDER BY a.id LIMIT ?7")
                .bind_refs([&D1Type::Integer(cursor), &D1Type::Integer(active), &D1Type::Text(&json!(ids).to_string()), &D1Type::Text(&json!(dids).to_string()), &D1Type::Integer(i32::from(admin)), &D1Type::Text(&actor.atproto_did), &D1Type::Integer(limit+1)])?
                .all().await?.results::<Value>()?;
            let more = rows.len() > limit as usize;
            let next = rows
                .get((limit - 1) as usize)
                .and_then(|r| r["id"].as_i64());
            let queue_ids: Vec<_> = rows.iter().filter_map(|r| r["queue_id"].as_i64()).collect();
            let queues = views(&db, &queue_ids).await?;
            let mut assignments = Vec::new();
            for row in rows.into_iter().take(limit as usize) {
                let Some(queue) = row["queue_id"].as_i64().and_then(|id| queues.get(&id)) else {
                    continue;
                };
                let mut item = json!({"id":row["id"],"did":row["moderator_did"],"queue":queue,"startAt":row["start_at"]});
                if !row["end_at"].is_null() {
                    item["endAt"] = row["end_at"].clone();
                }
                if let Some(did) = row["moderator_did"].as_str() {
                    if let Some(member) = super::ozone_team::member_by_did(&db, did).await? {
                        item["moderator"] = member;
                    }
                }
                assignments.push(item);
            }
            let mut out = json!({"assignments":assignments});
            if more {
                out["cursor"] = json!(next.map(|n| n.to_string()));
            }
            return reply(o, out, 200);
        }
        let Some(limit) = one("limit")
            .map_or(Some(50), |v| v.parse::<i32>().ok())
            .filter(|v| (1..=100).contains(v))
        else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let Some(cursor) = one("cursor")
            .map_or(Some(0), |v| v.parse::<i32>().ok())
            .filter(|v| *v >= 0)
        else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let enabled = match one("enabled") {
            None => -1,
            Some("true") => 1,
            Some("false") => 0,
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        };
        let types = json!(
            p.iter()
                .filter(|(k, _)| k == "reportTypes")
                .map(|(_, v)| v)
                .collect::<Vec<_>>()
        )
        .to_string();
        let rows=db.prepare(&format!("{SELECT} WHERE q.id>?1 AND q.deleted_at IS NULL AND (?2=-1 OR q.enabled=?2)
          AND (?3=1 OR q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments a WHERE a.queue_id=q.id AND a.moderator_did=?4 AND a.end_at IS NULL))
          AND (?5='' OR coalesce(json_array_length(q.config_json,'$.subjectTypes'),0)=0 OR ?5 IN (SELECT value FROM json_each(q.config_json,'$.subjectTypes')))
          AND (?6='' OR json_extract(q.config_json,'$.collection') IS NULL OR json_extract(q.config_json,'$.collection')=?6)
          AND (json_array_length(?7)=0 OR coalesce(json_array_length(q.config_json,'$.reportTypes'),0)=0 OR EXISTS(SELECT 1 FROM json_each(?7) t WHERE t.value IN (SELECT value FROM json_each(q.config_json,'$.reportTypes'))))
          ORDER BY q.id LIMIT ?8"))
          .bind_refs([&D1Type::Integer(cursor),&D1Type::Integer(enabled),&D1Type::Integer(i32::from(admin)),&D1Type::Text(&actor.atproto_did),&D1Type::Text(one("subjectType").unwrap_or("")),&D1Type::Text(one("collection").unwrap_or("")),&D1Type::Text(&types),&D1Type::Integer(limit+1)])?.all().await?.results::<Queue>()?;
        let more = rows.len() > limit as usize;
        let next = rows.get((limit - 1) as usize).map(|r| r.id.to_string());
        let mut out =
            json!({"queues":rows.into_iter().take(limit as usize).map(view).collect::<Vec<_>>()});
        if more {
            out["cursor"] = json!(next);
        }
        return reply(o, out, 200);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 16384 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if method == "routeReports" {
        let (Some(start), Some(end)) = (
            input["startReportId"].as_i64(),
            input["endReportId"].as_i64(),
        ) else {
            return reply(o, json!({"error":"OutOfRange"}), 400);
        };
        if start < 1 || end < start || end - start >= 5000 || end > i32::MAX as i64 {
            return reply(o, json!({"error":"OutOfRange"}), 400);
        }
        let results=db.batch(vec![
          db.prepare("UPDATE forum_reports SET queue_id=(SELECT queue_id FROM moderation_report_routes v WHERE v.report_number=forum_reports.report_number)
            WHERE report_number BETWEEN ?1 AND ?2 AND status='open' AND queue_id IS NULL
            AND EXISTS(SELECT 1 FROM moderation_report_routes v WHERE v.report_number=forum_reports.report_number AND v.queue_id IS NOT NULL)")
            .bind_refs([&D1Type::Integer(start as i32),&D1Type::Integer(end as i32)])?,
          db.prepare("SELECT count(*) n FROM forum_reports WHERE report_number BETWEEN ?1 AND ?2 AND status='open' AND queue_id IS NULL")
            .bind_refs([&D1Type::Integer(start as i32),&D1Type::Integer(end as i32)])?
        ]).await?;
        let assigned = results[0].meta()?.and_then(|m| m.changes).unwrap_or(0);
        let unmatched = results[1]
            .results::<Value>()?
            .first()
            .and_then(|v| v["n"].as_i64())
            .unwrap_or(0);
        return reply(o, json!({"assigned":assigned,"unmatched":unmatched}), 200);
    }
    if method == "createQueue" {
        let Some(name) = input["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 256)
        else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let Some(c) = config(&input, None) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let strict = input["strictAccess"].as_bool().unwrap_or(false);
        let row=db.prepare("INSERT INTO moderation_queues(name,config_json,created_by,strict_access) VALUES (?1,?2,?3,?4) ON CONFLICT(name) DO NOTHING RETURNING id")
          .bind_refs([&D1Type::Text(name),&D1Type::Text(&c.to_string()),&D1Type::Text(&actor.atproto_did),&D1Type::Integer(i32::from(strict))])?.first::<i32>(Some("id")).await?;
        let Some(id) = row else {
            return reply(o, json!({"error":"ConflictingQueue"}), 400);
        };
        return queue_response(&db, id, o).await;
    }
    let Some(id) = input["queueId"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .filter(|v| *v > 0)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let row = db
        .prepare(&format!("{SELECT} WHERE q.id=?1 AND q.deleted_at IS NULL"))
        .bind_refs([&D1Type::Integer(id)])?
        .first::<Queue>(None)
        .await?;
    let Some(q) = row else {
        return reply(o, json!({"error":"QueueNotFound"}), 400);
    };
    if method == "updateQueue" {
        let old = serde_json::from_str(&q.config_json).ok();
        let Some(c) = config(&input, old) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let name = input.get("name").and_then(Value::as_str).unwrap_or(&q.name);
        if name.trim().is_empty() || name.len() > 256 {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let enabled = input["enabled"].as_bool().map_or(q.enabled, i32::from);
        let strict = input["strictAccess"]
            .as_bool()
            .map_or(q.strict_access, i32::from);
        let exists = db
            .prepare("SELECT 1 AS found FROM moderation_queues WHERE name=?1 AND id<>?2")
            .bind_refs([&D1Type::Text(name), &D1Type::Integer(id)])?
            .first::<Value>(None)
            .await?
            .is_some();
        if exists {
            return reply(o, json!({"error":"ConflictingQueue"}), 400);
        }
        db.prepare("UPDATE moderation_queues SET name=?2,config_json=?3,enabled=?4,strict_access=?5,updated_at=CURRENT_TIMESTAMP WHERE id=?1")
          .bind_refs([&D1Type::Integer(id),&D1Type::Text(name),&D1Type::Text(&c.to_string()),&D1Type::Integer(enabled),&D1Type::Integer(strict)])?.run().await?;
        return queue_response(&db, id, o).await;
    }
    if method == "deleteQueue" {
        let target = input
            .get("migrateToQueueId")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        if target == i64::from(id) || target < -1 || target == 0 || target > i64::from(i32::MAX) {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        if target>0 && db.prepare("SELECT 1 AS found FROM moderation_queues WHERE id=?1 AND enabled=1 AND deleted_at IS NULL").bind_refs([&D1Type::Integer(target as i32)])?.first::<Value>(None).await?.is_none() { return reply(o,json!({"error":"QueueNotFound"}),400); }
        #[derive(Deserialize)]
        struct Count {
            n: i32,
        }
        let count = db
            .prepare("SELECT count(*) AS n FROM forum_reports WHERE queue_id=?1")
            .bind_refs([&D1Type::Integer(id)])?
            .first::<Count>(None)
            .await?
            .map_or(0, |r| r.n);
        db.batch(vec![
          db.prepare("UPDATE forum_reports SET queue_id=nullif(?2,-1) WHERE queue_id=?1").bind_refs([&D1Type::Integer(id),&D1Type::Integer(target as i32)])?,
          db.prepare("UPDATE moderation_queue_assignments SET end_at=CURRENT_TIMESTAMP WHERE queue_id=?1 AND end_at IS NULL").bind_refs([&D1Type::Integer(id)])?,
          db.prepare("UPDATE moderation_queues SET enabled=0,deleted_at=CURRENT_TIMESTAMP,updated_at=CURRENT_TIMESTAMP WHERE id=?1").bind_refs([&D1Type::Integer(id)])?,
        ]).await?;
        return reply(o, json!({"deleted":true,"reportsMigrated":count}), 200);
    }
    let Some(did) = input["did"]
        .as_str()
        .filter(|s| s.starts_with("did:") && s.len() <= 2048)
    else {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    };
    if q.enabled == 0 {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    }
    let target = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(did)])?
        .first::<String>(Some("id"))
        .await?;
    let Some(target) = target else {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    };
    let (roles, permissions) = super::ozone_team::permissions(&db, &target).await?;
    let subject = crate::authorization::SubjectAttributes {
        account_id: target,
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &subject,
        crate::authorization::Action::ManageReports,
        None,
        None,
    )
    .allowed
    {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    }
    let assignment = if method == "assignModerator" {
        db.prepare("INSERT INTO moderation_queue_assignments(queue_id,moderator_did) VALUES (?1,?2) ON CONFLICT DO NOTHING").bind_refs([&D1Type::Integer(id),&D1Type::Text(did)])?.run().await?;
        db.prepare("SELECT id,strftime('%Y-%m-%dT%H:%M:%fZ',start_at) AS start_at FROM moderation_queue_assignments WHERE queue_id=?1 AND moderator_did=?2 AND end_at IS NULL").bind_refs([&D1Type::Integer(id),&D1Type::Text(did)])?.first::<Value>(None).await?
    } else {
        db.prepare("UPDATE moderation_queue_assignments SET end_at=CURRENT_TIMESTAMP WHERE queue_id=?1 AND moderator_did=?2 AND end_at IS NULL RETURNING id,strftime('%Y-%m-%dT%H:%M:%fZ',start_at) AS start_at,strftime('%Y-%m-%dT%H:%M:%fZ',end_at) AS end_at").bind_refs([&D1Type::Integer(id),&D1Type::Text(did)])?.first::<Value>(None).await?
    };
    let Some(mut a) = assignment else {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    };
    a["did"] = json!(did);
    a["queue"] = view(q);
    if let Some(v) = a.get("start_at").cloned() {
        a["startAt"] = v;
        a.as_object_mut().unwrap().remove("start_at");
    }
    if let Some(v) = a.get("end_at").cloned() {
        a["endAt"] = v;
        a.as_object_mut().unwrap().remove("end_at");
    }
    reply(o, a, 200)
}

async fn queue_response(db: &worker::D1Database, id: i32, o: Option<&str>) -> Result<Response> {
    let q = db
        .prepare(&format!("{SELECT} WHERE q.id=?1"))
        .bind_refs([&D1Type::Integer(id)])?
        .first::<Queue>(None)
        .await?;
    match q {
        Some(q) => reply(o, json!({"queue":view(q)}), 200),
        None => reply(o, json!({"error":"QueueNotFound"}), 400),
    }
}

pub(super) async fn views(
    db: &worker::D1Database,
    ids: &[i64],
) -> Result<std::collections::BTreeMap<i64, Value>> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let rows = db
        .prepare(&format!(
            "{SELECT} WHERE q.id IN (SELECT value FROM json_each(?1))"
        ))
        .bind_refs([&D1Type::Text(&json!(ids).to_string())])?
        .all()
        .await?
        .results::<Queue>()?;
    Ok(rows.into_iter().map(|q| (q.id, view(q))).collect())
}

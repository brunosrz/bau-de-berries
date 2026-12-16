//! Ozone report views over the shared moderation queue.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(origin: Option<&str>, body: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&body)?.with_status(status), origin)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}

#[derive(Deserialize)]
struct Report {
    report_number: i64,
    queue_id: Option<i64>,
    is_muted: i32,
    is_escalated: i32,
    assigned_did: Option<String>,
    assigned_at: Option<String>,
    event_id: i64,
    subject_json: Option<String>,
    reason_type: String,
    reason: Option<String>,
    status: String,
    reporter_did: String,
    created_at: String,
    updated_at: String,
}

const REPORT_SELECT: &str = "SELECT r.report_number,r.queue_id,r.is_muted,r.is_escalated,
      (SELECT moderator_did FROM moderation_report_assignments a WHERE a.report_number=r.report_number AND a.end_at IS NULL) AS assigned_did,
      (SELECT strftime('%Y-%m-%dT%H:%M:%fZ',start_at) FROM moderation_report_assignments a WHERE a.report_number=r.report_number AND a.end_at IS NULL) AS assigned_at,
      e.id AS event_id,r.subject_json,r.reason_type,r.reason,r.status,e.actor_did AS reporter_did,strftime('%Y-%m-%dT%H:%M:%fZ',r.created_at) AS created_at,strftime('%Y-%m-%dT%H:%M:%fZ',coalesce(r.reviewed_at,r.created_at)) AS updated_at FROM forum_reports r JOIN moderation_report_events e ON e.report_number=r.report_number AND e.kind='created' WHERE e.actor_did IS NOT NULL AND r.subject_json IS NOT NULL";

fn subject_view(subject: Value) -> Option<Value> {
    if let Some(uri) = subject["uri"].as_str() {
        return Some(json!({"type":"record","subject":uri}));
    }
    if let Some(did) = subject["did"].as_str() {
        return Some(json!({"type":"account","subject":did}));
    }
    None
}

fn view(r: Report) -> Option<Value> {
    let subject = subject_view(serde_json::from_str(r.subject_json.as_deref()?).ok()?)?;
    let status = match r.status.as_str() {
        "open" if r.is_escalated != 0 => "escalated",
        "open" if r.queue_id.is_some() => "queued",
        "open" => "open",
        "reviewing" => "assigned",
        "resolved" | "dismissed" => "closed",
        _ => return None,
    };
    let mut v = json!({"id":r.report_number,"eventId":r.event_id,"status":status,"subject":subject,
      "reportType":r.reason_type,"reportedBy":r.reporter_did,"reporter":{"type":"account","subject":r.reporter_did},
      "createdAt":r.created_at,"updatedAt":r.updated_at});
    if let (Some(did), Some(at)) = (r.assigned_did, r.assigned_at) {
        v["assigned"] = json!({"did":did,"assignedAt":at});
    }
    if r.is_muted != 0 {
        v["isMuted"] = json!(true);
    }
    if let Some(reason) = r.reason {
        v["comment"] = json!(reason);
    }
    Some(v)
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    let write = matches!(
        method,
        "assignModerator"
            | "unassignModerator"
            | "closeReports"
            | "reassignQueue"
            | "refreshStats"
            | "createActivity"
    );
    if request.method() == Method::Options {
        return super::api_preflight(o, "GET, POST, OPTIONS");
    }
    if request.method() != if write { Method::Post } else { Method::Get } {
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
        crate::authorization::Action::ManageReports,
        None,
        None,
    )
    .allowed
    {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    if method == "refreshStats" {
        return super::ozone_report_stats::refresh(request, &db, o).await;
    }
    if matches!(
        method,
        "getLiveStats" | "getHistoricalStats" | "getStatGroupDetails"
    ) {
        let admin = crate::authorization::authorize(
            &principal,
            crate::authorization::Action::ManageAccountCredentials,
            None,
            None,
        )
        .allowed;
        if method == "getStatGroupDetails" {
            return super::ozone_report_stats::details(request, &db, admin, &actor.atproto_did, o)
                .await;
        }
        if method == "getHistoricalStats" {
            return super::ozone_report_stats::historical(
                request,
                &db,
                admin,
                &actor.atproto_did,
                o,
            )
            .await;
        }
        return super::ozone_report_stats::live(request, &db, admin, &actor.atproto_did, o).await;
    }
    if method == "queryModeratorActivity" {
        return super::ozone_moderator_activity::handle(request, &db, o).await;
    }
    if matches!(
        method,
        "createActivity" | "listActivities" | "queryActivities"
    ) {
        return super::ozone_report_activity::handle(
            request,
            &db,
            method,
            &actor.atproto_did,
            &principal.account_id,
            o,
        )
        .await;
    }
    if method == "reassignQueue" {
        return reassign_queue(request, &db, &principal, &actor.atproto_did, o).await;
    }
    if method == "closeReports" {
        return close_reports(request, &db, &principal.account_id, o).await;
    }
    if write {
        return assignments_write(request, &db, &principal, &actor.atproto_did, method, o).await;
    }
    if method == "getAssignments" {
        return assignments_read(request, &db, o).await;
    }
    let p: std::collections::BTreeMap<_, _> = request.url()?.query_pairs().into_owned().collect();

    if method == "getReport" || method == "getLatestReport" {
        let id = if method == "getLatestReport" {
            None
        } else {
            let Some(id) = p
                .get("id")
                .and_then(|v| v.parse::<i32>().ok())
                .filter(|v| *v > 0)
            else {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            };
            Some(id)
        };
        let row = if let Some(id) = id {
            db.prepare(&format!("{REPORT_SELECT} AND r.report_number=?1"))
                .bind_refs([&D1Type::Integer(id)])?
                .first::<Report>(None)
                .await?
        } else {
            db.prepare(&format!(
                "{REPORT_SELECT} ORDER BY r.report_number DESC LIMIT 1"
            ))
            .first::<Report>(None)
            .await?
        };
        let Some(row) = row else {
            return reply(o, json!({"error":"NotFound"}), 400);
        };
        let queues =
            super::ozone_queues::views(&db, &row.queue_id.into_iter().collect::<Vec<_>>()).await?;
        let id = row.queue_id;
        return match view(row) {
            Some(mut v) => {
                if let Some(q) = id.and_then(|id| queues.get(&id)) {
                    v["queue"] = q.clone();
                }
                if method == "getLatestReport" {
                    reply(o, json!({"report":v}), 200)
                } else {
                    reply(o, v, 200)
                }
            }
            None => reply(o, json!({"error":"NotFound"}), 400),
        };
    }
    let Some(status) = p
        .get("status")
        .map(String::as_str)
        .filter(|s| matches!(*s, "open" | "closed" | "assigned" | "escalated" | "queued"))
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(limit) = p
        .get("limit")
        .map_or(Some(50), |v| v.parse::<i32>().ok())
        .filter(|v| (1..=100).contains(v))
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(cursor) = p
        .get("cursor")
        .map_or(Some(0), |v| v.parse::<i32>().ok())
        .filter(|v| *v >= 0)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let direction = p.get("sortDirection").map_or("desc", String::as_str);
    if !matches!(direction, "asc" | "desc")
        || p.get("sortField")
            .is_some_and(|v| !matches!(v.as_str(), "createdAt" | "updatedAt"))
    {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let subject = p.get("subject").map_or("", String::as_str);
    let did = p.get("did").map_or("", String::as_str);
    let subject_type = p.get("subjectType").map_or("", String::as_str);
    let types = json!(
        request
            .url()?
            .query_pairs()
            .filter(|(k, _)| k == "reportTypes")
            .map(|(_, v)| v.into_owned())
            .collect::<Vec<_>>()
    )
    .to_string();
    let collections = json!(
        request
            .url()?
            .query_pairs()
            .filter(|(k, _)| k == "collections")
            .map(|(_, v)| v.into_owned())
            .collect::<Vec<_>>()
    )
    .to_string();
    let after = p.get("reportedAfter").map_or("", String::as_str);
    let before = p.get("reportedBefore").map_or("", String::as_str);
    let assigned = p.get("assignedTo").map_or("", String::as_str);
    let queue_filter = match p.get("queueId") {
        None => 0,
        Some(v) => match v.parse::<i32>() {
            Ok(n) if n == -1 || n > 0 => n,
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        },
    };
    let muted = match p.get("isMuted").map(String::as_str) {
        None | Some("false") => 0,
        Some("true") => 1,
        _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
    };
    let admin = crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed;
    let state = match status {
        "open" => "r.status='open' AND r.queue_id IS NULL AND r.is_escalated=0",
        "queued" => "r.status='open' AND r.queue_id IS NOT NULL AND r.is_escalated=0",
        "assigned" => "r.status='reviewing'",
        "closed" => "r.status IN ('resolved','dismissed')",
        "escalated" => "r.status='open' AND r.is_escalated=1",
        _ => "0",
    };
    // Sort by the immutable report ID for stable pagination. Updated ordering uses an offset cursor.
    let order = if p.get("sortField").is_some_and(|s| s == "updatedAt") {
        "coalesce(r.reviewed_at,r.created_at)"
    } else {
        "r.created_at"
    };
    let sql=format!("{REPORT_SELECT} AND {state}
      AND (?1='' OR json_extract(r.subject_json,'$.uri')=?1 OR json_extract(r.subject_json,'$.did')=?1)
      AND (?2='' OR json_extract(r.subject_json,'$.did')=?2 OR substr(json_extract(r.subject_json,'$.uri'),1,length(?2)+5)='at://' || ?2 || '/')
      AND (?3='' OR (?3='account' AND json_extract(r.subject_json,'$.did') IS NOT NULL) OR (?3='record' AND json_extract(r.subject_json,'$.uri') IS NOT NULL))
      AND (json_array_length(?4)=0 OR r.reason_type IN (SELECT value FROM json_each(?4)))
      AND (json_array_length(?5)=0 OR json_extract(r.subject_json,'$.uri') IS NULL OR EXISTS(SELECT 1 FROM json_each(?5) c WHERE instr(json_extract(r.subject_json,'$.uri'),'/' || c.value || '/')>0))
      AND (?11=1 OR r.queue_id IS NULL OR NOT EXISTS(SELECT 1 FROM moderation_queues q WHERE q.id=r.queue_id AND q.strict_access=1)
        OR EXISTS(SELECT 1 FROM moderation_queue_assignments qa WHERE qa.queue_id=r.queue_id AND qa.moderator_did=?12 AND qa.end_at IS NULL))
      AND (?13=0 OR (?13=-1 AND r.queue_id IS NULL) OR r.queue_id=?13)
      AND r.is_muted=?14
      AND (?10='' OR EXISTS(SELECT 1 FROM moderation_report_assignments m WHERE m.report_number=r.report_number AND m.moderator_did=?10 AND m.end_at IS NULL))
      AND (?6='' OR julianday(r.created_at)>julianday(?6)) AND (?7='' OR julianday(r.created_at)<julianday(?7))
      ORDER BY {order} {direction},r.report_number {direction} LIMIT ?8 OFFSET ?9");
    let rows = db
        .prepare(&sql)
        .bind_refs([
            &D1Type::Text(subject),
            &D1Type::Text(did),
            &D1Type::Text(subject_type),
            &D1Type::Text(&types),
            &D1Type::Text(&collections),
            &D1Type::Text(after),
            &D1Type::Text(before),
            &D1Type::Integer(limit + 1),
            &D1Type::Integer(cursor),
            &D1Type::Text(assigned),
            &D1Type::Integer(i32::from(admin)),
            &D1Type::Text(&actor.atproto_did),
            &D1Type::Integer(queue_filter),
            &D1Type::Integer(muted),
        ])?
        .all()
        .await?
        .results::<Report>()?;
    let more = rows.len() > limit as usize;
    let queue_ids: Vec<_> = rows
        .iter()
        .take(limit as usize)
        .filter_map(|r| r.queue_id)
        .collect();
    let queues = super::ozone_queues::views(&db, &queue_ids).await?;
    let reports: Vec<_> = rows
        .into_iter()
        .take(limit as usize)
        .filter_map(|r| {
            let id = r.queue_id;
            let mut v = view(r)?;
            if let Some(q) = id.and_then(|id| queues.get(&id)) {
                v["queue"] = q.clone();
            }
            Some(v)
        })
        .collect();
    let mut out = json!({"reports":reports});
    if more {
        out["cursor"] = json!((cursor + limit).to_string());
    }
    reply(o, out, 200)
}

#[derive(Deserialize)]
struct Assignment {
    id: i64,
    report_number: i64,
    moderator_did: String,
    start_at: String,
    end_at: Option<String>,
}
const ASSIGN_SELECT: &str = "SELECT id,report_number,moderator_did,strftime('%Y-%m-%dT%H:%M:%fZ',start_at) AS start_at,strftime('%Y-%m-%dT%H:%M:%fZ',end_at) AS end_at FROM moderation_report_assignments";
fn assignment(a: Assignment) -> Value {
    let mut v =
        json!({"id":a.id,"reportId":a.report_number,"did":a.moderator_did,"startAt":a.start_at});
    if let Some(end) = a.end_at {
        v["endAt"] = json!(end);
    }
    v
}

async fn assignments_write(
    mut request: Request,
    db: &worker::D1Database,
    principal: &crate::authorization::SubjectAttributes,
    actor_did: &str,
    method: &str,
    o: Option<&str>,
) -> Result<Response> {
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(id) = input["reportId"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n > 0)
    else {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    };
    let exists = db
        .prepare("SELECT status FROM forum_reports WHERE report_number=?1")
        .bind_refs([&D1Type::Integer(id)])?
        .first::<String>(Some("status"))
        .await?;
    if exists.is_none()
        || exists
            .as_deref()
            .is_some_and(|s| matches!(s, "resolved" | "dismissed"))
    {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    }
    let current = db
        .prepare(&format!(
            "{ASSIGN_SELECT} WHERE report_number=?1 AND end_at IS NULL"
        ))
        .bind_refs([&D1Type::Integer(id)])?
        .first::<Assignment>(None)
        .await?;
    if method == "unassignModerator" {
        let Some(current) = current else {
            return reply(o, json!({"error":"InvalidAssignment"}), 400);
        };
        if current.moderator_did != actor_did
            && !crate::authorization::authorize(
                principal,
                crate::authorization::Action::ManageAccountCredentials,
                None,
                None,
            )
            .allowed
        {
            return reply(o, json!({"error":"Forbidden"}), 403);
        }
        db.batch(vec![
          db.prepare("UPDATE moderation_report_assignments SET end_at=CURRENT_TIMESTAMP WHERE id=?1 AND end_at IS NULL").bind_refs([&D1Type::Integer(current.id as i32)])?,
          db.prepare("UPDATE forum_reports SET status='open',reviewed_by=?2,reviewed_at=CURRENT_TIMESTAMP WHERE report_number=?1 AND status='reviewing'")
            .bind_refs([&D1Type::Integer(id),&D1Type::Text(&principal.account_id)])?,
        ]).await?;
        let row = db
            .prepare(&format!("{ASSIGN_SELECT} WHERE id=?1"))
            .bind_refs([&D1Type::Integer(current.id as i32)])?
            .first::<Assignment>(None)
            .await?;
        return match row {
            Some(r) => reply(o, assignment(r), 200),
            None => reply(o, json!({"error":"InvalidAssignment"}), 400),
        };
    }
    let queue = match input.get("queueId") {
        None => 0,
        Some(v) => match v.as_i64().and_then(|n| i32::try_from(n).ok()) {
            Some(n) if n == -1 || n > 0 => n,
            _ => return reply(o, json!({"error":"InvalidAssignment"}), 400),
        },
    };
    if queue > 0 && !queue_allowed(db, queue, principal, actor_did).await? {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    }
    let did = input
        .get("did")
        .and_then(Value::as_str)
        .unwrap_or(actor_did);
    if did != actor_did
        && !crate::authorization::authorize(
            principal,
            crate::authorization::Action::ManageAccountCredentials,
            None,
            None,
        )
        .allowed
    {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let target = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(did)])?
        .first::<String>(Some("id"))
        .await?;
    let Some(target) = target else {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    };
    let (roles, permissions) = super::ozone_team::permissions(db, &target).await?;
    let target_subject = crate::authorization::SubjectAttributes {
        account_id: target.clone(),
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &target_subject,
        crate::authorization::Action::ManageReports,
        None,
        None,
    )
    .allowed
    {
        return reply(o, json!({"error":"InvalidAssignment"}), 400);
    }
    if let Some(ref current) = current {
        if current.moderator_did != did {
            return reply(o, json!({"error":"AlreadyAssigned"}), 400);
        }
        return reply(
            o,
            assignment(Assignment {
                id: current.id,
                report_number: current.report_number,
                moderator_did: current.moderator_did.clone(),
                start_at: current.start_at.clone(),
                end_at: None,
            }),
            200,
        );
    }
    let permanent = if input["isPermanent"].as_bool() == Some(true) {
        1
    } else {
        0
    };
    let result=db.batch(vec![
      db.prepare("INSERT INTO moderation_report_assignments(report_number,moderator_did,permanent) SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM forum_reports WHERE report_number=?1 AND status IN ('open','reviewing')) AND NOT EXISTS(SELECT 1 FROM moderation_report_assignments WHERE report_number=?1 AND end_at IS NULL)")
        .bind_refs([&D1Type::Integer(id),&D1Type::Text(did),&D1Type::Integer(permanent)])?,
      db.prepare("UPDATE forum_reports SET queue_id=nullif(?2,-1) WHERE report_number=?1 AND ?2<>0 AND EXISTS(SELECT 1 FROM moderation_report_assignments WHERE report_number=?1 AND moderator_did=?3 AND end_at IS NULL)")
        .bind_refs([&D1Type::Integer(id),&D1Type::Integer(queue),&D1Type::Text(did)])?,
      db.prepare("UPDATE forum_reports SET status='reviewing',reviewed_by=?2,reviewed_at=CURRENT_TIMESTAMP WHERE report_number=?1 AND status='open' AND EXISTS(SELECT 1 FROM moderation_report_assignments WHERE report_number=?1 AND moderator_did=?3 AND end_at IS NULL)")
        .bind_refs([&D1Type::Integer(id),&D1Type::Text(&principal.account_id),&D1Type::Text(did)])?,
    ]).await?;
    if result
        .first()
        .and_then(|r| r.meta().ok().flatten())
        .and_then(|m| m.changes)
        .unwrap_or(0)
        == 0
    {
        return reply(o, json!({"error":"AlreadyAssigned"}), 400);
    }
    let row = db
        .prepare(&format!(
            "{ASSIGN_SELECT} WHERE report_number=?1 AND end_at IS NULL"
        ))
        .bind_refs([&D1Type::Integer(id)])?
        .first::<Assignment>(None)
        .await?;
    match row {
        Some(r) => reply(o, assignment(r), 200),
        None => reply(o, json!({"error":"InvalidAssignment"}), 400),
    }
}

async fn assignments_read(
    request: Request,
    db: &worker::D1Database,
    o: Option<&str>,
) -> Result<Response> {
    let url = request.url()?;
    let pairs: Vec<_> = url.query_pairs().into_owned().collect();
    let one = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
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
    let active = match one("onlyActive") {
        None | Some("true") => 1,
        Some("false") => 0,
        _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
    };
    let ids: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "reportIds")
        .filter_map(|(_, v)| v.parse::<i64>().ok())
        .collect();
    let dids: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "dids")
        .map(|(_, v)| v)
        .collect();
    if ids.len() > 50 || dids.len() > 50 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let rows=db.prepare(&format!("{ASSIGN_SELECT} WHERE id>?1 AND (?2=0 OR end_at IS NULL) AND (json_array_length(?3)=0 OR report_number IN (SELECT value FROM json_each(?3))) AND (json_array_length(?4)=0 OR moderator_did IN (SELECT value FROM json_each(?4))) ORDER BY id LIMIT ?5"))
      .bind_refs([&D1Type::Integer(cursor),&D1Type::Integer(active),&D1Type::Text(&json!(ids).to_string()),&D1Type::Text(&json!(dids).to_string()),&D1Type::Integer(limit+1)])?.all().await?.results::<Assignment>()?;
    let more = rows.len() > limit as usize;
    let next = rows.get((limit - 1) as usize).map(|r| r.id);
    let mut out = json!({"assignments":rows.into_iter().take(limit as usize).map(assignment).collect::<Vec<_>>()});
    if more {
        out["cursor"] = json!(next.map(|n| n.to_string()));
    }
    reply(o, out, 200)
}

async fn close_reports(
    mut request: Request,
    db: &worker::D1Database,
    actor: &str,
    o: Option<&str>,
) -> Result<Response> {
    let bytes = request.bytes().await?;
    if bytes.len() > 16384 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(subject) = input["subject"].as_str().filter(|s| {
        s.len() <= 2048 && (s.starts_with("did:") || crate::atproto_data::parse_at_uri(s).is_ok())
    }) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let all = input["includeAllOwned"].as_bool().unwrap_or(false);
    if all && !subject.starts_with("did:") {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let id = match input.get("reportId") {
        None => 0,
        Some(v) => match v
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0)
        {
            Some(n) => n,
            None => return reply(o, json!({"error":"InvalidRequest"}), 400),
        },
    };
    let action_id = match input.get("actionEventId") {
        None => 0,
        Some(v) => match v
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n > 0)
        {
            Some(n) => n,
            None => return reply(o, json!({"error":"InvalidActionEvent"}), 400),
        },
    };
    if action_id > 0 {
        let valid=db.prepare("SELECT 1 AS found FROM ozone_moderation_events WHERE id=?1 AND state='applied'
          AND event_type IN ('modEventTakedown','modEventAcknowledge','modEventResolveAppeal')
          AND (subject_key=?2 OR (?3=0 AND json_extract(subject_json,'$.did') IS NOT NULL AND substr(?2,1,length(subject_key)+6)='at://' || subject_key || '/'))")
          .bind_refs([&D1Type::Integer(action_id),&D1Type::Text(subject),&D1Type::Integer(i32::from(all))])?.first::<Value>(None).await?.is_some();
        if !valid {
            return reply(o, json!({"error":"InvalidActionEvent"}), 400);
        }
    }
    let array = |key: &str| -> Option<String> {
        match input.get(key) {
            None => Some("[]".into()),
            Some(v) => {
                let a = v.as_array()?;
                if a.len() > 100 || a.iter().any(|v| v.as_str().is_none_or(|s| s.len() > 256)) {
                    None
                } else {
                    Some(v.to_string())
                }
            }
        }
    };
    let (Some(types), Some(excluded)) = (array("reportTypes"), array("excludedReportTypes")) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let note = match input.get("internalNote") {
        None => "",
        Some(v) => match v.as_str().filter(|s| s.len() <= 4096) {
            Some(s) => s,
            None => return reply(o, json!({"error":"InvalidRequest"}), 400),
        },
    };
    let automated = match input.get("isAutomated") {
        None => 0,
        Some(v) => match v.as_bool() {
            Some(b) => i32::from(b),
            None => return reply(o, json!({"error":"InvalidRequest"}), 400),
        },
    };
    let op = uuid::Uuid::new_v4().to_string();
    // Snapshot eligible reports and close exactly that set in one D1 transaction.
    let select="INSERT INTO moderation_report_closures(operation_id,report_number,actor_account_id,internal_note,automated)
      SELECT ?1,r.report_number,?2,nullif(?3,''),?4 FROM forum_reports r
      WHERE r.status IN ('open','reviewing')
      AND (json_extract(r.subject_json,'$.did')=?5 OR json_extract(r.subject_json,'$.uri')=?5 OR (?6=1 AND substr(json_extract(r.subject_json,'$.uri'),1,length(?5)+5)='at://' || ?5 || '/'))
      AND (json_array_length(?8)=0 OR r.reason_type NOT IN (SELECT value FROM json_each(?8)))
      AND ((?7>0 AND r.report_number=?7) OR
        (r.status='open' AND r.is_escalated=0 AND r.is_muted=0 AND NOT EXISTS(SELECT 1 FROM moderation_report_assignments a WHERE a.report_number=r.report_number AND a.end_at IS NULL)
          AND (json_array_length(?9)=0 OR r.reason_type IN (SELECT value FROM json_each(?9)))))";
    db.batch(vec![
      db.prepare(select).bind_refs([&D1Type::Text(&op),&D1Type::Text(actor),&D1Type::Text(note),&D1Type::Integer(automated),&D1Type::Text(subject),&D1Type::Integer(i32::from(all)),&D1Type::Integer(id),&D1Type::Text(&excluded),&D1Type::Text(&types)])?,
      db.prepare("INSERT OR IGNORE INTO ozone_event_reports(event_id,report_number) SELECT ?2,report_number FROM moderation_report_closures WHERE operation_id=?1 AND ?2>0")
        .bind_refs([&D1Type::Text(&op),&D1Type::Integer(action_id)])?,
      db.prepare("UPDATE forum_reports SET status='resolved',reviewed_by=?2,reviewed_at=CURRENT_TIMESTAMP WHERE report_number IN (SELECT report_number FROM moderation_report_closures WHERE operation_id=?1)")
        .bind_refs([&D1Type::Text(&op),&D1Type::Text(actor)])?,
    ]).await?;
    #[derive(Deserialize)]
    struct Id {
        report_number: i64,
    }
    let rows=db.prepare("SELECT report_number FROM moderation_report_closures WHERE operation_id=?1 ORDER BY report_number")
      .bind_refs([&D1Type::Text(&op)])?.all().await?.results::<Id>()?;
    let ids: Vec<_> = rows.into_iter().map(|r| r.report_number).collect();
    reply(o, json!({"closedCount":ids.len(),"reportIds":ids}), 200)
}

async fn queue_allowed(
    db: &worker::D1Database,
    id: i32,
    principal: &crate::authorization::SubjectAttributes,
    did: &str,
) -> Result<bool> {
    let admin = crate::authorization::authorize(
        principal,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed;
    let found=db.prepare("SELECT 1 AS found FROM moderation_queues q WHERE q.id=?1 AND q.enabled=1 AND q.deleted_at IS NULL AND (?2=1 OR q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments a WHERE a.queue_id=q.id AND a.moderator_did=?3 AND a.end_at IS NULL))")
      .bind_refs([&D1Type::Integer(id),&D1Type::Integer(i32::from(admin)),&D1Type::Text(did)])?.first::<Value>(None).await?;
    Ok(found.is_some())
}

async fn reassign_queue(
    mut request: Request,
    db: &worker::D1Database,
    principal: &crate::authorization::SubjectAttributes,
    did: &str,
    o: Option<&str>,
) -> Result<Response> {
    let bytes = request.bytes().await?;
    if bytes.len() > 8192 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(id) = input["reportId"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n > 0)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    let Some(queue) = input["queueId"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n == -1 || *n > 0)
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if queue > 0 && !queue_allowed(db, queue, principal, did).await? {
        return reply(o, json!({"error":"QueueNotFound"}), 400);
    }
    #[derive(Deserialize)]
    struct State {
        status: String,
        queue_id: Option<i64>,
    }
    let row = db
        .prepare("SELECT status,queue_id FROM forum_reports WHERE report_number=?1")
        .bind_refs([&D1Type::Integer(id)])?
        .first::<State>(None)
        .await?;
    let Some(row) = row else {
        return reply(o, json!({"error":"ReportNotFound"}), 400);
    };
    if matches!(row.status.as_str(), "resolved" | "dismissed") {
        return reply(o, json!({"error":"ReportClosed"}), 400);
    }
    if row.queue_id.unwrap_or(-1) == i64::from(queue) {
        return reply(o, json!({"error":"AlreadyInTargetQueue"}), 400);
    }
    let note = match input.get("comment") {
        None => "",
        Some(v) => match v.as_str().filter(|s| s.len() <= 4096) {
            Some(s) => s,
            None => return reply(o, json!({"error":"InvalidRequest"}), 400),
        },
    };
    db.batch(vec![
      db.prepare("UPDATE forum_reports SET queue_id=nullif(?2,-1),reviewed_at=CURRENT_TIMESTAMP,reviewed_by=?3 WHERE report_number=?1 AND status IN ('open','reviewing') AND queue_id IS ?4")
        .bind_refs([&D1Type::Integer(id),&D1Type::Integer(queue),&D1Type::Text(&principal.account_id),&row.queue_id.map_or(D1Type::Null,|v|D1Type::Integer(v as i32))])?,
      db.prepare("INSERT INTO moderation_queue_activity(report_number,queue_id,actor_did,note) SELECT ?1,nullif(?2,-1),?3,nullif(?4,'') WHERE EXISTS(SELECT 1 FROM forum_reports WHERE report_number=?1 AND queue_id IS nullif(?2,-1))")
        .bind_refs([&D1Type::Integer(id),&D1Type::Integer(queue),&D1Type::Text(did),&D1Type::Text(note)])?,
    ]).await?;
    let r = db
        .prepare(&format!("{REPORT_SELECT} AND r.report_number=?1"))
        .bind_refs([&D1Type::Integer(id)])?
        .first::<Report>(None)
        .await?;
    let Some(r) = r else {
        return reply(o, json!({"error":"ReportNotFound"}), 400);
    };
    let qid = r.queue_id;
    let queues = super::ozone_queues::views(db, &qid.into_iter().collect::<Vec<_>>()).await?;
    let Some(mut v) = view(r) else {
        return reply(o, json!({"error":"ReportNotFound"}), 400);
    };
    if let Some(q) = qid.and_then(|id| queues.get(&id)) {
        v["queue"] = q.clone();
    }
    reply(o, json!({"report":v}), 200)
}

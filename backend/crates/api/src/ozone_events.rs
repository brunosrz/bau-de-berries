//! Auditable moderation actions shared with the PDS and labeler.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(o: Option<&str>, v: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}

#[derive(Deserialize)]
struct Event {
    id: i64,
    subject_json: String,
    event_json: String,
    created_by: String,
    created_at: String,
    tool_json: Option<String>,
    blob_json: String,
}
const SELECT: &str = "SELECT id,subject_json,event_json,created_by,subject_blob_cids AS blob_json,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) AS created_at,tool_json FROM ozone_moderation_events";
fn view(e: Event) -> Option<Value> {
    let mut v = json!({"id":e.id,"event":serde_json::from_str::<Value>(&e.event_json).ok()?,
      "subject":serde_json::from_str::<Value>(&e.subject_json).ok()?,"subjectBlobCids":serde_json::from_str::<Value>(&e.blob_json).ok()?,
      "createdBy":e.created_by,"createdAt":e.created_at});
    if let Some(tool) = e
        .tool_json
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    {
        v["modTool"] = tool;
    }
    Some(v)
}

pub(super) fn strings(v: Option<&Value>, max: usize) -> Option<Vec<String>> {
    match v {
        None => Some(vec![]),
        Some(v) => {
            let a = v.as_array()?;
            if a.len() > max {
                return None;
            }
            a.iter()
                .map(|s| {
                    s.as_str()
                        .filter(|s| !s.is_empty() && s.len() <= 256)
                        .map(str::to_owned)
                })
                .collect()
        }
    }
}

fn validate(event: &Value) -> Option<&str> {
    let typ = event["$type"]
        .as_str()?
        .strip_prefix("tools.ozone.moderation.defs#")?;
    if !matches!(
        typ,
        "modEventTakedown"
            | "modEventReverseTakedown"
            | "modEventComment"
            | "modEventAcknowledge"
            | "modEventEscalate"
            | "modEventLabel"
            | "modEventTag"
            | "modEventMute"
            | "modEventUnmute"
            | "modEventMuteReporter"
            | "modEventUnmuteReporter"
            | "modEventPriorityScore"
            | "modEventResolveAppeal"
            | "modEventEmail"
            | "revokeAccountCredentialsEvent"
    ) {
        return None;
    }
    if event
        .get("comment")
        .is_some_and(|v| v.as_str().is_none_or(|s| s.len() > 4096))
    {
        return None;
    }
    if event
        .get("durationInHours")
        .is_some_and(|v| v.as_i64().is_none_or(|n| !(1..=8760).contains(&n)))
    {
        return None;
    }
    if matches!(typ, "modEventMute" | "modEventMuteReporter")
        && event.get("durationInHours").is_none()
    {
        return None;
    }
    if typ == "modEventEmail"
        && (event["subjectLine"]
            .as_str()
            .is_none_or(|s| s.is_empty() || s.len() > 256 || s.contains(['\r', '\n']))
            || event["content"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty() || s.len() > 20000))
    {
        return None;
    }
    if event
        .get("strikeCount")
        .is_some_and(|v| v.as_i64().is_none_or(|n| !(0..=100).contains(&n)))
        || event
            .get("strikeExpiresAt")
            .is_some_and(|v| v.as_str().is_none_or(|s| s.len() > 64))
    {
        return None;
    }
    if typ == "modEventPriorityScore"
        && event["score"]
            .as_i64()
            .is_none_or(|n| !(0..=100).contains(&n))
    {
        return None;
    }
    if typ == "modEventLabel" {
        for field in ["createLabelVals", "negateLabelVals"] {
            if event.get(field).is_none()
                || strings(event.get(field), 25)?
                    .iter()
                    .any(|s| !super::moderation_labels::valid_value(s))
            {
                return None;
            }
        }
    }
    if typ == "modEventTag" {
        for field in ["add", "remove"] {
            if event.get(field).is_none() {
                return None;
            }
            strings(event.get(field), 25)?;
        }
    }
    Some(typ)
}

async fn exists(db: &worker::D1Database, subject: &Value, key: &str, kind: &str) -> Result<bool> {
    let (did, col, rkey) = if kind == "record" {
        let Ok(p) = crate::atproto_data::parse_at_uri(key) else {
            return Ok(false);
        };
        (p.authority, p.collection, p.rkey)
    } else {
        (
            subject["did"].as_str().unwrap_or("").to_owned(),
            String::new(),
            String::new(),
        )
    };
    let row=db.prepare("SELECT 1 AS found FROM forum_accounts a WHERE a.atproto_did=?1 AND (?2='' OR EXISTS(SELECT 1 FROM atproto_repo_records r WHERE r.account_id=a.id AND r.collection=?2 AND r.rkey=?3 AND r.cid=?4))")
      .bind_refs([&D1Type::Text(&did),&D1Type::Text(&col),&D1Type::Text(&rkey),&D1Type::Text(subject["cid"].as_str().unwrap_or(""))])?.first::<Value>(None).await?;
    Ok(row.is_some())
}

pub(super) async fn handle(mut request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    let write = matches!(method, "emitEvent" | "emitEvents");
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
    if !write {
        let p: std::collections::BTreeMap<_, _> =
            request.url()?.query_pairs().into_owned().collect();
        if method == "getEvent" {
            let Some(id) = p
                .get("id")
                .and_then(|v| v.parse::<i32>().ok())
                .filter(|n| *n > 0)
            else {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            };
            let event = db
                .prepare(&format!("{SELECT} WHERE id=?1 AND state='applied'"))
                .bind_refs([&D1Type::Integer(id)])?
                .first::<Event>(None)
                .await?;
            return match event.and_then(view) {
                Some(v) => reply(o, v, 200),
                None => reply(o, json!({"error":"NotFound"}), 400),
            };
        }
        let Some(limit) = p
            .get("limit")
            .map_or(Some(50), |v| v.parse::<i32>().ok())
            .filter(|n| (1..=100).contains(n))
        else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let direction = p.get("sortDirection").map_or("desc", String::as_str);
        if !matches!(direction, "asc" | "desc")
            || p.get("subjectType")
                .is_some_and(|v| !matches!(v.as_str(), "account" | "record" | "conversation"))
            || ["includeAllUserRecords", "hasComment", "withStrike"]
                .iter()
                .any(|k| {
                    p.get(*k)
                        .is_some_and(|v| !matches!(v.as_str(), "true" | "false"))
                })
        {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let cursor = match p.get("cursor") {
            None => {
                if direction == "asc" {
                    0
                } else {
                    i32::MAX
                }
            }
            Some(v) => match v.parse::<i32>().ok().filter(|n| *n > 0) {
                Some(n) => n,
                None => return reply(o, json!({"error":"InvalidRequest"}), 400),
            },
        };
        let pairs: Vec<_> = request.url()?.query_pairs().into_owned().collect();
        let mut filters = json!({});
        for (k, v) in &pairs {
            if matches!(
                k.as_str(),
                "types"
                    | "collections"
                    | "addedLabels"
                    | "removedLabels"
                    | "addedTags"
                    | "removedTags"
                    | "reportTypes"
                    | "policies"
                    | "modTool"
            ) {
                if filters.get(k).is_none() {
                    filters[k] = json!([]);
                }
                filters[k].as_array_mut().unwrap().push(json!(v));
            } else {
                filters[k] = json!(v);
            }
        }
        if filters["collections"]
            .as_array()
            .is_some_and(|a| a.len() > 20)
        {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let f = filters.to_string();
        let comparator = if direction == "asc" { ">" } else { "<" };
        let sql=format!("{SELECT} WHERE state='applied' AND id {comparator} ?2
          AND (json_extract(?1,'$.createdBy') IS NULL OR created_by=json_extract(?1,'$.createdBy'))
          AND (json_extract(?1,'$.subject') IS NULL OR subject_key=json_extract(?1,'$.subject')
            OR (json_extract(?1,'$.includeAllUserRecords')='true' AND substr(json_extract(subject_json,'$.uri'),1,length(json_extract(?1,'$.subject'))+6)='at://' || json_extract(?1,'$.subject') || '/'))
          AND (json_array_length(?1,'$.types') IS NULL OR 'tools.ozone.moderation.defs#' || event_type IN (SELECT value FROM json_each(?1,'$.types')))
          AND (json_extract(?1,'$.subjectType') IS NULL OR json_extract(?1,'$.includeAllUserRecords')='true' OR json_extract(?1,'$.subject') IS NOT NULL
            OR (json_extract(?1,'$.subjectType')='account' AND json_extract(subject_json,'$.did') IS NOT NULL)
            OR (json_extract(?1,'$.subjectType')='record' AND json_extract(subject_json,'$.uri') IS NOT NULL))
          AND (json_array_length(?1,'$.collections') IS NULL OR json_extract(subject_json,'$.uri') IS NULL
            OR EXISTS(SELECT 1 FROM json_each(?1,'$.collections') c WHERE instr(subject_key,'/' || c.value || '/')>0))
          AND (json_extract(?1,'$.createdAfter') IS NULL OR julianday(created_at)>julianday(json_extract(?1,'$.createdAfter')))
          AND (json_extract(?1,'$.createdBefore') IS NULL OR julianday(created_at)<julianday(json_extract(?1,'$.createdBefore')))
          AND (json_extract(?1,'$.hasComment') IS NULL OR json_extract(?1,'$.hasComment')='false' OR length(coalesce(json_extract(event_json,'$.comment'),''))>0)
          AND (json_extract(?1,'$.comment') IS NULL OR instr(lower(coalesce(json_extract(event_json,'$.comment'),'')),lower(json_extract(?1,'$.comment')))>0)
          AND NOT EXISTS(SELECT 1 FROM json_each(?1,'$.addedLabels') f WHERE NOT EXISTS(SELECT 1 FROM json_each(event_json,'$.createLabelVals') v WHERE v.value=f.value))
          AND NOT EXISTS(SELECT 1 FROM json_each(?1,'$.removedLabels') f WHERE NOT EXISTS(SELECT 1 FROM json_each(event_json,'$.negateLabelVals') v WHERE v.value=f.value))
          AND NOT EXISTS(SELECT 1 FROM json_each(?1,'$.addedTags') f WHERE NOT EXISTS(SELECT 1 FROM json_each(event_json,'$.add') v WHERE v.value=f.value))
          AND NOT EXISTS(SELECT 1 FROM json_each(?1,'$.removedTags') f WHERE NOT EXISTS(SELECT 1 FROM json_each(event_json,'$.remove') v WHERE v.value=f.value))
          AND (json_array_length(?1,'$.reportTypes') IS NULL OR json_extract(event_json,'$.reportType') IN (SELECT value FROM json_each(?1,'$.reportTypes')))
          AND (json_array_length(?1,'$.policies') IS NULL OR EXISTS(SELECT 1 FROM json_each(event_json,'$.policies') p JOIN json_each(?1,'$.policies') f ON p.value=f.value))
          AND (json_array_length(?1,'$.modTool') IS NULL OR json_extract(tool_json,'$.name') IN (SELECT value FROM json_each(?1,'$.modTool')))
          AND (json_extract(?1,'$.batchId') IS NULL OR json_extract(event_json,'$.batchId')=json_extract(?1,'$.batchId'))
          AND (json_extract(?1,'$.ageAssuranceState') IS NULL OR json_extract(event_json,'$.status')=json_extract(?1,'$.ageAssuranceState'))
          AND (json_extract(?1,'$.withStrike') IS NULL OR (json_extract(?1,'$.withStrike')='true')=(json_extract(event_json,'$.strikeCount') IS NOT NULL))
          ORDER BY id {direction} LIMIT ?3");
        let rows = db
            .prepare(&sql)
            .bind_refs([
                &D1Type::Text(&f),
                &D1Type::Integer(cursor),
                &D1Type::Integer(limit + 1),
            ])?
            .all()
            .await?
            .results::<Event>()?;
        let more = rows.len() > limit as usize;
        let next = rows.get((limit - 1) as usize).map(|r| r.id.to_string());
        let mut out = json!({"events":rows.into_iter().take(limit as usize).filter_map(view).collect::<Vec<_>>()});
        if more {
            out["cursor"] = json!(next);
        }
        return reply(o, out, 200);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 32768 {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if method == "emitEvents" {
        let Some(subjects) = input["subjects"].as_array() else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        if subjects.is_empty() {
            return reply(o, json!({"error":"EmptySubjects"}), 400);
        }
        if subjects.len() > 100 {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let mut seen = std::collections::HashSet::new();
        for entry in subjects {
            let Some((key, _)) = super::moderation_subjects::subject_key(&entry["subject"]) else {
                return reply(o, json!({"error":"InvalidRequest"}), 400);
            };
            if !seen.insert(key) {
                return reply(o, json!({"error":"DuplicateSubjects"}), 400);
            }
        }
        let Some(typ) = validate(&input["event"]) else {
            return reply(o, json!({"error":"UnsupportedEvent"}), 400);
        };
        if !matches!(
            typ,
            "modEventTakedown"
                | "modEventAcknowledge"
                | "modEventLabel"
                | "modEventReverseTakedown"
                | "modEventTag"
        ) {
            return reply(o, json!({"error":"UnsupportedEvent"}), 400);
        }
        if input["createdBy"].as_str() != Some(actor.atproto_did.as_str()) {
            return reply(o, json!({"error":"Forbidden"}), 403);
        }
        let mut events = Vec::new();
        let mut failed = Vec::new();
        for entry in subjects {
            let mut item = entry.clone();
            item["event"] = input["event"].clone();
            item["createdBy"] = input["createdBy"].clone();
            if let Some(tool) = input.get("modTool") {
                item["modTool"] = tool.clone();
            }
            match emit(
                &db,
                env,
                &item,
                &actor.account_id,
                &actor.atproto_did,
                &principal,
            )
            .await?
            {
                Ok(v) => events.push(v),
                Err((name, _)) => {
                    failed.push(json!({"subject":entry["subject"],"error":name,"errorName":name}))
                }
            }
        }
        return reply(o, json!({"events":events,"failedEvents":failed}), 200);
    }
    match emit(
        &db,
        env,
        &input,
        &actor.account_id,
        &actor.atproto_did,
        &principal,
    )
    .await?
    {
        Ok(v) => reply(o, v, 200),
        Err((name, status)) => reply(o, json!({"error":name}), status),
    }
}

pub(super) async fn emit(
    db: &worker::D1Database,
    env: &Env,
    input: &Value,
    actor_id: &str,
    actor_did: &str,
    principal: &crate::authorization::SubjectAttributes,
) -> Result<std::result::Result<Value, (&'static str, u16)>> {
    if input["createdBy"].as_str() != Some(actor_did) {
        return Ok(Err(("Forbidden", 403)));
    }
    let subject = &input["subject"];
    let Some((key, kind)) = super::moderation_subjects::subject_key(subject) else {
        return Ok(Err(("InvalidSubject", 400)));
    };
    if kind == "blob" || !exists(db, subject, &key, kind).await? {
        return Ok(Err(("SubjectNotFound", 400)));
    }
    let blobs = strings(input.get("subjectBlobCids"), 100);
    let Some(blobs) = blobs else {
        return Ok(Err(("InvalidRequest", 400)));
    };
    if !blobs.is_empty() && kind != "record" {
        return Ok(Err(("InvalidSubject", 400)));
    }
    if !blobs.is_empty() {
        let parsed = crate::atproto_data::parse_at_uri(&key).unwrap();
        for cid in &blobs {
            if cid.parse::<cid::Cid>().map_or(true, |c| c.codec() != 0x55) {
                return Ok(Err(("InvalidRequest", 400)));
            }
            let found = db.prepare("SELECT 1 AS found FROM atproto_record_blobs b JOIN forum_accounts a ON a.id=b.account_id WHERE a.atproto_did=?1 AND b.collection=?2 AND b.rkey=?3 AND b.cid=?4")
                .bind_refs([&D1Type::Text(&parsed.authority), &D1Type::Text(&parsed.collection), &D1Type::Text(&parsed.rkey), &D1Type::Text(cid)])?
                .first::<i32>(Some("found")).await?.is_some();
            if !found {
                return Ok(Err(("BlobNotFound", 400)));
            }
        }
    }
    let event = &input["event"];
    let Some(typ) = validate(event) else {
        return Ok(Err(("InvalidEvent", 400)));
    };
    if matches!(typ, "modEventEmail" | "revokeAccountCredentialsEvent") && kind != "account" {
        return Ok(Err(("InvalidSubject", 400)));
    }
    if (kind == "account" && matches!(typ, "modEventTakedown" | "modEventReverseTakedown")
        || matches!(typ, "modEventEmail" | "revokeAccountCredentialsEvent"))
        && !crate::authorization::authorize(
            principal,
            crate::authorization::Action::ManageAccountCredentials,
            None,
            None,
        )
        .allowed
    {
        return Ok(Err(("Forbidden", 403)));
    }
    if kind == "account" && matches!(typ, "modEventEmail" | "revokeAccountCredentialsEvent") {
        let protected = db.prepare("SELECT 1 AS found FROM forum_accounts a JOIN site_account_roles r ON r.account_id=a.id WHERE a.atproto_did=?1 AND r.role_key='site_admin' AND (r.expires_at IS NULL OR r.expires_at>CURRENT_TIMESTAMP)")
            .bind_refs([&D1Type::Text(&key)])?.first::<i32>(Some("found")).await?.is_some();
        let site_admin = db.prepare("SELECT 1 AS found FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin' AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP)")
            .bind_refs([&D1Type::Text(actor_id)])?.first::<i32>(Some("found")).await?.is_some();
        if protected && !site_admin {
            return Ok(Err(("Forbidden", 403)));
        }
    }
    if let Some(action) = input.get("reportAction") {
        if !action.is_object()
            || (action["allOwned"] == true
                || action.get("subjects").is_some()
                || action.get("subjectTypes").is_some())
                && kind != "account"
            || action.get("subjects").is_some() && action.get("subjectTypes").is_some()
            || action.get("ids").is_some_and(|v| {
                v.as_array().is_none_or(|a| {
                    a.len() > 100 || a.iter().any(|n| n.as_i64().is_none_or(|i| i <= 0))
                })
            })
            || strings(action.get("types"), 100).is_none()
            || strings(action.get("subjectTypes"), 4).is_none()
            || action
                .get("note")
                .is_some_and(|v| v.as_str().is_none_or(|s| s.len() > 4096))
        {
            return Ok(Err(("InvalidRequest", 400)));
        }
        if let Some(subjects) = action.get("subjects") {
            if subjects.as_array().is_none_or(|a| {
                a.len() > 100
                    || a.iter()
                        .any(|s| super::moderation_subjects::subject_key(s).is_none())
            }) {
                return Ok(Err(("InvalidRequest", 400)));
            }
        }
    }
    let external = match input.get("externalId") {
        None => None,
        Some(v) => match v.as_str().filter(|s| !s.is_empty() && s.len() <= 256) {
            Some(s) => Some(s),
            None => return Ok(Err(("InvalidRequest", 400))),
        },
    };
    let tool = input.get("modTool").map(Value::to_string);
    let report_action = input
        .get("reportAction")
        .cloned()
        .or_else(|| {
            (kind == "account"
                && event["acknowledgeAccountSubjects"] == true
                && matches!(typ, "modEventTakedown" | "modEventAcknowledge"))
            .then(|| json!({"allOwned":true}))
        })
        .map(|v| v.to_string())
        .unwrap_or_default();
    let sj = subject.to_string();
    let ej = event.to_string();
    let inserted=db.prepare("INSERT INTO ozone_moderation_events(subject_key,subject_json,event_type,event_json,created_by,actor_account_id,external_id,tool_json,report_action_json,subject_blob_cids) VALUES (?1,?2,?3,?4,?5,?6,nullif(?7,''),nullif(?8,''),nullif(?9,''),?10) ON CONFLICT DO NOTHING RETURNING id")
      .bind_refs([&D1Type::Text(&key),&D1Type::Text(&sj),&D1Type::Text(typ),&D1Type::Text(&ej),&D1Type::Text(actor_did),&D1Type::Text(actor_id),&D1Type::Text(external.unwrap_or("")),&D1Type::Text(tool.as_deref().unwrap_or("")),&D1Type::Text(&report_action),&D1Type::Text(&serde_json::to_string(&blobs).unwrap())])?.first::<i32>(Some("id")).await?;
    let Some(id) = inserted else {
        return Ok(Err(("DuplicateExternalId", 400)));
    };
    if let Err(e) = apply(db, env, id, subject, &key, typ, event, actor_id, actor_did).await? {
        db.prepare("UPDATE ozone_moderation_events SET state='failed' WHERE id=?1")
            .bind_refs([&D1Type::Integer(id)])?
            .run()
            .await?;
        return Ok(Err(e));
    }
    let row = db
        .prepare(&format!("{SELECT} WHERE id=?1 AND state='applied'"))
        .bind_refs([&D1Type::Integer(id)])?
        .first::<Event>(None)
        .await?;
    Ok(row.and_then(view).ok_or(("EventUnavailable", 503)))
}

async fn apply(
    db: &worker::D1Database,
    env: &Env,
    id: i32,
    subject: &Value,
    key: &str,
    typ: &str,
    event: &Value,
    actor_id: &str,
    actor_did: &str,
) -> Result<std::result::Result<(), (&'static str, u16)>> {
    let reference = format!("ozone:{id}");
    if matches!(typ, "modEventTakedown" | "modEventReverseTakedown") {
        let applied = i32::from(typ == "modEventTakedown");
        if let Err(e) = super::moderation_subjects::apply_status(
            db,
            actor_id,
            actor_did,
            subject,
            Some((applied, reference.clone())),
            None,
        )
        .await?
        {
            return Ok(Err(e));
        }
    }
    let hours = event["durationInHours"].as_i64().unwrap_or(0) as i32;
    let mut statements = Vec::new();
    if typ == "modEventTakedown" && subject.get("uri").is_some() {
        let did = crate::atproto_data::parse_at_uri(key).unwrap().authority;
        statements.push(db.prepare("INSERT OR IGNORE INTO ozone_record_blob_takedowns(event_id,record_uri,blob_key,subject_json) SELECT e.id,e.subject_key,?2 || '#' || j.value,json_object('$type','com.atproto.admin.defs#repoBlobRef','did',?2,'cid',j.value) FROM ozone_moderation_events e,json_each(e.subject_blob_cids) j WHERE e.id=?1")
            .bind_refs([&D1Type::Integer(id), &D1Type::Text(&did)])?);
    } else if typ == "modEventReverseTakedown" && subject.get("uri").is_some() {
        statements.push(
            db.prepare(
                "UPDATE ozone_record_blob_takedowns SET active=0 WHERE record_uri=?1 AND active=1",
            )
            .bind_refs([&D1Type::Text(key)])?,
        );
    }
    match typ {
        "revokeAccountCredentialsEvent" => {
            for sql in [
                "DELETE FROM forum_sessions WHERE account_id IN (SELECT id FROM forum_accounts WHERE atproto_did=?1)",
                "UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE revoked_at IS NULL AND account_id IN (SELECT id FROM forum_accounts WHERE atproto_did=?1)",
                "UPDATE atproto_oauth_sessions SET revoked=1 WHERE revoked=0 AND account_id IN (SELECT id FROM forum_accounts WHERE atproto_did=?1)",
                "UPDATE atproto_app_passwords SET revoked_at=CURRENT_TIMESTAMP WHERE revoked_at IS NULL AND account_id IN (SELECT id FROM forum_accounts WHERE atproto_did=?1)",
            ] {
                statements.push(db.prepare(sql).bind_refs([&D1Type::Text(key)])?);
            }
        }
        "modEventEmail" => {
            let email=db.prepare("SELECT email FROM forum_accounts WHERE atproto_did=?1 AND status='active' AND email_verified_at IS NOT NULL")
              .bind_refs([&D1Type::Text(key)])?.first::<String>(Some("email")).await?;
            let Some(email) = email else {
                return Ok(Err(("AccountNotFound", 400)));
            };
            if !super::is_local(env) {
                let from = env.var("EMAIL_FROM")?.to_string();
                let api_key = env.secret("RESEND_API_KEY")?.to_string();
                let payload = json!({"from":from,"to":[email],"subject":event["subjectLine"],"text":event["content"]});
                let idem = super::hash_token(&format!("ozone:{actor_did}:{key}:{id}"));
                if super::send_resend_email(&api_key, &idem, payload)
                    .await
                    .is_err()
                {
                    return Ok(Err(("EmailDeliveryFailed", 503)));
                }
            }
        }
        "modEventTakedown" if hours > 0 => {
            statements.push(db.prepare("INSERT INTO ozone_scheduled_actions(event_id,subject_key,action,value,due_at) SELECT ?1,?2,'reverseTakedown',?3,datetime('now','+' || ?4 || ' hours') WHERE EXISTS(SELECT 1 FROM ozone_moderation_events WHERE id=?1 AND state='pending')")
              .bind_refs([&D1Type::Integer(id),&D1Type::Text(key),&D1Type::Text(&reference),&D1Type::Integer(hours)])?);
        }
        "modEventMute" | "modEventUnmute" | "modEventMuteReporter" | "modEventUnmuteReporter" => {
            let column = if matches!(typ, "modEventMute" | "modEventUnmute") {
                "muted_until"
            } else {
                "reporter_muted_until"
            };
            let duration = if matches!(typ, "modEventMute" | "modEventMuteReporter") {
                hours
            } else {
                0
            };
            statements.push(db.prepare(&format!("INSERT INTO ozone_subject_state(subject_key,{column}) VALUES (?1,CASE WHEN ?2=0 THEN NULL ELSE datetime('now','+' || ?2 || ' hours') END) ON CONFLICT(subject_key) DO UPDATE SET {column}=excluded.{column}"))
              .bind_refs([&D1Type::Text(key),&D1Type::Integer(duration)])?);
        }
        "modEventPriorityScore" => {
            statements.push(db.prepare("INSERT INTO ozone_subject_state(subject_key,priority_score) VALUES (?1,?2) ON CONFLICT(subject_key) DO UPDATE SET priority_score=excluded.priority_score")
              .bind_refs([&D1Type::Text(key),&D1Type::Integer(event["score"].as_i64().unwrap_or(0) as i32)])?);
        }
        "modEventComment" if event["sticky"].as_bool() == Some(true) => {
            statements.push(db.prepare("INSERT INTO ozone_subject_state(subject_key,sticky_comment) VALUES (?1,nullif(?2,'')) ON CONFLICT(subject_key) DO UPDATE SET sticky_comment=excluded.sticky_comment")
              .bind_refs([&D1Type::Text(key),&D1Type::Text(event["comment"].as_str().unwrap_or(""))])?);
        }
        "modEventAcknowledge" | "modEventEscalate" => {
            let state = if typ == "modEventAcknowledge" {
                "acknowledged"
            } else {
                "escalated"
            };
            statements.push(db.prepare("INSERT INTO ozone_subject_state(subject_key,review_state) VALUES (?1,?2) ON CONFLICT(subject_key) DO UPDATE SET review_state=excluded.review_state")
              .bind_refs([&D1Type::Text(key),&D1Type::Text(state)])?);
        }
        "modEventTag" => {
            let add = strings(event.get("add"), 25).unwrap_or_default();
            let remove = strings(event.get("remove"), 25).unwrap_or_default();
            statements.push(db.prepare("DELETE FROM ozone_subject_tags WHERE subject_key=?1 AND tag IN (SELECT value FROM json_each(?2))")
              .bind_refs([&D1Type::Text(key),&D1Type::Text(&json!(remove).to_string())])?);
            statements.push(db.prepare("INSERT INTO ozone_subject_tags(subject_key,tag,expires_at) SELECT ?1,value,CASE WHEN ?3=0 THEN NULL ELSE datetime('now','+' || ?3 || ' hours') END FROM json_each(?2) WHERE true ON CONFLICT(subject_key,tag) DO UPDATE SET expires_at=excluded.expires_at WHERE ozone_subject_tags.expires_at IS NOT NULL AND ozone_subject_tags.expires_at<=CURRENT_TIMESTAMP")
              .bind_refs([&D1Type::Text(key),&D1Type::Text(&json!(add).to_string()),&D1Type::Integer(hours)])?);
        }
        "modEventLabel" => {
            let timestamp: String = db
                .prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now') AS ts")
                .first(Some("ts"))
                .await?
                .ok_or_else(|| worker::Error::RustError("Missing timestamp".into()))?;
            for (field, neg) in [("negateLabelVals", true), ("createLabelVals", false)] {
                for val in strings(event.get(field), 25).unwrap_or_default() {
                    let label =
                        super::moderation_labels::signed_label(env, key, &val, neg, &timestamp)?
                            .to_string();
                    statements.push(db.prepare("INSERT INTO atproto_label_events(uri,val,label_json,created_at) SELECT ?1,?2,?3,?4 WHERE EXISTS(SELECT 1 FROM ozone_moderation_events WHERE id=?5 AND state='pending')")
                      .bind_refs([&D1Type::Text(key),&D1Type::Text(&val),&D1Type::Text(&label),&D1Type::Text(&timestamp),&D1Type::Integer(id)])?);
                    if !neg && hours > 0 {
                        statements.push(db.prepare("INSERT INTO ozone_scheduled_actions(event_id,subject_key,action,value,due_at) SELECT ?1,?2,'negateLabel',json_object('val',?3,'seq',(SELECT max(seq) FROM atproto_label_events WHERE uri=?2 AND val=?3)),datetime('now','+' || ?4 || ' hours') WHERE EXISTS(SELECT 1 FROM ozone_moderation_events WHERE id=?1 AND state='pending')")
                          .bind_refs([&D1Type::Integer(id),&D1Type::Text(key),&D1Type::Text(&val),&D1Type::Integer(hours)])?);
                    }
                }
            }
        }
        _ => {}
    }
    // Resolve report targeting from the durable event in the same transaction as its effects.
    statements.push(db.prepare("INSERT OR IGNORE INTO ozone_event_reports(event_id,report_number)
      SELECT e.id,r.report_number FROM ozone_moderation_events e JOIN forum_reports r
      WHERE e.id=?1 AND e.state='pending' AND e.report_action_json IS NOT NULL
      AND r.status IN ('open','reviewing')
      AND (
        (r.report_number IN (SELECT value FROM json_each(e.report_action_json,'$.ids'))
          AND (json_extract(r.subject_json,'$.did')=e.subject_key OR json_extract(r.subject_json,'$.uri')=e.subject_key
            OR (json_extract(e.subject_json,'$.did') IS NOT NULL AND substr(json_extract(r.subject_json,'$.uri'),1,length(e.subject_key)+6)='at://' || e.subject_key || '/')))
        OR (
          r.status='open' AND r.is_escalated=0 AND NOT EXISTS(SELECT 1 FROM moderation_report_assignments a WHERE a.report_number=r.report_number AND a.end_at IS NULL)
          AND (json_extract(e.report_action_json,'$.all')=1 OR r.reason_type IN (SELECT value FROM json_each(e.report_action_json,'$.types')) OR json_extract(e.report_action_json,'$.allOwned')=1)
          AND (json_extract(r.subject_json,'$.did')=e.subject_key OR json_extract(r.subject_json,'$.uri')=e.subject_key
            OR (json_extract(e.subject_json,'$.did') IS NOT NULL AND substr(json_extract(r.subject_json,'$.uri'),1,length(e.subject_key)+6)='at://' || e.subject_key || '/'))
        )
      )").bind_refs([&D1Type::Integer(id)])?);
    if matches!(
        typ,
        "modEventAcknowledge" | "modEventTakedown" | "modEventResolveAppeal"
    ) {
        statements.push(db.prepare("UPDATE forum_reports SET status='resolved',reviewed_by=?2,reviewed_at=CURRENT_TIMESTAMP WHERE report_number IN (SELECT report_number FROM ozone_event_reports WHERE event_id=?1)")
          .bind_refs([&D1Type::Integer(id),&D1Type::Text(actor_id)])?);
    } else if typ == "modEventEscalate" {
        statements.push(db.prepare("UPDATE forum_reports SET is_escalated=1,reviewed_by=?2,reviewed_at=CURRENT_TIMESTAMP WHERE report_number IN (SELECT report_number FROM ozone_event_reports WHERE event_id=?1)")
          .bind_refs([&D1Type::Integer(id),&D1Type::Text(actor_id)])?);
    }
    statements.push(
        db.prepare(
            "UPDATE ozone_moderation_events SET state='applied' WHERE id=?1 AND state='pending'",
        )
        .bind_refs([&D1Type::Integer(id)])?,
    );
    db.batch(statements).await?;
    Ok(Ok(()))
}

pub(super) async fn maintain(env: &Env) -> Result<()> {
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Pending {
        id: i32,
        subject_key: String,
        subject_json: String,
        event_type: String,
        event_json: String,
        actor_account_id: String,
        created_by: String,
    }
    let pending=db.prepare("SELECT id,subject_key,subject_json,event_type,event_json,actor_account_id,created_by FROM ozone_moderation_events WHERE state='pending' AND created_at<datetime('now','-5 minutes') ORDER BY id LIMIT 20").all().await?.results::<Pending>()?;
    for p in pending {
        let (Ok(subject), Ok(event)) = (
            serde_json::from_str::<Value>(&p.subject_json),
            serde_json::from_str::<Value>(&p.event_json),
        ) else {
            continue;
        };
        if apply(
            &db,
            env,
            p.id,
            &subject,
            &p.subject_key,
            &p.event_type,
            &event,
            &p.actor_account_id,
            &p.created_by,
        )
        .await?
        .is_err()
        {
            db.prepare("UPDATE ozone_moderation_events SET state='failed' WHERE id=?1")
                .bind_refs([&D1Type::Integer(p.id)])?
                .run()
                .await?;
        }
    }
    #[derive(Deserialize)]
    struct Job {
        id: i32,
        event_id: i32,
        subject_key: String,
        action: String,
        value: String,
        subject_json: String,
        actor_account_id: String,
        created_by: String,
    }
    let jobs=db.prepare("SELECT j.id,j.event_id,j.subject_key,j.action,j.value,e.subject_json,e.actor_account_id,e.created_by FROM ozone_scheduled_actions j JOIN ozone_moderation_events e ON e.id=j.event_id WHERE j.completed_at IS NULL AND j.due_at<=CURRENT_TIMESTAMP AND e.state='applied' ORDER BY j.id LIMIT 50").all().await?.results::<Job>()?;
    for j in jobs {
        if j.action == "reverseTakedown" {
            let current=db.prepare("SELECT 1 AS found FROM atproto_subject_status WHERE subject_key=?1 AND takedown=1 AND takedown_ref=?2").bind_refs([&D1Type::Text(&j.subject_key),&D1Type::Text(&j.value)])?.first::<Value>(None).await?.is_some();
            if current {
                let Ok(subject) = serde_json::from_str::<Value>(&j.subject_json) else {
                    continue;
                };
                if super::moderation_subjects::apply_status(
                    &db,
                    &j.actor_account_id,
                    &j.created_by,
                    &subject,
                    Some((0, j.value.clone())),
                    None,
                )
                .await?
                .is_err()
                {
                    continue;
                }
                db.prepare("UPDATE ozone_record_blob_takedowns SET active=0 WHERE event_id=?1 AND active=1")
                    .bind_refs([&D1Type::Integer(j.event_id)])?.run().await?;
            }
        } else if j.action == "negateLabel" {
            let Ok(v) = serde_json::from_str::<Value>(&j.value) else {
                continue;
            };
            let (Some(val), Some(seq)) = (v["val"].as_str(), v["seq"].as_i64()) else {
                continue;
            };
            let current = db
                .prepare("SELECT max(seq) AS seq FROM atproto_label_events WHERE uri=?1 AND val=?2")
                .bind_refs([&D1Type::Text(&j.subject_key), &D1Type::Text(val)])?
                .first::<Value>(None)
                .await?;
            if current.as_ref().and_then(|v| v["seq"].as_i64()) == Some(seq) {
                let ts: String = db
                    .prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now') AS ts")
                    .first(Some("ts"))
                    .await?
                    .ok_or_else(|| worker::Error::RustError("Missing timestamp".into()))?;
                let label =
                    super::moderation_labels::signed_label(env, &j.subject_key, val, true, &ts)?
                        .to_string();
                db.prepare("INSERT INTO atproto_label_events(uri,val,label_json,created_at) SELECT ?1,?2,?3,?4 WHERE (SELECT max(seq) FROM atproto_label_events WHERE uri=?1 AND val=?2)=?5")
                  .bind_refs([&D1Type::Text(&j.subject_key),&D1Type::Text(val),&D1Type::Text(&label),&D1Type::Text(&ts),&D1Type::Integer(seq as i32)])?.run().await?;
            }
        }
        db.prepare("UPDATE ozone_scheduled_actions SET completed_at=CURRENT_TIMESTAMP WHERE id=?1")
            .bind_refs([&D1Type::Integer(j.id)])?
            .run()
            .await?;
        let _ = j.event_id;
    }
    Ok(())
}

pub(super) async fn views_by_ids(db: &worker::D1Database, ids: &str) -> Result<Vec<Value>> {
    let rows = db
        .prepare(&format!(
            "{SELECT} WHERE state='applied' AND id IN (SELECT value FROM json_each(?1))"
        ))
        .bind_refs([&D1Type::Text(ids)])?
        .all()
        .await?
        .results::<Event>()?;
    Ok(rows.into_iter().filter_map(view).collect())
}

#[cfg(test)]
mod tests {
    use super::{strings, validate};
    use serde_json::json;

    #[test]
    fn event_validation_enforces_type_specific_limits() {
        let prefix = "tools.ozone.moderation.defs#";
        assert_eq!(
            validate(&json!({"$type":format!("{prefix}modEventComment"),"comment":"ok"})),
            Some("modEventComment")
        );
        assert!(validate(&json!({"$type":format!("{prefix}modEventMute")})).is_none());
        assert_eq!(
            validate(&json!({"$type":format!("{prefix}modEventMute"),"durationInHours":1})),
            Some("modEventMute")
        );
        assert!(
            validate(&json!({"$type":format!("{prefix}modEventMute"),"durationInHours":8761}))
                .is_none()
        );
        assert!(validate(&json!({"$type":format!("{prefix}modEventEmail"),"subjectLine":"bad\nheader","content":"hello"})).is_none());
        assert!(
            validate(&json!({"$type":format!("{prefix}modEventPriorityScore"),"score":101}))
                .is_none()
        );
        assert!(validate(&json!({"$type":format!("{prefix}modEventLabel"),"createLabelVals":["!unknown"],"negateLabelVals":[]})).is_none());
        assert!(validate(&json!({"$type":format!("{prefix}unknown")})).is_none());
    }

    #[test]
    fn string_lists_are_bounded_and_typed() {
        assert_eq!(strings(None, 1), Some(vec![]));
        assert_eq!(strings(Some(&json!(["ok"])), 1), Some(vec!["ok".into()]));
        for value in [json!(["a", "b"]), json!([""]), json!([42]), json!("x")] {
            assert!(strings(Some(&value), 1).is_none());
        }
    }
}

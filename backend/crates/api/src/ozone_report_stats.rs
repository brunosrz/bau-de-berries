//! Report statistics derived from the shared report and moderation histories.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Database, D1Type, Request, Response, Result};

#[derive(Deserialize)]
struct Metrics {
    pending: i64,
    inbound: i64,
    closed: i64,
    escalated: i64,
    labels: i64,
    tags: i64,
    takedowns: i64,
    handling_seconds: i64,
    handling_samples: i64,
    resolution_seconds: i64,
    resolution_samples: i64,
}
pub(super) async fn live(
    req: Request,
    db: &D1Database,
    admin: bool,
    actor: &str,
    origin: Option<&str>,
) -> Result<Response> {
    let reply =
        |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), origin);
    let invalid = || reply(json!({"error":"InvalidRequest"}), 400);
    let p: Vec<_> = req.url()?.query_pairs().into_owned().collect();
    let one = |k: &str| p.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let queue = match one("queueId") {
        Some(v) => match v.parse::<i32>() {
            Ok(n) if n == -1 || n > 0 => n,
            _ => return invalid(),
        },
        None => 0,
    };
    let moderator = one("moderatorDid").unwrap_or("");
    if !moderator.is_empty() && !admin {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if queue > 0 {
        let found=db.prepare("SELECT 1 ok FROM moderation_queues q WHERE q.id=?1 AND q.deleted_at IS NULL
   AND (?2=1 OR q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments a WHERE a.queue_id=q.id AND a.moderator_did=?3 AND a.end_at IS NULL))")
   .bind_refs([&D1Type::Integer(queue),&D1Type::Integer(i32::from(admin)),&D1Type::Text(actor)])?.first::<Value>(None).await?;
        if found.is_none() {
            return reply(json!({"error":"QueueNotFound"}), 400);
        }
    }
    let types = json!(
        p.iter()
            .filter(|(k, _)| k == "reportTypes")
            .map(|(_, v)| v)
            .collect::<Vec<_>>()
    )
    .to_string();
    let row = metrics_statement(db, queue, moderator, &types, "").await?;
    let Some(m) = row else { return invalid() };
    let mut stats = metrics_view(m);
    let now = db
        .prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now') t")
        .first::<String>(Some("t"))
        .await?;
    stats["lastUpdated"] = json!(now);
    reply(json!({"stats":stats}), 200)
}

const METRICS_SQL:&str="WITH filtered AS (
 SELECT r.*, (SELECT moderator_did FROM moderation_report_assignments a WHERE a.report_number=r.report_number AND a.end_at IS NULL) assigned
 FROM forum_reports r WHERE (?1=0 OR coalesce(r.queue_id,-1)=?1)
 AND (json_array_length(?3)=0 OR r.reason_type IN (SELECT value FROM json_each(?3)))
 ), scoped AS (SELECT * FROM filtered WHERE ?2='' OR assigned=?2),
 closures AS (
 SELECT a.report_number,a.created_at closed_at,r.created_at opened_at,
 (SELECT start_at FROM moderation_report_assignments x WHERE x.report_number=r.report_number AND x.start_at<=a.created_at ORDER BY x.id DESC LIMIT 1) assigned_at,
 CASE WHEN json_extract(a.meta_json,'$.resolution')='noAction' THEN '' ELSE
 (SELECT e.event_type FROM ozone_event_reports er JOIN ozone_moderation_events e ON e.id=er.event_id
 WHERE er.report_number=r.report_number AND e.state='applied' AND e.created_at<=a.created_at
 AND e.event_type IN ('modEventLabel','modEventTag','modEventTakedown') ORDER BY e.id DESC LIMIT 1) END outcome
 FROM ozone_report_activities a JOIN scoped r ON r.report_number=a.report_number
 WHERE a.kind='closeActivity' AND date(a.created_at)=coalesce(nullif(?4,''),date('now'))
 )
 SELECT (SELECT count(*) FROM scoped WHERE is_muted=0 AND date(created_at)<=coalesce(nullif(?4,''),date('now')) AND (CASE WHEN coalesce(nullif(?4,''),date('now'))=date('now') THEN status ELSE coalesce((SELECT e.status FROM moderation_report_events e WHERE e.report_number=scoped.report_number AND date(e.created_at)<=coalesce(nullif(?4,''),date('now')) ORDER BY e.created_at DESC,e.id DESC LIMIT 1),'open') END) NOT IN ('resolved','dismissed')) pending,
 (SELECT count(*) FROM scoped WHERE is_muted=0 AND date(created_at)=coalesce(nullif(?4,''),date('now'))) inbound,
 (SELECT count(*) FROM closures) closed,
 (SELECT count(*) FROM ozone_report_activities a JOIN scoped r ON r.report_number=a.report_number WHERE a.kind='escalationActivity' AND date(a.created_at)=coalesce(nullif(?4,''),date('now'))) escalated,
 (SELECT count(*) FROM closures WHERE outcome='modEventLabel') labels,
 (SELECT count(*) FROM closures WHERE outcome='modEventTag') tags,
 (SELECT count(*) FROM closures WHERE outcome='modEventTakedown') takedowns,
 (SELECT coalesce(sum(max(0,cast(round((julianday(closed_at)-julianday(assigned_at))*86400) as integer))),0) FROM closures WHERE assigned_at IS NOT NULL) handling_seconds,
 (SELECT count(*) FROM closures WHERE assigned_at IS NOT NULL) handling_samples,
 (SELECT coalesce(sum(max(0,cast(round((julianday(closed_at)-julianday(opened_at))*86400) as integer))),0) FROM closures) resolution_seconds,
 (SELECT count(*) FROM closures) resolution_samples";

async fn metrics_statement(
    db: &D1Database,
    queue: i32,
    moderator: &str,
    types: &str,
    day: &str,
) -> Result<Option<Metrics>> {
    db.prepare(METRICS_SQL)
        .bind_refs([
            &D1Type::Integer(queue),
            &D1Type::Text(moderator),
            &D1Type::Text(types),
            &D1Type::Text(day),
        ])?
        .first::<Metrics>(None)
        .await
}

fn metrics_view(m: Metrics) -> Value {
    let actioned = m.labels + m.tags + m.takedowns;
    let mut stats = json!({"pendingCount":m.pending,"inboundCount":m.inbound,"closedCount":m.closed,
 "escalatedCount":m.escalated,"actionedCount":actioned,"acknowledgedCount":m.closed-actioned,
 "labelActionCount":m.labels,"tagActionCount":m.tags,"takedownActionCount":m.takedowns,
 "ahtDurationSec":m.handling_seconds,"ahtSampleCount":m.handling_samples,
 "resolutionDurationSec":m.resolution_seconds,"resolutionSampleCount":m.resolution_samples});
    if m.closed > 0 {
        stats["actionRate"] = json!((100.0 * actioned as f64 / m.closed as f64).round() as i64);
    }
    if m.handling_samples > 0 {
        stats["avgHandlingTimeSec"] =
            json!((m.handling_seconds as f64 / m.handling_samples as f64).round() as i64);
    }
    if m.resolution_samples > 0 {
        stats["avgResolutionTimeSec"] =
            json!((m.resolution_seconds as f64 / m.resolution_samples as f64).round() as i64);
    }

    stats
}

pub(super) async fn historical(
    req: Request,
    db: &D1Database,
    admin: bool,
    actor: &str,
    origin: Option<&str>,
) -> Result<Response> {
    let reply =
        |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), origin);
    let invalid = || reply(json!({"error":"InvalidRequest"}), 400);
    let p: Vec<_> = req.url()?.query_pairs().into_owned().collect();
    let one = |k: &str| p.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let queue = match one("queueId") {
        Some(v) => match v.parse::<i32>() {
            Ok(n) if n == -1 || n > 0 => n,
            _ => return invalid(),
        },
        None => 0,
    };
    let moderator = one("moderatorDid").unwrap_or("");
    if !moderator.is_empty() && !admin {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if queue > 0 {
        let found=db.prepare("SELECT 1 ok FROM moderation_queues q WHERE q.id=?1 AND q.deleted_at IS NULL AND
  (?2=1 OR q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments a WHERE a.queue_id=q.id AND a.moderator_did=?3 AND a.end_at IS NULL))")
  .bind_refs([&D1Type::Integer(queue),&D1Type::Integer(i32::from(admin)),&D1Type::Text(actor)])?.first::<Value>(None).await?;
        if found.is_none() {
            return reply(json!({"error":"QueueNotFound"}), 400);
        }
    }
    let Some(limit) = one("limit")
        .map_or(Some(30), |v| v.parse::<i32>().ok())
        .filter(|v| (1..=100).contains(v))
    else {
        return invalid();
    };
    let start = one("startDate").unwrap_or("");
    let end = one("endDate").unwrap_or("");
    let cursor = one("cursor").unwrap_or("");
    let dates=db.prepare("WITH RECURSIVE days(day) AS (
 SELECT min(date(coalesce(nullif(?2,''),'now')),date(coalesce(nullif(?3,''),'now'),CASE WHEN ?3='' THEN '+0 days' ELSE '-1 day' END))
 UNION ALL SELECT date(day,'-1 day') FROM days WHERE day>coalesce(date(nullif(?1,'')),(SELECT min(date(created_at)) FROM forum_reports)) AND day>date('now','-100 years')
 ) SELECT day FROM days WHERE day IS NOT NULL AND day>=coalesce(date(nullif(?1,'')),(SELECT min(date(created_at)) FROM forum_reports))
 ORDER BY day DESC LIMIT ?4")
 .bind_refs([&D1Type::Text(start),&D1Type::Text(end),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
    if (!start.is_empty()
        && (start.len() > 32 || !start.as_bytes().get(4).is_some_and(|c| *c == b'-')))
        || (!end.is_empty()
            && (end.len() > 32 || !end.as_bytes().get(4).is_some_and(|c| *c == b'-')))
        || (!cursor.is_empty()
            && (cursor.len() != 10 || !cursor.as_bytes().get(4).is_some_and(|c| *c == b'-')))
    {
        return invalid();
    }
    let types = json!(
        p.iter()
            .filter(|(k, _)| k == "reportTypes")
            .map(|(_, v)| v)
            .collect::<Vec<_>>()
    )
    .to_string();
    let more = dates.len() > limit as usize;
    let now = db
        .prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now') t")
        .first::<String>(Some("t"))
        .await?;
    let day_keys = json!(
        dates
            .iter()
            .take(limit as usize)
            .map(|d| &d["day"])
            .collect::<Vec<_>>()
    )
    .to_string();
    let cached = db
        .prepare(
            "SELECT day,metrics_json,computed_at FROM ozone_report_stat_snapshots
      WHERE queue_id=?1 AND moderator=?2 AND types_json=?3 AND day<>date('now')
      AND day IN (SELECT value FROM json_each(?4))",
        )
        .bind_refs([
            &D1Type::Integer(queue),
            &D1Type::Text(moderator),
            &D1Type::Text(&types),
            &D1Type::Text(&day_keys),
        ])?
        .all()
        .await?
        .results::<Value>()?;
    let mut by_day = std::collections::BTreeMap::new();
    for row in cached {
        if let (Some(day), Some(raw)) = (row["day"].as_str(), row["metrics_json"].as_str())
            && let Ok(m) = serde_json::from_str::<Metrics>(raw)
        {
            let mut v = metrics_view(m);
            v["computedAt"] = row["computed_at"].clone();
            v["date"] = json!(day);
            by_day.insert(day.to_string(), v);
        }
    }
    let missing: Vec<_> = dates
        .iter()
        .take(limit as usize)
        .filter(|d| !by_day.contains_key(d["day"].as_str().unwrap_or("")))
        .collect();
    for chunk in missing.chunks(25) {
        let mut statements = Vec::new();
        for d in chunk {
            statements.push(db.prepare(METRICS_SQL).bind_refs([
                &D1Type::Integer(queue),
                &D1Type::Text(moderator),
                &D1Type::Text(&types),
                &D1Type::Text(d["day"].as_str().unwrap_or("")),
            ])?);
        }
        let results = db.batch(statements).await?;
        for (d, result) in chunk.iter().zip(results) {
            if let Some(m) = result.results::<Metrics>()?.into_iter().next() {
                let mut v = metrics_view(m);
                v["date"] = d["day"].clone();
                v["computedAt"] = json!(now);
                by_day.insert(d["day"].as_str().unwrap_or("").to_string(), v);
            }
        }
    }
    let stats: Vec<_> = dates
        .iter()
        .take(limit as usize)
        .filter_map(|d| by_day.remove(d["day"].as_str().unwrap_or("")))
        .collect();
    let mut out = json!({"stats":stats});
    if more && let Some(d) = dates.get(limit as usize - 1) {
        out["cursor"] = d["day"].clone();
    }
    reply(out, 200)
}

pub(super) async fn refresh(
    mut req: Request,
    db: &D1Database,
    origin: Option<&str>,
) -> Result<Response> {
    let reply =
        |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), origin);
    let invalid = || reply(json!({"error":"InvalidRequest"}), 400);
    let bytes = req.bytes().await?;
    if bytes.len() > 16384 {
        return invalid();
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return invalid();
    };
    let (Some(start), Some(end)) = (input["startDate"].as_str(), input["endDate"].as_str()) else {
        return invalid();
    };
    let range=db.prepare("SELECT date(?1) a,date(?2) b,cast(julianday(?2)-julianday(?1) as integer) span,date('now') today")
 .bind_refs([&D1Type::Text(start),&D1Type::Text(end)])?.first::<Value>(None).await?;
    let Some(range) = range else { return invalid() };
    let (Some(a), Some(b), Some(today), Some(span)) = (
        range["a"].as_str(),
        range["b"].as_str(),
        range["today"].as_str(),
        range["span"].as_i64(),
    ) else {
        return invalid();
    };
    if !(0..=119).contains(&span) || b > today {
        return invalid();
    }
    let requested: Vec<i32> = match input.get("queueIds") {
        None => vec![],
        Some(v) => match v.as_array().filter(|a| a.len() <= 100).and_then(|a| {
            a.iter()
                .map(|v| {
                    v.as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .filter(|n| *n == -1 || *n > 0)
                })
                .collect::<Option<Vec<_>>>()
        }) {
            Some(ids) => ids,
            None => return invalid(),
        },
    };
    let mut groups: Vec<(i32, String, String)> = Vec::new();
    if requested.is_empty() {
        groups.push((0, String::new(), "[]".into()));
        let queues = db
            .prepare("SELECT id FROM moderation_queues WHERE deleted_at IS NULL UNION SELECT -1")
            .all()
            .await?
            .results::<Value>()?;
        for q in queues {
            if let Some(id) = q["id"].as_i64().and_then(|n| i32::try_from(n).ok()) {
                groups.push((id, String::new(), "[]".into()));
            }
        }
        let types = db
            .prepare("SELECT DISTINCT reason_type FROM forum_reports")
            .all()
            .await?
            .results::<Value>()?;
        for t in types {
            if let Some(s) = t["reason_type"].as_str() {
                groups.push((0, String::new(), json!([s]).to_string()));
            }
        }
        let mods=db.prepare("SELECT DISTINCT moderator_did FROM moderation_report_assignments WHERE end_at IS NULL").all().await?.results::<Value>()?;
        for m in mods {
            if let Some(s) = m["moderator_did"].as_str() {
                groups.push((0, s.to_string(), "[]".into()));
            }
        }
    } else {
        for id in requested {
            groups.push((id, String::new(), "[]".into()));
        }
    }
    let days=db.prepare("WITH RECURSIVE d(day) AS (SELECT date(?1) UNION ALL SELECT date(day,'+1 day') FROM d WHERE day<date(?2)) SELECT day FROM d")
 .bind_refs([&D1Type::Text(a),&D1Type::Text(b)])?.all().await?.results::<Value>()?;
    // Each snapshot is independently replaced, so a failed refresh can safely be retried.
    let mut statements = Vec::new();
    for d in days {
        let day = d["day"].as_str().unwrap_or("");
        for (queue, moderator, types) in &groups {
            statements.push(db.prepare(format!("INSERT INTO ozone_report_stat_snapshots(day,queue_id,moderator,types_json,metrics_json)
     SELECT ?4,?1,?2,?3,json_object('pending',pending,'inbound',inbound,'closed',closed,'escalated',escalated,
     'labels',labels,'tags',tags,'takedowns',takedowns,'handling_seconds',handling_seconds,'handling_samples',handling_samples,
     'resolution_seconds',resolution_seconds,'resolution_samples',resolution_samples) FROM ({METRICS_SQL}) WHERE true
     ON CONFLICT(day,queue_id,moderator,types_json) DO UPDATE SET metrics_json=excluded.metrics_json,
     computed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')"))
    .bind_refs([&D1Type::Integer(*queue),&D1Type::Text(moderator),&D1Type::Text(types),&D1Type::Text(day)])?);
        }
    }
    // D1 batches are atomic and have a bounded number of statements.
    let mut batch = Vec::new();
    for statement in statements {
        batch.push(statement);
        if batch.len() == 25 {
            db.batch(std::mem::take(&mut batch)).await?;
        }
    }
    if !batch.is_empty() {
        db.batch(batch).await?;
    }
    reply(json!({}), 200)
}

pub(super) async fn details(
    req: Request,
    db: &D1Database,
    admin: bool,
    actor: &str,
    origin: Option<&str>,
) -> Result<Response> {
    let reply =
        |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), origin);
    let invalid = || reply(json!({"error":"InvalidRequest"}), 400);
    let params: Vec<_> = req.url()?.query_pairs().into_owned().collect();
    let one = |key: &str| {
        params
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let queue = match one("queueId") {
        Some(v) => match v.parse::<i32>() {
            Ok(n) if n == -1 || n > 0 => n,
            _ => return invalid(),
        },
        None => 0,
    };
    let moderator = one("moderatorDid").unwrap_or("");
    if !moderator.is_empty() && !admin {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if queue > 0 {
        let found = db.prepare("SELECT 1 ok FROM moderation_queues q WHERE q.id=?1 AND q.deleted_at IS NULL
          AND (?2=1 OR q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments a WHERE a.queue_id=q.id AND a.moderator_did=?3 AND a.end_at IS NULL))")
            .bind_refs([&D1Type::Integer(queue), &D1Type::Integer(i32::from(admin)), &D1Type::Text(actor)])?
            .first::<Value>(None).await?;
        if found.is_none() {
            return reply(json!({"error":"QueueNotFound"}), 400);
        }
    }
    let start = one("startDate").unwrap_or("now");
    let end = one("endDate").unwrap_or("now");
    let range = db.prepare("SELECT date(?1) a,date(?2) b, julianday(date(?2))-julianday(date(?1)) span,strftime('%Y-%m-%dT%H:%M:%fZ','now') computed")
        .bind_refs([&D1Type::Text(start), &D1Type::Text(end)])?.first::<Value>(None).await?;
    let Some(range) = range else { return invalid() };
    let (Some(a), Some(b), Some(span)) = (
        range["a"].as_str(),
        range["b"].as_str(),
        range["span"].as_f64(),
    ) else {
        return invalid();
    };
    if !(0.0..=119.0).contains(&span) {
        return invalid();
    }
    let types: Vec<_> = params
        .iter()
        .filter(|(k, _)| k == "reportTypes")
        .map(|(_, v)| v)
        .collect();
    if types.len() > 100 {
        return invalid();
    }
    let types = json!(types).to_string();
    let rows = db.prepare("SELECT reason_type reportType,count(*) inboundCount FROM forum_reports r
        WHERE is_muted=0 AND date(created_at) BETWEEN ?1 AND ?2
        AND (?3=1 OR queue_id IS NULL OR EXISTS(SELECT 1 FROM moderation_queues q WHERE q.id=r.queue_id AND q.deleted_at IS NULL AND
          (q.strict_access=0 OR EXISTS(SELECT 1 FROM moderation_queue_assignments a WHERE a.queue_id=q.id AND a.moderator_did=?6 AND a.end_at IS NULL))))
        AND (CASE WHEN ?4<>0 THEN coalesce(queue_id,-1)=?4 WHEN ?5<>'' THEN EXISTS(SELECT 1 FROM moderation_report_assignments a WHERE a.report_number=r.report_number AND a.end_at IS NULL AND a.moderator_did=?5)
          ELSE json_array_length(?7)=0 OR reason_type IN (SELECT value FROM json_each(?7)) END)
        GROUP BY reason_type ORDER BY inboundCount DESC,reason_type")
        .bind_refs([&D1Type::Text(a), &D1Type::Text(b), &D1Type::Integer(i32::from(admin)), &D1Type::Integer(queue),
          &D1Type::Text(moderator), &D1Type::Text(actor), &D1Type::Text(&types)])?.all().await?.results::<Value>()?;
    let total: i64 = rows.iter().filter_map(|r| r["inboundCount"].as_i64()).sum();
    reply(
        json!({"computedAt":range["computed"],"startDate":format!("{a}T00:00:00.000Z"),
        "endDate":format!("{b}T00:00:00.000Z"),"reportTypeBreakdown":{"totalCount":total,"stats":rows}}),
        200,
    )
}

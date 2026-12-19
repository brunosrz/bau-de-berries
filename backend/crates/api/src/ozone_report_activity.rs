//! Moderator-only report activity history and notes.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Database, D1Type, Request, Response, Result};

const SELECT: &str = "SELECT id,report_number,kind,actor_did,previous_status,internal_note,public_note,automated,meta_json,created_at FROM ozone_report_activities";
#[derive(Deserialize)]
struct Row {
    id: i64,
    report_number: i64,
    kind: String,
    actor_did: String,
    previous_status: Option<String>,
    internal_note: Option<String>,
    public_note: Option<String>,
    automated: i32,
    meta_json: Option<String>,
    created_at: String,
}
fn view(r: Row) -> Value {
    let mut activity = json!({"$type":format!("tools.ozone.report.defs#{}",r.kind)});
    if r.kind != "noteActivity"
        && let Some(s) = r.previous_status
    {
        activity["previousStatus"] = json!(s);
    }
    let mut out = json!({"id":r.id,"reportId":r.report_number,"activity":activity,"isAutomated":r.automated!=0,"createdBy":r.actor_did,"createdAt":r.created_at});
    if let Some(v) = r.internal_note {
        out["internalNote"] = json!(v);
    }
    if let Some(v) = r.public_note {
        out["publicNote"] = json!(v);
    }
    if let Some(v) = r
        .meta_json
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
    {
        out["meta"] = v;
    }
    out
}
pub(super) async fn handle(
    mut req: Request,
    db: &D1Database,
    method: &str,
    did: &str,
    actor: &str,
    origin: Option<&str>,
) -> Result<Response> {
    let reply = |v: Value, status| {
        super::api_cors_response(Response::from_json(&v)?.with_status(status), origin)
    };
    let err = |s: &str| reply(json!({"error":s}), 400);
    if method == "createActivity" {
        let bytes = req.bytes().await?;
        if bytes.len() > 32768 {
            return err("InvalidRequest");
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return err("InvalidRequest");
        };
        let id = v["reportId"]
            .as_i64()
            .filter(|n| *n > 0 && *n <= i32::MAX as i64);
        let event = v["eventId"]
            .as_i64()
            .filter(|n| *n > 0 && *n <= i32::MAX as i64);
        if id.is_some() == event.is_some() {
            return err("InvalidRequest");
        }
        let kind = v["activity"]["$type"]
            .as_str()
            .unwrap_or("")
            .strip_prefix("tools.ozone.report.defs#")
            .unwrap_or("");
        if !matches!(
            kind,
            "noteActivity" | "closeActivity" | "reopenActivity" | "escalationActivity"
        ) {
            return err("InvalidRequest");
        }
        for k in ["internalNote", "publicNote"] {
            if v.get(k)
                .is_some_and(|x| x.as_str().is_none_or(|s| s.len() > 20000))
            {
                return err("InvalidRequest");
            }
        }
        let row=db.prepare("SELECT r.report_number,CASE WHEN r.status IN ('resolved','dismissed') THEN 'closed'
   WHEN r.status='reviewing' THEN 'assigned' WHEN r.is_escalated=1 THEN 'escalated'
   WHEN r.queue_id IS NOT NULL THEN 'queued' ELSE 'open' END status FROM forum_reports r
   WHERE (?1>0 AND r.report_number=?1) OR (?2>0 AND EXISTS(SELECT 1 FROM moderation_report_events e WHERE e.id=?2 AND e.report_number=r.report_number AND e.kind='created'))")
   .bind_refs([&D1Type::Integer(id.unwrap_or(0) as i32),&D1Type::Integer(event.unwrap_or(0) as i32)])?.first::<Value>(None).await?;
        let Some(row) = row else {
            return err("ReportNotFound");
        };
        let number = row["report_number"].as_i64().unwrap_or(0) as i32;
        let state = row["status"].as_str().unwrap_or("");
        if (kind == "closeActivity" && state == "closed")
            || (kind == "escalationActivity" && state == "escalated")
            || (kind == "reopenActivity" && state != "closed")
        {
            return err("AlreadyInTargetState");
        }
        if state == "closed" && !matches!(kind, "reopenActivity" | "noteActivity") {
            return err("InvalidStateTransition");
        }
        let status = match kind {
            "closeActivity" => "resolved",
            "reopenActivity" => "open",
            _ => "",
        };
        let meta = v.get("meta").map(Value::to_string).unwrap_or_default();
        // The status condition prevents concurrent transitions from overwriting each other.
        let key = uuid::Uuid::new_v4().to_string();
        let result=db.batch(vec![
    db.prepare("INSERT INTO ozone_report_activities(report_number,kind,actor_did,previous_status,internal_note,public_note,automated,meta_json,request_key)
     SELECT ?1,?2,?3,?4,nullif(?5,''),nullif(?6,''),?7,nullif(?8,''),?9 WHERE EXISTS(
     SELECT 1 FROM forum_reports r WHERE r.report_number=?1 AND
     (CASE WHEN r.status IN ('resolved','dismissed') THEN 'closed' WHEN r.status='reviewing' THEN 'assigned'
     WHEN r.is_escalated=1 THEN 'escalated' WHEN r.queue_id IS NOT NULL THEN 'queued' ELSE 'open' END)=?4) RETURNING id")
      .bind_refs([&D1Type::Integer(number),&D1Type::Text(kind),&D1Type::Text(did),&D1Type::Text(state),
      &D1Type::Text(v["internalNote"].as_str().unwrap_or("")),&D1Type::Text(v["publicNote"].as_str().unwrap_or("")),
      &D1Type::Integer(i32::from(v["isAutomated"]==true)),&D1Type::Text(&meta),&D1Type::Text(&key)])?,
    db.prepare("INSERT INTO ozone_activity_write_guard(report_number) SELECT report_number FROM ozone_report_activities WHERE request_key=?1")
      .bind_refs([&D1Type::Text(&key)])?,
    db.prepare("UPDATE forum_reports SET status=CASE WHEN ?2='' THEN status ELSE ?2 END,
      is_escalated=CASE WHEN ?3='escalationActivity' THEN 1 WHEN ?2<>'' THEN 0 ELSE is_escalated END,
      reviewed_by=?4,reviewed_at=CURRENT_TIMESTAMP WHERE report_number=?1 AND ?3<>'noteActivity'
      AND EXISTS(SELECT 1 FROM ozone_report_activities WHERE request_key=?5 AND report_number=?1)")
      .bind_refs([&D1Type::Integer(number),&D1Type::Text(status),&D1Type::Text(kind),&D1Type::Text(actor),&D1Type::Text(&key)])?,
    db.prepare("DELETE FROM ozone_activity_write_guard WHERE report_number IN (SELECT report_number FROM ozone_report_activities WHERE request_key=?1)")
      .bind_refs([&D1Type::Text(&key)])?
  ]).await?;
        let Some(id) = result[0]
            .results::<Value>()?
            .first()
            .and_then(|r| r["id"].as_i64())
        else {
            return err("InvalidStateTransition");
        };
        let row = db
            .prepare(format!("{SELECT} WHERE id=?1"))
            .bind_refs([&D1Type::Text(&id.to_string())])?
            .first::<Row>(None)
            .await?;
        return match row {
            Some(r) => reply(json!({"activity":view(r)}), 200),
            None => err("ReportNotFound"),
        };
    }
    let p: Vec<_> = req.url()?.query_pairs().into_owned().collect();
    let one = |k: &str| p.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let Some(limit) = one("limit")
        .map_or(Some(50), |s| s.parse::<i32>().ok())
        .filter(|n| (1..=100).contains(n))
    else {
        return err("InvalidRequest");
    };
    let direction = one("sortDirection").unwrap_or("desc");
    if !matches!(direction, "asc" | "desc") {
        return err("InvalidRequest");
    }
    let asc = direction == "asc";
    let cursor = match one("cursor") {
        None => None,
        Some(s) => match s
            .split_once("::")
            .and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))
        {
            Some((ms, id)) if ms >= 0 && id > 0 => Some((ms, id)),
            _ => return err("InvalidRequest"),
        },
    };
    let report = one("reportId")
        .map_or(Some(0), |s| s.parse::<i32>().ok())
        .filter(|n| *n >= 0);
    let Some(report) = report else {
        return err("InvalidRequest");
    };
    if method == "listActivities" && report == 0 {
        return err("InvalidRequest");
    }
    let types = json!(
        p.iter()
            .filter(|(k, _)| k == "activityTypes")
            .map(|(_, v)| v)
            .collect::<Vec<_>>()
    )
    .to_string();
    let (ms, id) = cursor.unwrap_or((0, 0));
    let (dir, op) = if asc && method == "queryActivities" {
        ("ASC", ">")
    } else {
        ("DESC", "<")
    };
    let time = "cast(round((julianday(created_at)-2440587.5)*86400000) as integer)";
    let sql = format!(
        "{SELECT} WHERE (?1=0 OR report_number=?1)
      AND (json_array_length(?2)=0 OR kind IN (SELECT value FROM json_each(?2)))
      AND (?3='' OR julianday(created_at)>=julianday(?3))
      AND (?4='' OR julianday(created_at)<=julianday(?4))
      AND (?5=0 OR ({time},id){op}(cast(?6 as integer),cast(?7 as integer)))
      ORDER BY {time} {dir},id {dir} LIMIT ?8"
    );
    let rows = db
        .prepare(&sql)
        .bind_refs([
            &D1Type::Integer(report),
            &D1Type::Text(&types),
            &D1Type::Text(one("createdAfter").unwrap_or("")),
            &D1Type::Text(one("createdBefore").unwrap_or("")),
            &D1Type::Integer(i32::from(cursor.is_some())),
            &D1Type::Text(&ms.to_string()),
            &D1Type::Text(&id.to_string()),
            &D1Type::Integer(limit + 1),
        ])?
        .all()
        .await?
        .results::<Row>()?;
    let more = rows.len() > limit as usize;
    let next = rows
        .iter()
        .take(limit as usize)
        .next_back()
        .map(|r| (r.id, r.created_at.clone()));
    let mut out =
        json!({"activities":rows.into_iter().take(limit as usize).map(view).collect::<Vec<_>>()});
    if more && let Some((id, at)) = next {
        let stamp = db
            .prepare("SELECT cast(round((julianday(?1)-2440587.5)*86400000) as integer) ms")
            .bind_refs([&D1Type::Text(&at)])?
            .first::<i64>(Some("ms"))
            .await?
            .unwrap_or(0);
        out["cursor"] = json!(format!("{stamp}::{id}"));
    }
    reply(out, 200)
}

pub(super) async fn views_by_ids(db: &D1Database, ids: &str) -> Result<Vec<Value>> {
    let rows = db
        .prepare(format!(
            "{SELECT} WHERE id IN (SELECT value FROM json_each(?1))"
        ))
        .bind_refs([&D1Type::Text(ids)])?
        .all()
        .await?
        .results::<Row>()?;
    Ok(rows.into_iter().map(view).collect())
}

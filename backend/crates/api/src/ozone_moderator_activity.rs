//! Chronological moderator activity across moderation events and report notes.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use worker::{D1Database, D1Type, Request, Response, Result};

pub(super) async fn handle(
    req: Request,
    db: &D1Database,
    origin: Option<&str>,
) -> Result<Response> {
    let reply =
        |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), origin);
    let invalid = || reply(json!({"error":"InvalidRequest"}), 400);
    let p: Vec<_> = req.url()?.query_pairs().into_owned().collect();
    let one = |k: &str| {
        p.iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };
    let (did, after, before) = (one("moderator"), one("createdAfter"), one("createdBefore"));
    if !did.starts_with("did:") || after.is_empty() || before.is_empty() {
        return invalid();
    }
    let dates = db
        .prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1) a,strftime('%Y-%m-%dT%H:%M:%fZ',?2) b")
        .bind_refs([&D1Type::Text(after), &D1Type::Text(before)])?
        .first::<Value>(None)
        .await?;
    let Some(dates) = dates else { return invalid() };
    let (Some(a), Some(b)) = (dates["a"].as_str(), dates["b"].as_str()) else {
        return invalid();
    };
    if a >= b {
        return invalid();
    }
    let Some(limit) = (if one("limit").is_empty() {
        Some(50)
    } else {
        one("limit").parse::<i32>().ok()
    })
    .filter(|v| (1..=100).contains(v)) else {
        return invalid();
    };
    let cursor = if one("cursor").is_empty() {
        None
    } else {
        if one("cursor").len() > 512 {
            return invalid();
        }
        let Some(k) = URL_SAFE_NO_PAD
            .decode(one("cursor"))
            .ok()
            .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
        else {
            return invalid();
        };
        if !matches!(k["source"].as_str(), Some("event" | "activity"))
            || k["id"].as_i64().is_none_or(|n| n < 1)
            || k["createdAt"].as_str().is_none_or(|s| s.len() != 24)
        {
            return invalid();
        }
        Some(k)
    };
    let types = json!(
        p.iter()
            .filter(|(k, _)| k == "types")
            .map(|(_, v)| v)
            .collect::<Vec<_>>()
    )
    .to_string();
    let cursor_json = cursor.unwrap_or(Value::Null).to_string();
    let keys=db.prepare("WITH candidates AS (
 SELECT id,'event' source,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) created_at,
 'tools.ozone.moderation.defs#' || event_type type,subject_key subject
 FROM ozone_moderation_events WHERE created_by=?1 AND state='applied'
 AND coalesce(json_extract(tool_json,'$.meta.isAutomated'),0)=0
 UNION ALL
 SELECT a.id,'activity',strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at),a.kind,
 coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))
 FROM ozone_report_activities a JOIN forum_reports r ON r.report_number=a.report_number
 WHERE a.actor_did=?1 AND a.automated=0)
 SELECT * FROM candidates WHERE created_at>=?2 AND created_at<?3
 AND (json_array_length(?4)=0 OR type IN (SELECT value FROM json_each(?4)))
 AND (json_extract(?5,'$.id') IS NULL OR (created_at,source,id)<(json_extract(?5,'$.createdAt'),json_extract(?5,'$.source'),json_extract(?5,'$.id')))
 ORDER BY created_at DESC,source DESC,id DESC LIMIT ?6")
 .bind_refs([&D1Type::Text(did),&D1Type::Text(a),&D1Type::Text(b),&D1Type::Text(&types),&D1Type::Text(&cursor_json),&D1Type::Integer(limit+1)])?
 .all().await?.results::<Value>()?;
    let more = keys.len() > limit as usize;
    let page: Vec<_> = keys.into_iter().take(limit as usize).collect();
    let ids = |source: &str| {
        json!(
            page.iter()
                .filter(|k| k["source"] == source)
                .map(|k| k["id"].clone())
                .collect::<Vec<_>>()
        )
        .to_string()
    };
    let events = super::ozone_events::views_by_ids(db, &ids("event")).await?;
    let activities = super::ozone_report_activity::views_by_ids(db, &ids("activity")).await?;
    let mut rows = Vec::new();
    for k in &page {
        let source = k["source"].as_str().unwrap_or("");
        let list = if source == "event" {
            &events
        } else {
            &activities
        };
        if let Some(v) = list.iter().find(|v| v["id"] == k["id"]) {
            let mut row = json!({"source":source,"id":k["id"],"createdAt":k["created_at"],"createdBy":did,"type":k["type"]});
            if !k["subject"].is_null() {
                row["subject"] = k["subject"].clone();
            }
            row[if source == "event" {
                "event"
            } else {
                "activity"
            }] = v.clone();
            if source == "activity" {
                row["reportId"] = v["reportId"].clone();
            }
            rows.push(row);
        }
    }
    let mut out = json!({"rows":rows});
    if more && let Some(k) = page.last() {
        out["cursor"] = json!(URL_SAFE_NO_PAD.encode(
            json!({"id":k["id"],"source":k["source"],"createdAt":k["created_at"]}).to_string()
        ));
    }
    reply(out, 200)
}

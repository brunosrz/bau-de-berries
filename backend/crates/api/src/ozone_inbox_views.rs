//! Private, owner-scoped views of the shared moderation histories.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Database, D1Type, Env, Result};

const SRC: &str = "did:web:api.baudeberries.com";
const EPOCH: &str = "1970-01-01T00:00:00.000Z";
#[derive(Deserialize)]
struct Report {
    id: i64,
    reason_type: String,
    reason: Option<String>,
    subject_json: String,
    status: String,
    created_at: String,
    updated_at: String,
    is_read: i32,
}
const REPORTS:&str="SELECT r.report_number id,r.reason_type,r.reason,r.subject_json,r.status,
 strftime('%Y-%m-%dT%H:%M:%fZ',r.created_at) created_at,
 strftime('%Y-%m-%dT%H:%M:%fZ',coalesce(r.reviewed_at,r.created_at)) updated_at,
 CASE WHEN strftime('%Y-%m-%dT%H:%M:%fZ',coalesce(r.reviewed_at,r.created_at))<=coalesce(s.seen_at,?2)
 THEN 1 ELSE 0 END is_read
 FROM forum_reports r LEFT JOIN ozone_inbox_seen s ON s.account_id=r.reporter_account_id AND s.section='reports'
 WHERE r.reporter_account_id=?1 AND r.subject_json IS NOT NULL";
fn subject(raw: &str) -> Option<Value> {
    let mut v: Value = serde_json::from_str(raw).ok()?;
    if v.get("uri").is_some() && v.get("cid").is_some() {
        v["$type"] = json!("com.atproto.repo.strongRef");
    } else if v.get("did").is_some() {
        v["$type"] = json!("com.atproto.admin.defs#repoRef");
    } else {
        return None;
    }
    Some(v)
}
fn report(r: Report) -> Option<Value> {
    let mut v = json!({"src":SRC,"id":r.id,"reasonType":r.reason_type,"subject":subject(&r.subject_json)?,
  "status":if matches!(r.status.as_str(),"resolved"|"dismissed") {"resolved"} else {"pending"},
  "createdAt":r.created_at,"updatedAt":r.updated_at,"isRead":r.is_read!=0});
    if let Some(reason) = r.reason {
        v["reason"] = json!(reason);
    }
    Some(v)
}
#[derive(Deserialize)]
struct SubjectRow {
    subject_json: String,
    created_at: String,
    updated_at: String,
    action_count: i64,
    latest_id: i64,
    latest_type: String,
    latest_json: String,
    latest_at: String,
    takedown: Option<i32>,
    deactivated: Option<i32>,
    seen_at: Option<String>,
    labels: String,
    appeal_json: Option<String>,
    appeal_until: Option<String>,
    appeal_open: i32,
    appeal_available: i32,
}
const PUBLIC: &str =
    "'modEventTakedown','modEventReverseTakedown','modEventLabel','modEventResolveAppeal'";
const SUBJECTS:&str="SELECT i.subject_json,i.subject_key,
 strftime('%Y-%m-%dT%H:%M:%fZ',min(e.created_at)) created_at,
 strftime('%Y-%m-%dT%H:%M:%fZ',max(e.created_at)) updated_at,
 count(*) action_count, max(e.id) latest_id,
 (SELECT event_type FROM ozone_moderation_events x WHERE x.subject_key=i.subject_key AND x.state='applied'
 AND x.event_type IN ('modEventTakedown','modEventReverseTakedown','modEventLabel','modEventResolveAppeal') ORDER BY x.id DESC LIMIT 1) latest_type,
 (SELECT event_json FROM ozone_moderation_events x WHERE x.subject_key=i.subject_key AND x.state='applied'
 AND x.event_type IN ('modEventTakedown','modEventReverseTakedown','modEventLabel','modEventResolveAppeal') ORDER BY x.id DESC LIMIT 1) latest_json,
 strftime('%Y-%m-%dT%H:%M:%fZ',max(e.created_at)) latest_at,
 s.takedown,s.deactivated,seen.seen_at,
 (SELECT json_group_array(val) FROM atproto_label_events l WHERE l.uri=i.subject_key
 AND l.seq=(SELECT max(x.seq) FROM atproto_label_events x WHERE x.uri=l.uri AND x.val=l.val)
 AND coalesce(json_extract(l.label_json,'$.neg'),0)=0
 AND (json_extract(l.label_json,'$.exp') IS NULL OR julianday(json_extract(l.label_json,'$.exp'))>julianday('now'))) labels,
 (SELECT json_object('state',CASE WHEN r.status IN ('resolved','dismissed') THEN 'resolved' ELSE 'pending' END,
 'appealedAt',strftime('%Y-%m-%dT%H:%M:%fZ',r.created_at),
 'resolvedAt',CASE WHEN r.status IN ('resolved','dismissed') THEN strftime('%Y-%m-%dT%H:%M:%fZ',r.reviewed_at) END,
 'appealedAction',CASE WHEN ae.event_type='modEventLabel' THEN 'label' ELSE 'takedown' END)
 FROM forum_reports r LEFT JOIN ozone_moderation_events ae ON ae.id=r.appealed_event_id
 WHERE r.reason_type='com.atproto.moderation.defs#reasonAppeal'
 AND coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key
 ORDER BY r.report_number DESC LIMIT 1) appeal_json,
 (SELECT strftime('%Y-%m-%dT%H:%M:%fZ',x.created_at,'+6 months','floor') FROM ozone_moderation_events x
 WHERE x.subject_key=i.subject_key AND x.state='applied' AND
 (x.event_type='modEventTakedown' OR (x.event_type='modEventLabel' AND coalesce(json_array_length(x.event_json,'$.createLabelVals'),0)>0))
 ORDER BY x.id DESC LIMIT 1) appeal_until,
 coalesce((SELECT julianday(x.created_at,'+6 months','floor')>julianday('now') FROM ozone_moderation_events x
 WHERE x.subject_key=i.subject_key AND x.state='applied' AND
 (x.event_type='modEventTakedown' OR (x.event_type='modEventLabel' AND coalesce(json_array_length(x.event_json,'$.createLabelVals'),0)>0))
 ORDER BY x.id DESC LIMIT 1),0) appeal_open,
 coalesce((SELECT NOT EXISTS(SELECT 1 FROM forum_reports r WHERE r.reason_type='com.atproto.moderation.defs#reasonAppeal'
 AND coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key
 AND (r.status IN ('open','reviewing') OR coalesce(r.reviewed_at,r.created_at)>=x.created_at))
 FROM ozone_moderation_events x WHERE x.subject_key=i.subject_key AND x.state='applied' AND
 (x.event_type='modEventTakedown' OR (x.event_type='modEventLabel' AND coalesce(json_array_length(x.event_json,'$.createLabelVals'),0)>0))
 ORDER BY x.id DESC LIMIT 1),0) appeal_available
 FROM ozone_subject_index i JOIN ozone_moderation_events e ON e.subject_key=i.subject_key AND e.state='applied'
 LEFT JOIN atproto_subject_status s ON s.subject_key=i.subject_key
 LEFT JOIN ozone_inbox_seen seen ON seen.account_id=?1 AND seen.section='subjects'
 WHERE (i.subject_key=?2 OR substr(i.subject_key,1,length(?2)+6)='at://' || ?2 || '/')
 AND e.event_type IN ('modEventTakedown','modEventReverseTakedown','modEventLabel','modEventResolveAppeal')";
fn action(id: i64, typ: &str, raw: &str, at: &str) -> Value {
    let data: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let kind = match typ {
        "modEventTakedown" => "takedown",
        "modEventReverseTakedown" => "takedownReversed",
        "modEventLabel"
            if data["createLabelVals"]
                .as_array()
                .is_some_and(|a| !a.is_empty()) =>
        {
            "labelApplied"
        }
        "modEventLabel" => "labelRemoved",
        _ => "appealResolved",
    };
    let mut v = json!({"id":id,"type":kind,"createdAt":at});
    if typ == "modEventLabel" {
        v["scope"] = json!("labelOnly");
        v["labels"] = if kind == "labelApplied" {
            data["createLabelVals"].clone()
        } else {
            data["negateLabelVals"].clone()
        };
    }
    v
}
fn subject_view(r: SubjectRow) -> Option<Value> {
    let state = if r.deactivated == Some(1) {
        "suspended"
    } else if r.takedown == Some(1) {
        "takendown"
    } else if serde_json::from_str::<Vec<String>>(&r.labels).is_ok_and(|v| !v.is_empty()) {
        "labeled"
    } else {
        "none"
    };
    let mut out = json!({"src":SRC,"subject":subject(&r.subject_json)?,"enforcement":{"state":state},
   "isRead":r.seen_at.as_deref().unwrap_or(EPOCH)>=r.updated_at.as_str(),
   "createdAt":r.created_at,"updatedAt":r.updated_at,"actionCount":r.action_count,
   "latestAction":action(r.latest_id,&r.latest_type,&r.latest_json,&r.latest_at)});
    let mut appeal = r.appeal_json.as_deref().and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or_else(|| json!({"state":if r.appeal_until.is_some() && r.appeal_open==0 {"expired"} else {"none"}}));
    if let Some(obj) = appeal.as_object_mut() {
        obj.retain(|_, v| !v.is_null());
    }
    if let Some(until) = r.appeal_until {
        appeal["appealableUntil"] = json!(until);
    }
    out["appeal"] = appeal;
    out["availableActions"] = if r.appeal_open != 0 && r.appeal_available != 0 {
        json!(["appeal"])
    } else {
        json!([])
    };
    if state == "labeled" {
        out["enforcement"]["labels"] = serde_json::from_str(&r.labels).unwrap_or(json!([]));
        out["enforcement"]["scope"] = json!("labelOnly");
    }
    Some(out)
}
pub(super) async fn handle(
    db: &D1Database,
    env: &Env,
    account: &str,
    method: &str,
    p: &[(String, String)],
) -> Result<(Value, u16)> {
    let invalid = || (json!({"error":"InvalidRequest"}), 400);
    let one = |k: &str| {
        p.iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };
    if method == "getAccountStatus" {
        let row=db.prepare("SELECT a.atproto_did,a.status,s.takedown,s.deactivated,
          strftime('%Y-%m-%dT%H:%M:%fZ',s.updated_at) updated_at,
          (SELECT coalesce(sum(json_extract(e.event_json,'$.strikeCount')),0) FROM ozone_moderation_events e
           WHERE e.state='applied' AND (e.subject_key=a.atproto_did OR substr(e.subject_key,1,length(a.atproto_did)+6)='at://' || a.atproto_did || '/')
           AND json_extract(e.event_json,'$.strikeCount')>0
           AND (json_extract(e.event_json,'$.strikeExpiresAt') IS NULL OR julianday(json_extract(e.event_json,'$.strikeExpiresAt'))>julianday('now'))) strikes,
          (SELECT strftime('%Y-%m-%dT%H:%M:%fZ',max(e.created_at)) FROM ozone_moderation_events e
           WHERE e.state='applied' AND (e.subject_key=a.atproto_did OR substr(e.subject_key,1,length(a.atproto_did)+6)='at://' || a.atproto_did || '/')
           AND json_extract(e.event_json,'$.strikeCount')>0) last_strike,
          (SELECT max(muted_until) FROM ozone_subject_state WHERE subject_key=a.atproto_did AND muted_until>CURRENT_TIMESTAMP) muted_until,
          (SELECT max(reporter_muted_until) FROM ozone_subject_state WHERE subject_key=a.atproto_did AND reporter_muted_until>CURRENT_TIMESTAMP) reporter_muted_until
          FROM forum_accounts a LEFT JOIN atproto_subject_status s ON s.subject_key=a.atproto_did WHERE a.id=?1")
          .bind_refs([&D1Type::Text(account)])?.first::<Value>(None).await?;
        let Some(row) = row else {
            return Ok((json!({"error":"NotFound"}), 404));
        };
        // Match Ozone's configurable second and third strike tiers. Empty configuration disables tiers.
        let config = env
            .var("OZONE_STRIKE_SUSPENSION_CONFIG")
            .ok()
            .map(|v| v.to_string())
            .unwrap_or_default();
        let mut tiers: Vec<i64> = config
            .split(',')
            .filter_map(|p| p.split_once(':')?.0.trim().parse::<i64>().ok())
            .filter(|n| *n > 0)
            .collect();
        tiers.sort_unstable();
        tiers.dedup();
        let strikes = row["strikes"].as_i64().unwrap_or(0);
        let enforced =
            row["deactivated"] == 1 || row["status"] == "suspended" || row["takedown"] == 1;
        let restricted = !row["muted_until"].is_null() || !row["reporter_muted_until"].is_null();
        let standing = if enforced || tiers.get(2).is_some_and(|n| strikes >= *n) {
            "atRisk"
        } else if restricted || tiers.get(1).is_some_and(|n| strikes >= *n) {
            "warning"
        } else {
            "good"
        };
        let state = if row["deactivated"] == 1 || row["status"] == "suspended" {
            "suspended"
        } else if row["takedown"] == 1 {
            "takendown"
        } else {
            "none"
        };
        let updated = [row["updated_at"].as_str(), row["last_strike"].as_str()]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or(EPOCH);
        return Ok((
            json!({"src":SRC,"standing":standing,"hasActiveStrikes":strikes>0,
          "enforcement":{"state":state},"updatedAt":updated}),
            200,
        ));
    }
    if matches!(method, "listActionedSubjects" | "getActionedSubject") {
        let did = db
            .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
            .bind_refs([&D1Type::Text(account)])?
            .first::<String>(Some("atproto_did"))
            .await?;
        let Some(did) = did else {
            return Ok((json!({"error":"NotFound"}), 404));
        };
        if method == "getActionedSubject" {
            let key = one("subject");
            let owned = key == did || key.strip_prefix(&format!("at://{did}/")).is_some();
            if !owned {
                return Ok((json!({"error":"NotFound"}), 400));
            }
            let sql = format!("{SUBJECTS} AND i.subject_key=?3 GROUP BY i.subject_key");
            let row = db
                .prepare(&sql)
                .bind_refs([
                    &D1Type::Text(account),
                    &D1Type::Text(&did),
                    &D1Type::Text(key),
                ])?
                .first::<SubjectRow>(None)
                .await?;
            let Some(mut out) = row.and_then(subject_view) else {
                return Ok((json!({"error":"NotFound"}), 400));
            };
            let limit = if one("limit").is_empty() {
                Some(50)
            } else {
                one("limit").parse::<i32>().ok()
            };
            let before = if one("cursor").is_empty() {
                Some(i64::MAX)
            } else {
                one("cursor").parse::<i64>().ok()
            };
            let (Some(limit), Some(before)) = (limit, before) else {
                return Ok(invalid());
            };
            if !(1..=100).contains(&limit) || before < 1 {
                return Ok(invalid());
            }
            #[derive(Deserialize)]
            struct A {
                id: i64,
                event_type: String,
                event_json: String,
                created_at: String,
            }
            let sql = format!(
                "SELECT id,event_type,event_json,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) created_at FROM ozone_moderation_events WHERE subject_key=?1 AND state='applied' AND event_type IN ({PUBLIC}) AND id<?2 ORDER BY id DESC LIMIT ?3"
            );
            let rows = db
                .prepare(&sql)
                .bind_refs([
                    &D1Type::Text(key),
                    &D1Type::Text(&before.to_string()),
                    &D1Type::Integer(limit + 1),
                ])?
                .all()
                .await?
                .results::<A>()?;
            let more = rows.len() > limit as usize;
            let actions: Vec<_> = rows
                .into_iter()
                .take(limit as usize)
                .map(|a| action(a.id, &a.event_type, &a.event_json, &a.created_at))
                .collect();
            out.as_object_mut().unwrap().remove("latestAction");
            out["actions"] = json!(actions);
            if more {
                out["cursor"] = json!(
                    out["actions"]
                        .as_array()
                        .and_then(|a| a.last())
                        .and_then(|v| v["id"].as_i64())
                        .unwrap_or(0)
                        .to_string()
                );
            }
            return Ok((out, 200));
        }
        let limit = if one("limit").is_empty() {
            Some(50)
        } else {
            one("limit").parse::<i32>().ok()
        };
        let offset = if one("cursor").is_empty() {
            Some(0)
        } else {
            one("cursor").parse::<i32>().ok()
        };
        let (Some(limit), Some(offset)) = (limit, offset) else {
            return Ok(invalid());
        };
        if !(1..=100).contains(&limit)
            || !(0..=1000000).contains(&offset)
            || !matches!(
                one("filter"),
                "" | "all" | "pending" | "resolved" | "unread"
            )
            || !matches!(one("sortField"), "" | "createdAt" | "updatedAt")
            || !matches!(one("sortDirection"), "" | "asc" | "desc")
        {
            return Ok(invalid());
        }
        let order = if one("sortField") == "createdAt" {
            "min(e.created_at)"
        } else {
            "max(e.created_at)"
        };
        let dir = if one("sortDirection") == "asc" {
            "ASC"
        } else {
            "DESC"
        };
        let sql=format!("{SUBJECTS} GROUP BY i.subject_key HAVING
        (?3 IN ('','all') OR (?3='unread' AND strftime('%Y-%m-%dT%H:%M:%fZ',max(e.created_at))>coalesce(seen.seen_at,?4))
         OR (?3='pending' AND EXISTS(SELECT 1 FROM forum_reports r WHERE r.subject_json IS NOT NULL AND coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.reason_type='com.atproto.moderation.defs#reasonAppeal' AND r.status IN ('open','reviewing')))
         OR (?3='resolved' AND EXISTS(SELECT 1 FROM forum_reports r WHERE r.subject_json IS NOT NULL AND coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.reason_type='com.atproto.moderation.defs#reasonAppeal' AND r.status IN ('resolved','dismissed'))))
        ORDER BY {order} {dir},i.subject_key {dir} LIMIT ?5 OFFSET ?6");
        let rows = db
            .prepare(&sql)
            .bind_refs([
                &D1Type::Text(account),
                &D1Type::Text(&did),
                &D1Type::Text(one("filter")),
                &D1Type::Text(EPOCH),
                &D1Type::Integer(limit + 1),
                &D1Type::Integer(offset),
            ])?
            .all()
            .await?
            .results::<SubjectRow>()?;
        let more = rows.len() > limit as usize;
        let mut out = json!({"subjects":rows.into_iter().take(limit as usize).filter_map(subject_view).collect::<Vec<_>>()});
        if more {
            out["cursor"] = json!((offset + limit).to_string());
        }
        return Ok((out, 200));
    }
    if method == "getReport" {
        let Some(id) = one("id").parse::<i32>().ok().filter(|i| *i > 0) else {
            return Ok(invalid());
        };
        let row = db
            .prepare(&format!("{REPORTS} AND r.report_number=?3"))
            .bind_refs([
                &D1Type::Text(account),
                &D1Type::Text(EPOCH),
                &D1Type::Integer(id),
            ])?
            .first::<Report>(None)
            .await?;
        let Some(r) = row.and_then(report) else {
            return Ok((json!({"error":"NotFound"}), 400));
        };
        let mut out = json!({"report":r});
        if out["report"]["status"] == "resolved" {
            out["resolution"] = json!({"outcome":"other","resolvedAt":out["report"]["updatedAt"]});
        }
        return Ok((out, 200));
    }
    let limit = if one("limit").is_empty() {
        Some(50)
    } else {
        one("limit").parse::<i32>().ok()
    };
    let offset = if one("cursor").is_empty() {
        Some(0)
    } else {
        one("cursor").parse::<i32>().ok()
    };
    let (Some(limit), Some(offset)) = (limit, offset) else {
        return Ok(invalid());
    };
    let filter = one("filter");
    if !(1..=100).contains(&limit)
        || !(0..=1000000).contains(&offset)
        || !matches!(filter, "" | "all" | "pending" | "resolved" | "unread")
        || !matches!(one("sortField"), "" | "createdAt" | "updatedAt")
        || !matches!(one("sortDirection"), "" | "asc" | "desc")
    {
        return Ok(invalid());
    }
    let order = if one("sortField") == "createdAt" {
        "r.created_at"
    } else {
        "coalesce(r.reviewed_at,r.created_at)"
    };
    let dir = if one("sortDirection") == "asc" {
        "ASC"
    } else {
        "DESC"
    };
    let sql = format!(
        "{REPORTS} AND (?3 IN ('','all') OR (?3='pending' AND r.status IN ('open','reviewing')) OR
 (?3='resolved' AND r.status IN ('resolved','dismissed')) OR (?3='unread' AND
 strftime('%Y-%m-%dT%H:%M:%fZ',coalesce(r.reviewed_at,r.created_at))>coalesce(s.seen_at,?2)))
 ORDER BY {order} {dir},r.report_number {dir} LIMIT ?4 OFFSET ?5"
    );
    let rows = db
        .prepare(&sql)
        .bind_refs([
            &D1Type::Text(account),
            &D1Type::Text(EPOCH),
            &D1Type::Text(filter),
            &D1Type::Integer(limit + 1),
            &D1Type::Integer(offset),
        ])?
        .all()
        .await?
        .results::<Report>()?;
    let more = rows.len() > limit as usize;
    let reports: Vec<_> = rows
        .into_iter()
        .take(limit as usize)
        .filter_map(report)
        .collect();
    let mut out = json!({"reports":reports});
    if more {
        out["cursor"] = json!((offset + limit).to_string());
    }
    Ok((out, 200))
}

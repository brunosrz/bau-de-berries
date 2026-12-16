//! Personal moderation inbox, backed by the shared report and moderation histories.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

const EPOCH: &str = "1970-01-01T00:00:00.000Z";
fn section(s: &str) -> bool {
    matches!(s, "reports" | "subjects" | "accountStatus")
}
fn reason(s: &str) -> bool {
    matches!(
        s,
        "reportResolved"
            | "reportReopened"
            | "actionTaken"
            | "actionReversed"
            | "appealResolved"
            | "standingChanged"
    )
}
#[derive(Deserialize)]
struct Notice {
    id: i64,
    reason: String,
    target_json: String,
    created_at: String,
    is_read: i32,
}
pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(
            Response::from_json(&v)?.with_status(status),
            origin.as_deref(),
        )?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    let write = matches!(method, "updateSeen" | "putNotificationPreferences");
    if req.method() != if write { Method::Post } else { Method::Get } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return reply(json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    let db = env.d1("DB")?;
    let params: Vec<(String, String)> = req.url()?.query_pairs().into_owned().collect();
    let one = |key: &str| {
        params
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };
    let mut account = actor.account_id.clone();
    if !write && !one("did").is_empty() && one("did") != actor.atproto_did {
        if actor.privileged != 1
            || actor.app_password_id.is_some()
            || !matches!(
                super::ozone_team::role(&db, &actor.account_id)
                    .await?
                    .as_deref(),
                Some("admin" | "moderator" | "triage")
            )
        {
            return reply(json!({"error":"Forbidden"}), 403);
        }
        let target = db
            .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1")
            .bind_refs([&D1Type::Text(one("did"))])?
            .first::<String>(Some("id"))
            .await?;
        let Some(id) = target else {
            return reply(json!({"error":"NotFound"}), 404);
        };
        account = id;
    }
    if matches!(
        method,
        "getReport"
            | "listReports"
            | "getAccountStatus"
            | "getActionedSubject"
            | "listActionedSubjects"
    ) {
        let (body, status) =
            super::ozone_inbox_views::handle(&db, env, &account, method, &params).await?;
        return reply(body, status);
    }
    let preferences = |v: Option<Value>| {
        let v = v.unwrap_or(Value::Null);
        json!({"reports":v["reports"].as_i64().unwrap_or(1)!=0,
          "account":v["account"].as_i64().unwrap_or(1)!=0,"labels":v["labels"].as_i64().unwrap_or(1)!=0})
    };
    if method == "getNotificationPreferences" || method == "putNotificationPreferences" {
        if write {
            let bytes = req.bytes().await?;
            if bytes.len() > 4096 {
                return reply(json!({"error":"InvalidRequest"}), 400);
            }
            let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            let fields = ["reports", "account", "labels"];
            if !fields.iter().any(|k| v.get(k).is_some())
                || fields
                    .iter()
                    .any(|k| v.get(k).is_some_and(|x| !x.is_boolean()))
            {
                return reply(json!({"error":"InvalidRequest"}), 400);
            }
            let flag = |k: &str| v[k].as_bool().map(|b| i32::from(b)).unwrap_or(-1);
            db.prepare("INSERT INTO ozone_inbox_preferences(account_id,reports,account,labels) VALUES (?1,CASE WHEN ?2<0 THEN 1 ELSE ?2 END,CASE WHEN ?3<0 THEN 1 ELSE ?3 END,CASE WHEN ?4<0 THEN 1 ELSE ?4 END)
             ON CONFLICT(account_id) DO UPDATE SET reports=CASE WHEN ?2<0 THEN reports ELSE ?2 END,account=CASE WHEN ?3<0 THEN account ELSE ?3 END,labels=CASE WHEN ?4<0 THEN labels ELSE ?4 END")
              .bind_refs([&D1Type::Text(&account),&D1Type::Integer(flag("reports")),&D1Type::Integer(flag("account")),&D1Type::Integer(flag("labels"))])?.run().await?;
            db.prepare("DELETE FROM atproto_push_outbox WHERE notification_id IN
              (SELECT 'ozone:' || n.id FROM ozone_inbox_notifications n LEFT JOIN ozone_inbox_preferences p ON p.account_id=n.account_id
               WHERE n.account_id=?1 AND CASE n.category WHEN 'reports' THEN p.reports WHEN 'labels' THEN p.labels ELSE p.account END=0)")
              .bind_refs([&D1Type::Text(&account)])?.run().await?;
        }
        let row = db
            .prepare(
                "SELECT reports,account,labels FROM ozone_inbox_preferences WHERE account_id=?1",
            )
            .bind_refs([&D1Type::Text(&account)])?
            .first::<Value>(None)
            .await?;
        return reply(json!({"preferences":preferences(row)}), 200);
    }
    if method == "updateSeen" {
        let bytes = req.bytes().await?;
        if bytes.len() > 8192 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let Some(sections) = v["sections"].as_array().filter(|a| {
            !a.is_empty() && a.len() <= 3 && a.iter().all(|s| s.as_str().is_some_and(section))
        }) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let now = worker::Date::now().as_millis() as i64;
        let seen = match v.get("seenAt") {
            None => now,
            Some(s) => match s
                .as_str()
                .and_then(|x| chrono::DateTime::parse_from_rfc3339(x).ok())
            {
                Some(t) => t.timestamp_millis().min(now),
                None => return reply(json!({"error":"InvalidRequest"}), 400),
            },
        };
        let Some(time) = chrono::DateTime::from_timestamp_millis(seen) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let time = time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let sections = serde_json::to_string(sections).unwrap_or_default();
        db.prepare(
            "INSERT INTO ozone_inbox_seen(account_id,section,seen_at)
          SELECT ?1,value,?2 FROM json_each(?3) WHERE true
          ON CONFLICT(account_id,section) DO UPDATE SET seen_at=max(seen_at,excluded.seen_at)",
        )
        .bind_refs([
            &D1Type::Text(&account),
            &D1Type::Text(&time),
            &D1Type::Text(&sections),
        ])?
        .run()
        .await?;
        let earliest=db.prepare("SELECT min(seen_at) AS t FROM ozone_inbox_seen WHERE account_id=?1 AND section IN (SELECT value FROM json_each(?2))")
          .bind_refs([&D1Type::Text(&account),&D1Type::Text(&sections)])?.first::<String>(Some("t")).await?;
        return reply(json!({"seenAt":earliest.unwrap_or_else(||time)}), 200);
    }
    let sec = one("section");
    if !sec.is_empty() && !section(sec) {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    if method == "getUnreadCount" {
        let rows = db
            .prepare(
                "SELECT n.section,count(*) AS count FROM ozone_inbox_notifications n
          LEFT JOIN ozone_inbox_seen s ON s.account_id=n.account_id AND s.section=n.section
          WHERE n.account_id=?1 AND n.created_at>coalesce(s.seen_at,?2) GROUP BY n.section",
            )
            .bind_refs([&D1Type::Text(&account), &D1Type::Text(EPOCH)])?
            .all()
            .await?
            .results::<Value>()?;
        let mut counts = json!({"total":0,"reports":0,"subjects":0,"accountStatus":0});
        for row in rows {
            if let Some(s) = row["section"].as_str() {
                let n = row["count"].as_i64().unwrap_or(0);
                counts[s] = json!(n);
                counts["total"] = json!(counts["total"].as_i64().unwrap_or(0) + n);
            }
        }
        if !sec.is_empty() {
            let key = if sec == "accountStatus" {
                "accountStatus"
            } else {
                sec
            };
            counts = json!({"total":counts[key]});
            counts[key] = counts["total"].clone();
        }
        return reply(json!({"unreadCounts":counts}), 200);
    }
    let limit = if one("limit").is_empty() {
        Some(50)
    } else {
        one("limit").parse::<i32>().ok()
    };
    let cursor = if one("cursor").is_empty() {
        Some(i64::MAX)
    } else {
        one("cursor").parse::<i64>().ok()
    };
    let (Some(limit), Some(cursor)) = (limit, cursor) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    if !(1..=100).contains(&limit)
        || cursor < 1
        || !matches!(one("unreadOnly"), "" | "true" | "false")
    {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let reasons: Vec<_> = params
        .iter()
        .filter(|(k, _)| k == "reasons")
        .map(|(_, v)| v)
        .collect();
    if reasons.len() > 100 || reasons.iter().any(|r| !reason(r)) {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let reasons = serde_json::to_string(&reasons).unwrap_or_default();
    let rows=db.prepare("SELECT n.id,n.reason,n.target_json,n.created_at,
      CASE WHEN n.created_at<=coalesce(s.seen_at,?2) THEN 1 ELSE 0 END is_read
      FROM ozone_inbox_notifications n LEFT JOIN ozone_inbox_seen s ON s.account_id=n.account_id AND s.section=n.section
      WHERE n.account_id=?1 AND (?3='' OR n.section=?3) AND n.id<?4
       AND (?5='[]' OR n.reason IN (SELECT value FROM json_each(?5)))
       AND (?6=0 OR n.created_at>coalesce(s.seen_at,?2)) ORDER BY n.id DESC LIMIT ?7")
      .bind_refs([&D1Type::Text(&account),&D1Type::Text(EPOCH),&D1Type::Text(sec),&D1Type::Text(&cursor.to_string()),&D1Type::Text(&reasons),&D1Type::Integer(i32::from(one("unreadOnly")=="true")),&D1Type::Integer(limit+1)])?
      .all().await?.results::<Notice>()?;
    let more = rows.len() > limit as usize;
    let notices:Vec<_>=rows.into_iter().take(limit as usize).map(|n|json!({"id":n.id,"reason":n.reason,
      "target":serde_json::from_str::<Value>(&n.target_json).unwrap_or(Value::Null),"createdAt":n.created_at,"isRead":n.is_read!=0})).collect();
    let mut out = json!({"notifications":notices});
    if more {
        out["cursor"] = json!(
            out["notifications"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|v| v["id"].as_i64())
                .unwrap_or(0)
                .to_string()
        );
    }
    reply(out, 200)
}

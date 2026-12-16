//! Leased moderation push handoff for external delivery workers.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};
pub(super) fn external(env: &Env) -> bool {
    env.var("OZONE_EXTERNAL_PUSH_ENABLED")
        .ok()
        .is_some_and(|v| v.to_string() == "true")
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
    if req.method()
        != if method == "getPushPreference" {
            Method::Get
        } else {
            Method::Post
        }
    {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    let db = env.d1("DB")?;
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
    if !external(env) {
        return reply(json!({"error":"MethodNotImplemented"}), 501);
    }
    if method == "getPushPreference" {
        let p: Vec<(String, String)> = req.url()?.query_pairs().into_owned().collect();
        let one = |k: &str| {
            p.iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.as_str())
                .unwrap_or("")
        };
        let column = match one("category") {
            "reports" => "reports",
            "account" => "account",
            "labels" => "labels",
            _ => return reply(json!({"error":"InvalidRequest"}), 400),
        };
        if crate::atproto_data::document_url(one("recipientDid")).is_none() {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let val=db.prepare(&format!("SELECT p.{column} enabled FROM ozone_inbox_preferences p JOIN forum_accounts a ON a.id=p.account_id WHERE a.atproto_did=?1"))
   .bind_refs([&D1Type::Text(one("recipientDid"))])?.first::<i32>(Some("enabled")).await?.unwrap_or(1);
        return reply(json!({"enabled":val!=0}), 200);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 32768 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    if method == "ackPushNotifications" {
        let Some(items) = input["items"].as_array().filter(|a| {
            !a.is_empty()
                && a.len() <= 100
                && a.iter().all(|v| {
                    v["id"].as_i64().is_some_and(|n| n > 0)
                        && v["leaseToken"]
                            .as_str()
                            .is_some_and(|s| !s.is_empty() && s.len() <= 64)
                })
        }) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let encoded = serde_json::to_string(items).unwrap_or_default();
        let rows=db.prepare("UPDATE ozone_inbox_notifications SET push_state='handedOff',lease_until=NULL
   WHERE EXISTS(SELECT 1 FROM json_each(?1) j WHERE json_extract(j.value,'$.id')=ozone_inbox_notifications.id
    AND json_extract(j.value,'$.leaseToken')=ozone_inbox_notifications.lease_token)
   AND (push_state='handedOff' OR (push_state='pending' AND lease_until>strftime('%Y-%m-%dT%H:%M:%fZ','now'))) RETURNING id")
   .bind_refs([&D1Type::Text(&encoded)])?.all().await?.results::<Value>()?;
        return reply(
            json!({"acknowledged":rows.iter().map(|r|r["id"].clone()).collect::<Vec<_>>()}),
            200,
        );
    }
    let limit = input
        .get("limit")
        .map_or(Some(50), Value::as_i64)
        .filter(|n| (1..=100).contains(n));
    let Some(limit) = limit else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let lease = uuid::Uuid::new_v4().to_string();
    let rows=db.prepare("UPDATE ozone_inbox_notifications SET
  push_state=CASE WHEN julianday(created_at)<=julianday('now','-1 hour') THEN 'expired'
   WHEN (SELECT CASE ozone_inbox_notifications.category WHEN 'reports' THEN coalesce(p.reports,1)
    WHEN 'labels' THEN coalesce(p.labels,1) ELSE coalesce(p.account,1) END
    FROM forum_accounts a LEFT JOIN ozone_inbox_preferences p ON p.account_id=a.id WHERE a.id=ozone_inbox_notifications.account_id)=0 THEN 'suppressed'
   ELSE 'pending' END,
  lease_token=?1,lease_until=strftime('%Y-%m-%dT%H:%M:%fZ','now','+60 seconds')
  WHERE id IN (SELECT id FROM ozone_inbox_notifications WHERE push_state='pending'
    AND (lease_until IS NULL OR lease_until<=strftime('%Y-%m-%dT%H:%M:%fZ','now')) ORDER BY id LIMIT ?2)
  RETURNING id,push_state")
  .bind_refs([&D1Type::Text(&lease),&D1Type::Integer(limit as i32)])?.all().await?.results::<Value>()?;
    let expired = rows.iter().filter(|r| r["push_state"] == "expired").count();
    let suppressed = rows
        .iter()
        .filter(|r| r["push_state"] == "suppressed")
        .count();
    let notifications = db
        .prepare(
            "SELECT n.id,n.reason,n.category,n.target_json,n.created_at,a.atproto_did recipient_did
  FROM ozone_inbox_notifications n JOIN forum_accounts a ON a.id=n.account_id
  WHERE n.lease_token=?1 AND n.push_state='pending' ORDER BY n.id",
        )
        .bind_refs([&D1Type::Text(&lease)])?
        .all()
        .await?
        .results::<Value>()?;
    let notifications:Vec<_>=notifications.into_iter().map(|r|json!({"id":r["id"],"leaseToken":lease,"recipientDid":r["recipient_did"],
   "reason":r["reason"],"category":r["category"],"createdAt":r["created_at"],
   "target":serde_json::from_str::<Value>(r["target_json"].as_str().unwrap_or("null")).unwrap_or(Value::Null)})).collect();
    reply(
        json!({"notifications":notifications,"processed":rows.len(),"expired":expired,"suppressed":suppressed}),
        200,
    )
}

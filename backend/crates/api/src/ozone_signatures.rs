//! Restricted moderation searches over short-lived, keyed risk signals.
use crate::ozone_fingerprint::fingerprint;

/// Best-effort collection after a successful primary-password login.
/// Only the Cloudflare-provided connecting IP is accepted in deployed Workers.
pub(super) async fn record(req: &worker::Request, env: &worker::Env, account: &str) {
    if super::is_local(env) {
        return;
    }
    let Some(secret) = env
        .secret("OZONE_THREAT_SIGNAL_SECRET")
        .ok()
        .map(|s| s.to_string())
    else {
        return;
    };
    let Some(ip) = req.headers().get("CF-Connecting-IP").ok().flatten() else {
        return;
    };
    let Some(value) = fingerprint(&secret, &ip) else {
        return;
    };
    if let Ok(db) = env.d1("DB") {
        if let Ok(statement) = db.prepare("INSERT INTO ozone_threat_signatures(account_id,property,value) VALUES (?1,'loginIpHmacV1',?2) ON CONFLICT(account_id,property,value) DO UPDATE SET observed_at=unixepoch()")
            .bind_refs([&worker::D1Type::Text(account), &worker::D1Type::Text(&value)]) {
            let _ = statement.run().await;
        }
    }
}

pub(super) async fn maintain(env: &worker::Env) -> worker::Result<()> {
    env.d1("DB")?
        .prepare("DELETE FROM ozone_threat_signatures WHERE observed_at<unixepoch()-2592000")
        .run()
        .await?;
    Ok(())
}

pub(super) async fn handle(
    req: worker::Request,
    env: &worker::Env,
    method: &str,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{D1Type, Method, Response};
    let origin = req.headers().get("Origin")?;
    let reply = |value: Value, status| {
        let mut response = super::api_cors_response(
            Response::from_json(&value)?.with_status(status),
            origin.as_deref(),
        )?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if req.method() != Method::Get {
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
    if actor.status != "active"
        || actor.privileged != 1
        || actor.app_password_id.is_some()
        || !matches!(
            super::ozone_team::role(&db, &actor.account_id)
                .await?
                .as_deref(),
            Some("admin" | "moderator")
        )
    {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let pairs: Vec<(String, String)> = req.url()?.query_pairs().into_owned().collect();
    let one = |key: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let list = |key: &str| {
        pairs
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .collect::<Vec<_>>()
    };
    if method == "findCorrelation" {
        let dids = list("dids");
        if !(2..=100).contains(&dids.len())
            || dids
                .iter()
                .any(|d| crate::atproto_data::document_url(d).is_none())
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let unique: std::collections::BTreeSet<_> = dids.iter().collect();
        if unique.len() != dids.len() {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let encoded = json!(dids).to_string();
        let rows = db
            .prepare(include_str!("ozone_signature_correlation.sql"))
            .bind_refs([&D1Type::Text(&encoded), &D1Type::Integer(dids.len() as i32)])?
            .all()
            .await?
            .results::<Value>()?;
        return reply(json!({"details":rows}), 200);
    }
    let limit = one("limit")
        .map_or(Some(50), |s| s.parse::<i32>().ok())
        .filter(|n| (1..=100).contains(n));
    let cursor = one("cursor").unwrap_or("");
    let Some(limit) = limit.filter(|_| cursor.len() <= 128) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let (condition, filter) = match method {
        "findRelatedAccounts" => {
            let Some(did) = one("did").filter(|d| crate::atproto_data::document_url(d).is_some())
            else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            (
                "a.atproto_did<>?1 AND EXISTS(SELECT 1 FROM ozone_threat_signatures s JOIN ozone_threat_signatures root ON root.property=s.property AND root.value=s.value JOIN forum_accounts r ON r.id=root.account_id WHERE s.account_id=a.id AND r.atproto_did=?1 AND s.observed_at>=unixepoch()-2592000 AND root.observed_at>=unixepoch()-2592000)",
                did.to_owned(),
            )
        }
        "searchAccounts" => {
            let values = list("values");
            if values.is_empty()
                || values.len() > 100
                || values.iter().any(|v| v.is_empty() || v.len() > 1024)
            {
                return reply(json!({"error":"InvalidRequest"}), 400);
            }
            (
                "EXISTS(SELECT 1 FROM ozone_threat_signatures s WHERE s.account_id=a.id AND s.value IN (SELECT value FROM json_each(?1)) AND s.observed_at>=unixepoch()-2592000)",
                json!(values).to_string(),
            )
        }
        _ => return reply(json!({"error":"MethodNotAllowed"}), 404),
    };
    let rows = db.prepare(&format!("SELECT a.id,a.atproto_did,a.handle,a.email,strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at) indexed_at,strftime('%Y-%m-%dT%H:%M:%fZ',a.email_verified_at) email_confirmed_at FROM forum_accounts a WHERE a.id>?2 AND {condition} ORDER BY a.id LIMIT ?3"))
      .bind_refs([&D1Type::Text(&filter),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
    let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1]["id"].clone());
    let mut accounts = Vec::new();
    for row in rows.into_iter().take(limit as usize) {
        let id = row["id"].as_str().unwrap_or("");
        let mut view = json!({"did":row["atproto_did"],"handle":format!("{}.social.baudeberries.com",row["handle"].as_str().unwrap_or("")),"indexedAt":row["indexed_at"]});
        if !row["email"].is_null() {
            view["email"] = row["email"].clone();
        }
        if !row["email_confirmed_at"].is_null() {
            view["emailConfirmedAt"] = row["email_confirmed_at"].clone();
        }
        let details = db.prepare("SELECT s.property,s.value FROM ozone_threat_signatures s WHERE s.account_id=?1 AND s.observed_at>=unixepoch()-2592000 AND EXISTS(SELECT 1 FROM ozone_threat_signatures root JOIN forum_accounts a ON a.id=root.account_id WHERE a.atproto_did=?2 AND root.property=s.property AND root.value=s.value AND root.observed_at>=unixepoch()-2592000) ORDER BY s.property,s.value")
          .bind_refs([&D1Type::Text(id),&D1Type::Text(&filter)])?;
        if method == "findRelatedAccounts" {
            let similarities = details.all().await?.results::<Value>()?;
            accounts.push(json!({"account":view,"similarities":similarities}));
        } else {
            accounts.push(view);
        }
    }
    let mut body = json!({"accounts":accounts});
    if let Some(cursor) = next {
        body["cursor"] = cursor;
    }
    reply(body, 200)
}

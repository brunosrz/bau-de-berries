//! Opt-in mutual contact discovery. Phone numbers are never stored in plaintext.
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name}))?.with_status(status))
}
fn phone_valid(phone: &str) -> bool {
    phone.starts_with('+')
        && (8..=15).contains(&(phone.len().saturating_sub(1)))
        && phone.as_bytes()[1] != b'0'
        && phone.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}
fn phone_hash(env: &Env, phone: &str) -> Option<String> {
    let key = env.secret("CONTACT_HASH_SECRET").ok()?.to_string();
    if key.len() < 32 {
        return None;
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
    mac.update(b"baudeberries:contact:v1:");
    mac.update(phone.as_bytes());
    Some(
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}
async fn verify_sms(env: &Env, phone: &str, code: Option<&str>) -> Option<bool> {
    let sid = env.secret("TWILIO_ACCOUNT_SID").ok()?.to_string();
    let token = env.secret("TWILIO_AUTH_TOKEN").ok()?.to_string();
    let service = env.secret("TWILIO_VERIFY_SERVICE_SID").ok()?.to_string();
    if !sid.starts_with("AC")
        || !service.starts_with("VA")
        || !sid
            .bytes()
            .chain(service.bytes())
            .all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    let auth = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        format!("{sid}:{token}"),
    );
    let endpoint = if code.is_some() {
        "VerificationCheck"
    } else {
        "Verifications"
    };
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    form.append_pair("To", phone);
    if let Some(code) = code {
        form.append_pair("Code", code);
    } else {
        form.append_pair("Channel", "sms");
    }
    let headers = worker::Headers::new();
    headers
        .set("Authorization", &format!("Basic {auth}"))
        .ok()?;
    headers
        .set("Content-Type", "application/x-www-form-urlencoded")
        .ok()?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(worker::RequestRedirect::Manual)
        .with_body(Some(wasm_bindgen::JsValue::from_str(&form.finish())));
    let req = Request::new_with_init(
        &format!("https://verify.twilio.com/v2/Services/{service}/{endpoint}"),
        &init,
    )
    .ok()?;
    let mut res = worker::Fetch::Request(req).send().await.ok()?;
    if res.status_code() == 429 {
        return None;
    }
    if !(200..300).contains(&res.status_code()) {
        return Some(false);
    }
    let body: Value = res.json().await.ok()?;
    Some(if code.is_some() {
        body["status"] == "approved"
    } else {
        body["status"] == "pending"
    })
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    handle_for_account(request, env, method, None).await
}

pub(super) async fn handle_for_account(
    mut request: Request,
    env: &Env,
    method: &str,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    let read = matches!(method, "getMatches" | "getSyncStatus");
    if request.method() == Method::Options {
        return super::api_preflight(
            origin.as_deref(),
            if read {
                "GET, OPTIONS"
            } else {
                "POST, OPTIONS"
            },
        );
    }
    if request.method() != if read { Method::Get } else { Method::Post } {
        return error("MethodNotAllowed", 405);
    }
    let account = if let Some(id) = account_id {
        id.to_owned()
    } else {
        let Some(token) = super::bearer_token(&request)? else {
            return error("AuthenticationRequired", 401);
        };
        let Some(actor) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" {
            return error("Forbidden", 403);
        }
        actor.account_id
    };
    if !read && !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    let account = account.as_str();
    let reply = |value: Value| -> Result<Response> {
        let mut res = super::api_cors_response(Response::from_json(&value)?, origin.as_deref())?;
        res.headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(res)
    };
    let matches_sql = "FROM atproto_contact_phones mine JOIN atproto_contact_imports mine_i ON mine_i.account_id=mine.account_id JOIN atproto_contact_phones other ON other.phone_hash=mine_i.phone_hash JOIN atproto_contact_imports other_i ON other_i.account_id=other.account_id AND other_i.phone_hash=mine.phone_hash JOIN forum_accounts a ON a.id=other.account_id WHERE mine.account_id=?1 AND other.account_id<>?1 AND a.status='active' AND NOT EXISTS(SELECT 1 FROM atproto_contact_dismissals d WHERE d.account_id=?1 AND d.target_id=a.id) AND NOT EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=a.id) AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.target_account_id=?1 AND b.actor_account_id=a.id))";
    if method == "getSyncStatus" {
        let row = db.prepare(format!("SELECT synced_at,(SELECT COUNT(*) {matches_sql}) AS count FROM atproto_contact_phones WHERE account_id=?1"))
            .bind_refs([&D1Type::Text(account)])?.first::<Value>(None).await?;
        return reply(row.map_or(
            json!({}),
            |r| json!({"syncStatus":{"syncedAt":r["synced_at"],"matchesCount":r["count"]}}),
        ));
    }
    if method == "getMatches" {
        let params: std::collections::BTreeMap<_, _> =
            request.url()?.query_pairs().into_owned().collect();
        let Some(limit) = params
            .get("limit")
            .map_or(Some(50), |s| s.parse::<i32>().ok())
            .filter(|n| (1..=100).contains(n))
        else {
            return error("InvalidLimit", 400);
        };
        let cursor = params.get("cursor").map_or("", String::as_str);
        if cursor.len() > 128 {
            return error("InvalidCursor", 400);
        }
        let rows = db.prepare(format!("SELECT a.id,a.atproto_did,a.handle,a.display_name,a.avatar_url {matches_sql} AND a.id>?2 ORDER BY a.id LIMIT ?3"))
            .bind_refs([&D1Type::Text(account),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
        let next = (rows.len() > limit as usize).then(|| rows[limit as usize - 1]["id"].clone());
        let profiles: Vec<_> = rows.iter().take(limit as usize).map(profile).collect();
        return reply(json!({"matches":profiles,"cursor":next}));
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 65536 {
        return error("PayloadTooLarge", 413);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return error("InvalidRequest", 400);
    };
    match method {
        "startPhoneVerification" | "verifyPhone" => {
            let Some(phone) = input["phone"].as_str().filter(|p| phone_valid(p)) else {
                return error("InvalidPhone", 400);
            };
            let Some(hash) = phone_hash(env, phone) else {
                return error("ServiceUnavailable", 503);
            };
            if method == "startPhoneVerification" {
                // Persist the cooldown before contacting the SMS provider.
                let result = db.prepare("INSERT INTO atproto_contact_challenges(account_id,phone_hash,expires_at,attempts) VALUES (?1,?2,unixepoch()+600,0) ON CONFLICT(account_id) DO UPDATE SET phone_hash=excluded.phone_hash,expires_at=excluded.expires_at,attempts=0 WHERE atproto_contact_challenges.expires_at < unixepoch()+540")
                    .bind_refs([&D1Type::Text(account),&D1Type::Text(&hash)])?.run().await?;
                if result.meta()?.and_then(|m| m.changes) != Some(1) {
                    return error("RateLimitExceeded", 429);
                }
                return match verify_sms(env, phone, None).await {
                    Some(true) => reply(json!({})),
                    _ => error("ServiceUnavailable", 503),
                };
            }
            let Some(code) = input["code"]
                .as_str()
                .filter(|s| (4..=10).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()))
            else {
                return error("InvalidCode", 400);
            };
            let result = db.prepare("UPDATE atproto_contact_challenges SET attempts=attempts+1 WHERE account_id=?1 AND phone_hash=?2 AND expires_at>unixepoch() AND attempts<5")
                .bind_refs([&D1Type::Text(account),&D1Type::Text(&hash)])?.run().await?;
            if result.meta()?.and_then(|m| m.changes) != Some(1) {
                return error("InvalidCode", 400);
            }
            match verify_sms(env, phone, Some(code)).await {
                Some(true) => {}
                Some(false) => return error("InvalidCode", 400),
                None => return error("ServiceUnavailable", 503),
            }
            let secret = super::new_token();
            let token_hash = super::hash_token(&secret);
            db.batch(vec![
                db.prepare("DELETE FROM atproto_contact_challenges WHERE account_id=?1").bind_refs([&D1Type::Text(account)])?,
                db.prepare("DELETE FROM atproto_contact_tokens WHERE account_id=?1 OR expires_at<=unixepoch()").bind_refs([&D1Type::Text(account)])?,
                db.prepare("INSERT INTO atproto_contact_tokens(token_hash,account_id,phone_hash,expires_at) VALUES (?1,?2,?3,unixepoch()+600)")
                    .bind_refs([&D1Type::Text(&token_hash),&D1Type::Text(account),&D1Type::Text(&hash)])?,
            ]).await?;
            reply(json!({"token":secret}))
        }
        "importContacts" => {
            let Some(token) = input["token"]
                .as_str()
                .filter(|s| (32..=128).contains(&s.len()))
            else {
                return error("InvalidToken", 400);
            };
            let Some(contacts) = input["contacts"]
                .as_array()
                .filter(|a| !a.is_empty() && a.len() <= 1000)
            else {
                return error("InvalidContacts", 400);
            };
            let token_hash = super::hash_token(token);
            let row = db.prepare("SELECT phone_hash FROM atproto_contact_tokens WHERE token_hash=?1 AND account_id=?2 AND expires_at>unixepoch()")
                .bind_refs([&D1Type::Text(&token_hash),&D1Type::Text(account)])?.first::<Value>(None).await?;
            let Some(phone) = row.as_ref().and_then(|r| r["phone_hash"].as_str()) else {
                return error("InvalidToken", 400);
            };
            let mut hashed = Vec::new();
            for (index, contact) in contacts.iter().enumerate() {
                if let Some(p) = contact.as_str().filter(|p| phone_valid(p)) {
                    let Some(hash) = phone_hash(env, p) else {
                        return error("ServiceUnavailable", 503);
                    };
                    if hash != phone {
                        hashed.push(json!({"hash":hash,"index":index}));
                    }
                }
            }
            let encoded = json!(hashed).to_string();
            // Consuming the token gates every write in the same atomic D1 batch.
            let results = db.batch(vec![
                db.prepare("INSERT INTO atproto_contact_phones(account_id,phone_hash,synced_at) SELECT account_id,phone_hash,strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM atproto_contact_tokens WHERE token_hash=?1 AND account_id=?2 AND expires_at>unixepoch() ON CONFLICT(account_id) DO UPDATE SET phone_hash=excluded.phone_hash,synced_at=excluded.synced_at")
                    .bind_refs([&D1Type::Text(&token_hash),&D1Type::Text(account)])?,
                db.prepare("DELETE FROM atproto_contact_imports WHERE account_id=?2 AND EXISTS(SELECT 1 FROM atproto_contact_tokens WHERE token_hash=?1 AND account_id=?2 AND expires_at>unixepoch())")
                    .bind_refs([&D1Type::Text(&token_hash),&D1Type::Text(account)])?,
                db.prepare("INSERT OR IGNORE INTO atproto_contact_imports(account_id,phone_hash) SELECT ?2,json_extract(j.value,'$.hash') FROM json_each(?3) j WHERE EXISTS(SELECT 1 FROM atproto_contact_tokens WHERE token_hash=?1 AND account_id=?2 AND expires_at>unixepoch())")
                    .bind_refs([&D1Type::Text(&token_hash),&D1Type::Text(account),&D1Type::Text(&encoded)])?,
                db.prepare("DELETE FROM atproto_contact_tokens WHERE token_hash=?1 AND account_id=?2 AND expires_at>unixepoch()")
                    .bind_refs([&D1Type::Text(&token_hash),&D1Type::Text(account)])?,
            ]).await;
            let Ok(results) = results else {
                return error("InvalidToken", 400);
            };
            if results[0].meta()?.and_then(|m| m.changes) != Some(1) {
                return error("InvalidToken", 400);
            }
            let rows = db.prepare(format!("SELECT a.atproto_did,a.handle,a.display_name,a.avatar_url,other.phone_hash {matches_sql} AND other.phone_hash IN (SELECT json_extract(value,'$.hash') FROM json_each(?2))"))
                .bind_refs([&D1Type::Text(account),&D1Type::Text(&encoded)])?.all().await?.results::<Value>()?;
            let mut matches = Vec::new();
            for contact in hashed {
                for row in &rows {
                    if row["phone_hash"] == contact["hash"] {
                        matches.push(json!({"match":profile(row),"contactIndex":contact["index"]}));
                    }
                }
            }
            reply(json!({"matchesAndContactIndexes":matches}))
        }
        "dismissMatch" => {
            let Some(did) = input["subject"]
                .as_str()
                .filter(|s| s.starts_with("did:") && s.len() <= 2048)
            else {
                return error("InvalidDid", 400);
            };
            db.prepare("INSERT OR IGNORE INTO atproto_contact_dismissals(account_id,target_id) SELECT ?1,id FROM forum_accounts WHERE atproto_did=?2 AND id<>?1")
                .bind_refs([&D1Type::Text(account),&D1Type::Text(did)])?.run().await?;
            reply(json!({}))
        }
        "removeData" => {
            db.batch(vec![
                db.prepare("DELETE FROM atproto_contact_tokens WHERE account_id=?1")
                    .bind_refs([&D1Type::Text(account)])?,
                db.prepare("DELETE FROM atproto_contact_challenges WHERE account_id=?1")
                    .bind_refs([&D1Type::Text(account)])?,
                db.prepare("DELETE FROM atproto_contact_imports WHERE account_id=?1")
                    .bind_refs([&D1Type::Text(account)])?,
                db.prepare("DELETE FROM atproto_contact_phones WHERE account_id=?1")
                    .bind_refs([&D1Type::Text(account)])?,
                db.prepare("DELETE FROM atproto_contact_dismissals WHERE account_id=?1")
                    .bind_refs([&D1Type::Text(account)])?,
            ])
            .await?;
            reply(json!({}))
        }
        _ => error("MethodNotFound", 404),
    }
}

fn profile(row: &Value) -> Value {
    let mut p = json!({"did":row["atproto_did"],"handle":format!("{}.social.baudeberries.com",row["handle"].as_str().unwrap_or("")),"displayName":row["display_name"]});
    if row["avatar_url"].is_string() {
        p["avatar"] = row["avatar_url"].clone();
    }
    p
}

/// Request a signup verification SMS without retaining the phone number.
pub(super) async fn request_phone_verification(
    mut request: Request,
    env: &Env,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 2048 {
        return error("InvalidRequest", 413);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(phone) = input["phoneNumber"].as_str().filter(|s| phone_valid(s)) else {
        return error("InvalidPhone", 400);
    };
    let Some(hash) = phone_hash(env, phone) else {
        return error("ServiceUnavailable", 503);
    };
    let result = env.d1("DB")?.prepare("INSERT INTO atproto_phone_verification_cooldowns(phone_hash,expires_at) VALUES (?1,unixepoch()+60) ON CONFLICT(phone_hash) DO UPDATE SET expires_at=excluded.expires_at WHERE expires_at<=unixepoch()")
        .bind_refs([&D1Type::Text(&hash)])?.run().await?;
    if result.meta()?.and_then(|m| m.changes) != Some(1) {
        return error("RateLimitExceeded", 429);
    }
    match verify_sms(env, phone, None).await {
        Some(true) => super::api_cors_response(Response::from_json(&json!({}))?, origin.as_deref()),
        _ => error("ServiceUnavailable", 503),
    }
}

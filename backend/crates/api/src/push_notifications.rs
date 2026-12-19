//! Device registration and durable FCM delivery for the platform's push service.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::{D1Type, Env, Method, Request, Response, Result};

const SERVICE: &str = "did:web:api.baudeberries.com";
fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}
fn valid_field(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}
pub(super) async fn register(request: Request, env: &Env, remove: bool) -> Result<Response> {
    register_for_account(request, env, remove, None).await
}
pub(super) async fn register_for_account(
    mut request: Request,
    env: &Env,
    remove: bool,
    account: Option<&str>,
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
    let account_id = if let Some(account) = account {
        account.to_owned()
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
            return error("AccountTakedown", 403);
        }
        actor.account_id
    };
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 8192 {
        return error("PayloadTooLarge", 413);
    }
    let Ok(input): std::result::Result<Value, _> = serde_json::from_slice(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let (Some(device), Some(app), Some(platform)) = (
        input["token"].as_str().filter(|s| valid_field(s, 4096)),
        input["appId"].as_str().filter(|s| valid_field(s, 256)),
        input["platform"]
            .as_str()
            .filter(|s| matches!(*s, "ios" | "android" | "web")),
    ) else {
        return error("InvalidRequest", 400);
    };
    if input["serviceDid"] != SERVICE {
        return error("UnsupportedPushService", 400);
    }
    let db = env.d1("DB")?;
    if remove {
        db.prepare("DELETE FROM atproto_push_registrations WHERE account_id=?1 AND service_did=?2 AND token=?3 AND app_id=?4 AND platform=?5")
          .bind_refs([&D1Type::Text(&account_id),&D1Type::Text(SERVICE),&D1Type::Text(device),&D1Type::Text(app),&D1Type::Text(platform)])?.run().await?;
    } else {
        db.prepare("INSERT INTO atproto_push_registrations(id,account_id,service_did,token,platform,app_id,age_restricted) VALUES (?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(service_did,token,app_id) DO UPDATE SET account_id=excluded.account_id,platform=excluded.platform,age_restricted=excluded.age_restricted,updated_at=CURRENT_TIMESTAMP")
          .bind_refs([&D1Type::Text(&uuid::Uuid::new_v4().to_string()),&D1Type::Text(&account_id),&D1Type::Text(SERVICE),&D1Type::Text(device),&D1Type::Text(platform),&D1Type::Text(app),&D1Type::Integer(i32::from(input["ageRestricted"]==true))])?.run().await?;
    }
    let mut result = super::api_cors_response(Response::from_json(&json!({}))?, origin.as_deref())?;
    result
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(result)
}
#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    client_email: String,
    private_key: String,
}
fn method(target: &JsValue, name: &str) -> Option<Function> {
    Reflect::get(target, &JsValue::from_str(name))
        .ok()?
        .dyn_into()
        .ok()
}
async fn signed_assertion(account: &ServiceAccount, now: i64) -> Option<String> {
    let key = account
        .private_key
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect::<String>();
    let der = STANDARD.decode(key).ok()?;
    let crypto = Reflect::get(&js_sys::global(), &JsValue::from_str("crypto")).ok()?;
    let subtle = Reflect::get(&crypto, &JsValue::from_str("subtle")).ok()?;
    let algorithm = Object::new();
    Reflect::set(&algorithm, &"name".into(), &"RSASSA-PKCS1-v1_5".into()).ok()?;
    Reflect::set(&algorithm, &"hash".into(), &"SHA-256".into()).ok()?;
    let usages = Array::new();
    usages.push(&"sign".into());
    let args = Array::new();
    args.push(&"pkcs8".into());
    args.push(&Uint8Array::from(der.as_slice()).buffer());
    args.push(&algorithm);
    args.push(&JsValue::FALSE);
    args.push(&usages);
    let promise = method(&subtle, "importKey")?
        .apply(&subtle, &args)
        .ok()?
        .dyn_into::<Promise>()
        .ok()?;
    let key = JsFuture::from(promise).await.ok()?;
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
    let claims=URL_SAFE_NO_PAD.encode(serde_json::to_vec(&json!({"iss":account.client_email,
      "scope":"https://www.googleapis.com/auth/firebase.messaging","aud":"https://oauth2.googleapis.com/token","iat":now,"exp":now+3600})).ok()?);
    let signing = format!("{header}.{claims}");
    let promise = method(&subtle, "sign")?
        .call3(
            &subtle,
            &"RSASSA-PKCS1-v1_5".into(),
            &key,
            &Uint8Array::from(signing.as_bytes()).buffer(),
        )
        .ok()?
        .dyn_into::<Promise>()
        .ok()?;
    let sig = JsFuture::from(promise).await.ok()?;
    Some(format!(
        "{signing}.{}",
        URL_SAFE_NO_PAD.encode(Uint8Array::new(&sig).to_vec())
    ))
}
async fn post(
    url: &str,
    content_type: &str,
    authorization: Option<&str>,
    body: &str,
) -> Option<(u16, Value)> {
    let headers = worker::Headers::new();
    headers.set("Content-Type", content_type).ok()?;
    if let Some(token) = authorization {
        headers
            .set("Authorization", &format!("Bearer {token}"))
            .ok()?;
    }
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(worker::RequestRedirect::Manual)
        .with_body(Some(JsValue::from_str(body)));
    let req = Request::new_with_init(url, &init).ok()?;
    let mut res = worker::Fetch::Request(req).send().await.ok()?;
    let status = res.status_code();
    let text = res.text().await.ok()?;
    Some((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}
/// Leases a small batch so overlapping cron invocations cannot deliver concurrently.
pub(super) async fn deliver(env: &Env) -> Result<()> {
    let db = env.d1("DB")?;
    db.prepare(
        "DELETE FROM atproto_push_delivery_failures WHERE failed_at<datetime('now','-30 days')",
    )
    .run()
    .await?;
    if super::ozone_inbox_push::external(env) {
        env.d1("DB")?
            .prepare("DELETE FROM atproto_push_outbox WHERE notification_id GLOB 'ozone:[0-9]*'")
            .run()
            .await?;
    }
    let Ok(secret) = env.secret("FCM_SERVICE_ACCOUNT_JSON") else {
        return Ok(());
    };
    let Ok(account) = serde_json::from_str::<ServiceAccount>(&secret.to_string()) else {
        return Ok(());
    };
    if account.project_id.is_empty()
        || !account
            .project_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Ok(());
    }
    let ready=db.prepare("SELECT 1 AS n FROM atproto_push_outbox WHERE available_at<=CURRENT_TIMESTAMP AND (lease_until IS NULL OR lease_until<CURRENT_TIMESTAMP) LIMIT 1").first::<Value>(None).await?;
    if ready.is_none() {
        return Ok(());
    }
    let now = worker::Date::now().as_millis() as i64 / 1000;
    let Some(assertion) = signed_assertion(&account, now).await else {
        return Ok(());
    };
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer")
        .append_pair("assertion", &assertion)
        .finish();
    let Some((200, auth)) = post(
        "https://oauth2.googleapis.com/token",
        "application/x-www-form-urlencoded",
        None,
        &form,
    )
    .await
    else {
        return Ok(());
    };
    let Some(token) = auth["access_token"].as_str() else {
        return Ok(());
    };
    let lease = uuid::Uuid::new_v4().to_string();
    // A unique lease identifier is stored separately from the expiry.
    db.prepare("UPDATE atproto_push_outbox SET lease_id=?1,lease_until=datetime('now','+5 minutes') WHERE (registration_id,notification_id) IN (SELECT registration_id,notification_id FROM atproto_push_outbox WHERE available_at<=CURRENT_TIMESTAMP AND (lease_until IS NULL OR lease_until<CURRENT_TIMESTAMP) LIMIT 20)")
      .bind_refs([&D1Type::Text(&lease)])?.run().await?;
    let rows=db.prepare("SELECT o.registration_id,o.notification_id,o.attempts,r.token,r.platform,n.kind FROM atproto_push_outbox o JOIN atproto_push_registrations r ON r.id=o.registration_id JOIN atproto_visible_notifications n ON n.id=o.notification_id AND n.recipient_account_id=r.account_id JOIN forum_accounts a ON a.id=r.account_id WHERE o.lease_id=?1 AND a.status='active' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=r.account_id AND b.target_account_id=n.actor_account_id) OR (b.target_account_id=r.account_id AND b.actor_account_id=n.actor_account_id))")
      .bind_refs([&D1Type::Text(&lease)])?.all().await?.results::<Value>()?;
    let mut rows = rows;
    let moderation_rows=db.prepare("SELECT o.registration_id,o.notification_id,o.attempts,r.token,r.platform,n.reason kind
      FROM atproto_push_outbox o JOIN atproto_push_registrations r ON r.id=o.registration_id
      JOIN ozone_inbox_notifications n ON o.notification_id='ozone:' || n.id AND n.account_id=r.account_id
      JOIN forum_accounts a ON a.id=r.account_id
      LEFT JOIN ozone_inbox_preferences p ON p.account_id=n.account_id
      WHERE o.lease_id=?1 AND a.status!='closed' AND CASE n.category
      WHEN 'reports' THEN coalesce(p.reports,1) WHEN 'labels' THEN coalesce(p.labels,1) ELSE coalesce(p.account,1) END=1")
      .bind_refs([&D1Type::Text(&lease)])?.all().await?.results::<Value>()?;
    if !super::ozone_inbox_push::external(env) {
        rows.extend(moderation_rows);
    }
    let chat_rows = db.prepare("SELECT o.registration_id,o.notification_id,o.attempts,r.token,r.platform,'chat' AS kind
      FROM atproto_push_outbox o JOIN atproto_push_registrations r ON r.id=o.registration_id
      JOIN atproto_chat_push_eligible e ON e.message_id=substr(o.notification_id,6) AND e.account_id=r.account_id
      WHERE o.lease_id=?1 AND o.notification_id LIKE 'chat:%'")
      .bind_refs([&D1Type::Text(&lease)])?.all().await?.results::<Value>()?;
    rows.extend(chat_rows);
    for row in rows {
        let reg = row["registration_id"].as_str().unwrap_or("");
        let notification = row["notification_id"].as_str().unwrap_or("");
        let payload = json!({"message":{"token":row["token"],
          "notification":{"title":"Baú de Berries","body":"Você tem uma nova notificação."},
          "data":{"notificationId":notification,"reason":row["kind"]}}});
        let url = format!(
            "https://fcm.googleapis.com/v1/projects/{}/messages:send",
            account.project_id
        );
        let result = post(&url, "application/json", Some(token), &payload.to_string()).await;
        let delivered = matches!(&result, Some((200, _)));
        let invalid = result.as_ref().is_some_and(|(_, v)| {
            v["error"]["details"]
                .as_array()
                .is_some_and(|a| a.iter().any(|d| d["errorCode"] == "UNREGISTERED"))
        });
        if delivered && notification.starts_with("ozone:") {
            db.prepare("UPDATE ozone_inbox_notifications SET push_state='handedOff' WHERE id=cast(substr(?1,7) AS INTEGER) AND push_state='pending'")
              .bind_refs([&D1Type::Text(notification)])?.run().await?;
        }
        if invalid {
            db.prepare("DELETE FROM atproto_push_registrations WHERE id=?1")
                .bind_refs([&D1Type::Text(reg)])?
                .run()
                .await?;
        } else if !delivered
            && (row["attempts"].as_i64().unwrap_or(0) >= 5
                || result.as_ref().is_some_and(|(status, _)| *status == 400))
        {
            let attempts = row["attempts"].as_i64().unwrap_or(0).clamp(0, 100) as i32 + 1;
            let reason = match result.as_ref().map(|(status, _)| *status) {
                Some(400) => "invalid_request",
                _ => "retry_exhausted",
            };
            // Record the failure and remove the leased item atomically. A crash
            // before this batch leaves the lease available for another worker.
            db.batch(vec![
                db.prepare("INSERT OR REPLACE INTO atproto_push_delivery_failures(registration_id,notification_id,attempts,reason) SELECT registration_id,notification_id,?4,?5 FROM atproto_push_outbox WHERE registration_id=?1 AND notification_id=?2 AND lease_id=?3")
                  .bind_refs([&D1Type::Text(reg), &D1Type::Text(notification), &D1Type::Text(&lease), &D1Type::Integer(attempts), &D1Type::Text(reason)])?,
                db.prepare("DELETE FROM atproto_push_outbox WHERE registration_id=?1 AND notification_id=?2 AND lease_id=?3")
                  .bind_refs([&D1Type::Text(reg), &D1Type::Text(notification), &D1Type::Text(&lease)])?,
                db.prepare("UPDATE ozone_inbox_notifications SET push_state='expired' WHERE ?1 LIKE 'ozone:%' AND id=cast(substr(?1,7) AS INTEGER) AND push_state='pending' AND NOT EXISTS(SELECT 1 FROM atproto_push_outbox WHERE notification_id=?1)")
                  .bind_refs([&D1Type::Text(notification)])?,
            ]).await?;
        } else if delivered {
            db.prepare("DELETE FROM atproto_push_outbox WHERE registration_id=?1 AND notification_id=?2 AND lease_id=?3")
              .bind_refs([&D1Type::Text(reg),&D1Type::Text(notification),&D1Type::Text(&lease)])?.run().await?;
        } else {
            db.prepare("UPDATE atproto_push_outbox SET attempts=attempts+1,available_at=datetime('now','+' || min(60, (1 << min(attempts, 5))*2) || ' minutes'),lease_until=NULL,lease_id=NULL WHERE registration_id=?1 AND notification_id=?2 AND lease_id=?3")
              .bind_refs([&D1Type::Text(reg),&D1Type::Text(notification),&D1Type::Text(&lease)])?.run().await?;
        }
    }
    db.prepare("DELETE FROM atproto_push_outbox WHERE lease_id=?1")
        .bind_refs([&D1Type::Text(&lease)])?
        .run()
        .await?;
    Ok(())
}

#[cfg(test)]
mod field_tests {
    use super::valid_field;

    #[test]
    fn push_fields_are_bounded_and_reject_control_characters() {
        assert!(valid_field("device", 6));
        assert!(!valid_field("device", 5));
        assert!(!valid_field("", 6));
        assert!(!valid_field("a\nb", 6));
        assert!(!valid_field("a\0b", 6));
    }
}

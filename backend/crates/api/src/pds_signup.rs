//! PDS registration through the shared Baú account and email verification flow.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signup {
    handle: String,
    invite_code: Option<String>,
    email: Option<String>,
    password: Option<String>,
    did: Option<String>,
    plc_op: Option<serde_json::Value>,
    recovery_key: Option<String>,
    age_confirmed: Option<bool>,
    terms_accepted: Option<bool>,
    terms_version: Option<String>,
    display_name: Option<String>,
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn create(
    mut request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
    // Internal requests must retain the edge-provided client address for
    // the shared authentication rate limiter.
    let client_ip = request.headers().get("CF-Connecting-IP")?;
    let reply = |body, status| {
        let mut response = super::api_cors_response(
            Response::from_json(&body)?.with_status(status),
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
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return reply(json!({"error":"RateLimitExceeded"}), 429);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return reply(json!({"error":"InvalidRequest"}), 413);
    }
    let Ok(input) = serde_json::from_slice::<Signup>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(label) = super::social_handles::managed_label(&input.handle) else {
        return reply(json!({"error":"InvalidHandle"}), 400);
    };
    let reserved = env
        .d1("DB")?
        .prepare("SELECT 1 ok FROM atproto_reserved_handles WHERE handle=?1")
        .bind_refs([&D1Type::Text(label)])?
        .first::<serde_json::Value>(None)
        .await?
        .is_some();
    if reserved {
        return reply(json!({"error":"HandleNotAvailable"}), 409);
    }
    let Some(email) = input
        .email
        .as_deref()
        .and_then(crate::account_auth::normalize_email)
    else {
        return reply(json!({"error":"InvalidEmail"}), 400);
    };
    let Some(password) = input
        .password
        .as_deref()
        .filter(|p| (12..=1024).contains(&p.len()) && !p.chars().any(char::is_control))
    else {
        return reply(json!({"error":"InvalidPassword"}), 400);
    };
    if input.did.is_some() || input.plc_op.is_some() || input.recovery_key.is_some() {
        let (Some(did), Some(op)) = (input.did.as_deref(), input.plc_op.as_ref()) else {
            return reply(json!({"error":"InvalidOperation"}), 400);
        };
        let response =
            super::atproto_migration::enqueue(env, &email, password, label, did, op).await?;
        if response.status_code() != 200 {
            return Ok(response);
        }
        let headers = worker::Headers::new();
        headers.set("Content-Type", "application/json")?;
        if let Some(ip) = client_ip.as_deref() {
            headers.set("CF-Connecting-IP", ip)?;
        }
        if let Some(origin) = origin.as_deref() {
            headers.set("Origin", origin)?;
        }
        let mut init = worker::RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(worker::wasm_bindgen::JsValue::from_str(
                &json!({"identifier":email,"password":password}).to_string(),
            )));
        let login = worker::Request::new_with_init(
            "https://api.baudeberries.com/xrpc/com.atproto.server.createSession",
            &init,
        )?;
        return super::handle_atproto_create_session(login, env).await;
    }
    if input
        .invite_code
        .as_ref()
        .is_some_and(|code| code.len() > 256 || code.is_empty())
    {
        return reply(json!({"error":"InvalidInviteCode"}), 400);
    }
    if let Some(code) = &input.invite_code
        && !super::account_invites::available(env, code, None).await?
    {
        // A retry after a successful redemption is checked against the account below.
        let existing = env
            .d1("DB")?
            .prepare("SELECT atproto_did FROM forum_accounts WHERE provider='email' AND email=?1")
            .bind_refs([&D1Type::Text(&email)])?
            .first::<String>(Some("atproto_did"))
            .await?;
        if existing.as_deref().is_none()
            || !super::account_invites::available(env, code, existing.as_deref()).await?
        {
            return reply(json!({"error":"InvalidInviteCode"}), 400);
        }
    }
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Account {
        id: String,
        password_hash: Option<String>,
        email_verified_at: Option<String>,
        atproto_did: String,
        status: String,
    }
    let account = db.prepare("SELECT id,password_hash,email_verified_at,status,atproto_did FROM forum_accounts WHERE provider='email' AND email=?1")
        .bind_refs([&D1Type::Text(&email)])?.first::<Account>(None).await?;
    if let Some(account) = account {
        if account.status != "active"
            || !account
                .password_hash
                .as_deref()
                .is_some_and(|hash| crate::account_auth::verify_password(password, hash))
        {
            return reply(json!({"error":"AuthenticationRequired"}), 401);
        }
        let pending = db.prepare("SELECT handle FROM atproto_signup_requests WHERE account_id=?1 AND expires_at>CURRENT_TIMESTAMP")
            .bind_refs([&D1Type::Text(&account.id)])?.first::<String>(Some("handle")).await?;
        if pending.as_deref() != Some(label) {
            return reply(json!({"error":"AccountAlreadyExists"}), 409);
        }
        if account.email_verified_at.is_none() {
            return reply(json!({"error":"EmailVerificationRequired"}), 400);
        }
        if let Some(code) = &input.invite_code
            && !super::account_invites::redeem(env, code, &account.atproto_did).await?
        {
            return reply(json!({"error":"InvalidInviteCode"}), 400);
        }
        let updated = db.prepare("UPDATE forum_accounts SET handle=?1 WHERE id=?2 AND NOT EXISTS(SELECT 1 FROM forum_accounts other WHERE other.handle=?1 AND other.id<>?2) AND NOT EXISTS(SELECT 1 FROM atproto_reserved_handles WHERE handle=?1)")
            .bind_refs([&D1Type::Text(label), &D1Type::Text(&account.id)])?.run().await;
        if !updated.as_ref().is_ok_and(|r| {
            r.meta()
                .ok()
                .flatten()
                .and_then(|m| m.changes)
                .is_some_and(|changes| changes > 0)
        }) {
            return reply(json!({"error":"HandleNotAvailable"}), 409);
        }
        db.prepare("DELETE FROM atproto_signup_requests WHERE account_id=?1")
            .bind_refs([&D1Type::Text(&account.id)])?
            .run()
            .await?;
        let headers = worker::Headers::new();
        headers.set("Content-Type", "application/json")?;
        if let Some(ip) = client_ip.as_deref() {
            headers.set("CF-Connecting-IP", ip)?;
        }
        if let Some(origin) = origin.as_deref() {
            headers.set("Origin", origin)?;
        }
        let mut init = worker::RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(worker::wasm_bindgen::JsValue::from_str(
                &json!({"identifier":email,"password":password}).to_string(),
            )));
        let login = worker::Request::new_with_init(
            "https://api.baudeberries.com/xrpc/com.atproto.server.createSession",
            &init,
        )?;
        return super::handle_atproto_create_session(login, env).await;
    }
    if input.age_confirmed != Some(true)
        || input.terms_accepted != Some(true)
        || input.terms_version.as_deref() != Some(super::CURRENT_TERMS_VERSION)
    {
        return reply(json!({"error":"TermsAndAgeConfirmationRequired"}), 400);
    }
    let available = db.prepare("SELECT 1 AS available WHERE NOT EXISTS(SELECT 1 FROM forum_accounts WHERE handle=?1) AND NOT EXISTS(SELECT 1 FROM atproto_signup_requests WHERE handle=?1 AND expires_at>CURRENT_TIMESTAMP)")
        .bind_refs([&D1Type::Text(label)])?.first::<Value>(None).await?;
    if available.is_none() {
        return reply(json!({"error":"HandleNotAvailable"}), 409);
    }
    let base = super::configured_base_url(env, "PUBLIC_SITE_URL")?;
    let body = json!({
        "email":email, "password":password,
        "displayName":input.display_name.as_deref().unwrap_or(label),
        "confirmationSubject":"Confirme seu e-mail no Baú de Berries",
        "confirmationBody":"Confirme sua conta no Baú de Berries: {verificationUrl}",
        "ageConfirmed":true,"termsAccepted":true,"termsVersion":super::CURRENT_TERMS_VERSION
    });
    let headers = worker::Headers::new();
    headers.set("Content-Type", "application/json")?;
    if let Some(ip) = client_ip.as_deref() {
        headers.set("CF-Connecting-IP", ip)?;
    }
    headers.set("Origin", &base)?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(worker::wasm_bindgen::JsValue::from_str(
            &body.to_string(),
        )));
    let registration =
        worker::Request::new_with_init("https://api.baudeberries.com/auth/email/register", &init)?;
    let mut response = super::register_email_account(registration, env).await?;
    if response.status_code() != 200 {
        return reply(json!({"error":"RegistrationFailed"}), 502);
    }
    // Bind only the account whose password was supplied to the pending signup.
    let row = db.prepare("SELECT id,password_hash FROM forum_accounts WHERE provider='email' AND email=?1 AND email_verified_at IS NULL")
        .bind_refs([&D1Type::Text(&email)])?.first::<Value>(None).await?;
    let Some(row) = row else {
        return reply(json!({"error":"RegistrationFailed"}), 409);
    };
    let Some(id) = row["id"].as_str() else {
        return reply(json!({"error":"RegistrationFailed"}), 502);
    };
    if !row["password_hash"]
        .as_str()
        .is_some_and(|hash| crate::account_auth::verify_password(password, hash))
    {
        return reply(json!({"error":"RegistrationFailed"}), 409);
    }
    let saved = db.prepare("INSERT INTO atproto_signup_requests(account_id,handle,expires_at) VALUES (?1,?2,datetime('now','+24 hours')) ON CONFLICT(account_id) DO UPDATE SET handle=excluded.handle,expires_at=excluded.expires_at")
        .bind_refs([&D1Type::Text(id),&D1Type::Text(label)])?.run().await;
    if saved.is_err() {
        return reply(json!({"error":"HandleNotAvailable"}), 409);
    }
    if let Some(code) = &input.invite_code {
        let did = db
            .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
            .bind_refs([&D1Type::Text(id)])?
            .first::<String>(Some("atproto_did"))
            .await?;
        if let Some(did) = did
            && !super::account_invites::redeem(env, code, &did).await?
        {
            return reply(json!({"error":"InvalidInviteCode"}), 400);
        }
    }
    let local: Value = if super::is_local(env) {
        response.json().await.unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    let mut error = json!({"error":"EmailVerificationRequired"});
    if super::is_local(env) {
        error["localVerifyUrl"] = local["localVerifyUrl"].clone();
    }
    reply(error, 400)
}

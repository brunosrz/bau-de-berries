//! Managed social handles. The account ID and DID remain stable across changes.
pub(super) fn managed_label(handle: &str) -> Option<&str> {
    let label = handle.strip_suffix(".social.baudeberries.com")?;
    if !(3..=63).contains(&label.len())
        || !label
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || label.starts_with('-')
        || label.ends_with('-')
        || [
            "admin",
            "api",
            "www",
            "support",
            "root",
            "moderator",
            "mail",
        ]
        .contains(&label)
    {
        return None;
    }
    Some(label)
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn update(
    mut request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
    let reply = |value: Value, status| {
        super::api_cors_response(
            Response::from_json(&value)?.with_status(status),
            origin.as_deref(),
        )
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
    let Some(token) = super::bearer_token(&request)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(session) =
        super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let permitted = if token.starts_with("bdbat_") {
        let hash = super::hash_token(&token);
        let grant = env.d1("DB")?
            .prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(super::unix_timestamp() as i32)])?
            .first::<super::atproto_oauth_worker::ResourceGrant>(None).await?;
        grant.is_some_and(|g| crate::atproto_oauth::permits_identity(&g.scope, "handle"))
    } else {
        session.privileged == 1 && session.app_password_id.is_none()
    };
    if session.status != "active" || !permitted {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 1024 {
        return reply(json!({"error":"PayloadTooLarge"}), 413);
    }
    let input: Value = match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(_) => return reply(json!({"error":"InvalidRequest"}), 400),
    };
    let Some(label) = input["handle"].as_str().and_then(managed_label) else {
        return reply(json!({"error":"InvalidHandle"}), 400);
    };
    let db = env.d1("DB")?;
    let result = db.prepare("UPDATE forum_accounts SET handle=?1 WHERE id=?2 AND status='active' AND NOT EXISTS(SELECT 1 FROM forum_accounts other WHERE other.handle=?1 AND other.id<>?2) AND NOT EXISTS(SELECT 1 FROM atproto_reserved_handles WHERE handle=?1)")
        .bind_refs([&D1Type::Text(label), &D1Type::Text(&session.account_id)])?.run().await?;
    if result
        .meta()?
        .and_then(|m| m.changes)
        .is_none_or(|changes| changes == 0)
    {
        return reply(json!({"error":"HandleNotAvailable"}), 409);
    }
    reply(json!({}), 200)
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn resolve_host(
    request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use worker::{D1Type, Method, Response};
    if request.method() != Method::Get {
        return Response::error("Method not allowed", 405);
    }
    let host = request.url()?.host_str().unwrap_or("").to_owned();
    let Some(label) = managed_label(&host) else {
        return Response::error("Not found", 404);
    };
    let row = env
        .d1("DB")?
        .prepare("SELECT atproto_did FROM forum_accounts WHERE handle=?1 AND status='active'")
        .bind_refs([&D1Type::Text(label)])?
        .first::<serde_json::Value>(None)
        .await?;
    let Some(did) = row.as_ref().and_then(|r| r["atproto_did"].as_str()) else {
        return Response::error("Not found", 404);
    };
    let mut response = Response::ok(did)?;
    response
        .headers_mut()
        .set("Content-Type", "text/plain; charset=utf-8")?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::managed_label;
    #[test]
    fn validates_managed_namespace() {
        assert_eq!(
            managed_label("alice-2.social.baudeberries.com"),
            Some("alice-2")
        );
        for invalid in [
            "admin.social.baudeberries.com",
            "a.social.baudeberries.com",
            "-alice.social.baudeberries.com",
            "alice.other.social.baudeberries.com",
            "Alice.social.baudeberries.com",
            "alice.example.com",
        ] {
            assert_eq!(managed_label(invalid), None);
        }
    }
}

/// Return the public DID credentials recommended when migrating to this PDS.
#[cfg(target_arch = "wasm32")]
pub(super) async fn recommended_credentials(
    request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::json;
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
    let reply = |value: serde_json::Value, status| {
        super::api_cors_response(
            Response::from_json(&value)?.with_status(status),
            origin.as_deref(),
        )
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(session) =
        super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    #[derive(serde::Deserialize)]
    struct Account {
        atproto_did: String,
        handle: String,
    }
    let account = env
        .d1("DB")?
        .prepare("SELECT atproto_did,handle FROM forum_accounts WHERE id=?1 AND status='active'")
        .bind_refs([&D1Type::Text(&session.account_id)])?
        .first::<Account>(None)
        .await?;
    let Some(account) = account else {
        return reply(json!({"error":"AccountDeactivated"}), 403);
    };
    let key = super::atproto_repository_signing_key(env, &account.atproto_did)?;
    let mut result = json!({
        "alsoKnownAs": [format!("at://{}.social.baudeberries.com", account.handle)],
        "verificationMethods": {"atproto": format!("did:key:{}", super::repository_public_key_multibase(&key))},
        "services": {"atproto_pds": {"type":"AtprotoPersonalDataServer","endpoint":"https://api.baudeberries.com"}}
    });
    // Offer the account's protected rotation key when PLC provisioning is configured.
    if session.privileged == 1
        && session.app_password_id.is_none()
        && let Some(rotation) =
            super::atproto_plc_worker::account_rotation_key(env, &session.account_id)?
    {
        result["rotationKeys"] = json!([format!(
            "did:key:{}",
            super::repository_public_key_multibase(&rotation)
        )]);
    }
    let kem = super::atproto_space_kem_key(env, &account.atproto_did)?;
    result["verificationMethods"]["atproto_kem"] =
        json!(crate::atproto_space_kem::public_did(&kem.public_key()));
    reply(result, 200)
}

/// Check availability within the managed namespace without exposing account details.
#[cfg(target_arch = "wasm32")]
pub(super) async fn availability(
    request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
    let reply = |value: Value, status| {
        super::api_cors_response(
            Response::from_json(&value)?.with_status(status),
            origin.as_deref(),
        )
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return reply(json!({"error":"RateLimitExceeded"}), 429);
    }
    let pairs: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    if pairs
        .get("email")
        .is_some_and(|e| crate::account_auth::normalize_email(e).is_none())
    {
        return reply(json!({"error":"InvalidEmail"}), 400);
    }
    let Some(handle) = pairs.get("handle").filter(|h| h.len() <= 253) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(label) = managed_label(handle) else {
        return reply(json!({"error":"InvalidHandle"}), 400);
    };
    let db = env.d1("DB")?;
    let existing: Option<String> = db
        .prepare("SELECT handle FROM forum_accounts WHERE handle=?1 UNION ALL SELECT handle FROM atproto_reserved_handles WHERE handle=?1")
        .bind_refs([&D1Type::Text(label)])?
        .first(Some("handle"))
        .await?;
    let result = if existing.is_none() {
        json!({"$type":"com.atproto.temp.checkHandleAvailability#resultAvailable"})
    } else {
        let base = label
            .chars()
            .take(56)
            .collect::<String>()
            .trim_end_matches('-')
            .to_owned();
        let candidates: Vec<_> = (2..=12).map(|n| format!("{base}-{n}")).collect();
        let encoded = json!(candidates).to_string();
        let used = db.prepare("SELECT handle FROM forum_accounts WHERE handle IN (SELECT value FROM json_each(?1)) UNION ALL SELECT handle FROM atproto_reserved_handles WHERE handle IN (SELECT value FROM json_each(?1))")
            .bind_refs([&D1Type::Text(&encoded)])?.all().await?.results::<Value>()?;
        let suggestions: Vec<_> = candidates.into_iter()
            .filter(|candidate| !used.iter().any(|r| r["handle"] == *candidate))
            .take(5).map(|candidate| json!({"handle":format!("{candidate}.social.baudeberries.com"),"method":"numericSuffix"})).collect();
        json!({"$type":"com.atproto.temp.checkHandleAvailability#resultUnavailable","suggestions":suggestions})
    };
    reply(json!({"handle":handle,"result":result}), 200)
}

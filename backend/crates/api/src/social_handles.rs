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

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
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
    match change(env, &session.account_id, label, None).await? {
        Change::Done => (),
        Change::Unavailable => return reply(json!({"error":"HandleNotAvailable"}), 409),
        Change::Pending => return reply(json!({"error":"DirectoryUpdatePending"}), 503),
    }
    reply(json!({}), 200)
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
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

/// Return the public DID credentials recommended when migrating to this PDS.
#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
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
            super::plc_provisioning::account_rotation_key(env, &session.account_id)?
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
#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn availability(
    request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{Method, Response};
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
    let result = availability_result(env, handle, label).await?;
    reply(result, 200)
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) enum Change {
    Done,
    Unavailable,
    Pending,
}

/// Publish the signed directory operation before changing the local handle.
/// The reservation and operation survive a worker restart.
#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn availability_result(
    env: &worker::Env,
    handle: &str,
    label: &str,
) -> worker::Result<serde_json::Value> {
    use serde_json::{Value, json};
    use worker::D1Type;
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
    Ok(json!({"handle": handle, "result": result}))
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn change(
    env: &worker::Env,
    account_id: &str,
    label: &str,
    actor: Option<&str>,
) -> worker::Result<Change> {
    use worker::D1Type;
    #[derive(serde::Deserialize)]
    struct Account {
        atproto_did: String,
        handle: String,
    }
    let db = env.d1("DB")?;
    let account = db
        .prepare("SELECT atproto_did,handle FROM forum_accounts WHERE id=?1 AND status='active'")
        .bind_refs([&D1Type::Text(account_id)])?
        .first::<Account>(None)
        .await?;
    let Some(account) = account else {
        return Ok(Change::Unavailable);
    };
    if account.handle == label {
        return Ok(Change::Done);
    }
    let operation = if account.atproto_did.starts_with("did:plc:") {
        let Some((mut op, head)) =
            super::plc_provisioning::current_chain(&account.atproto_did).await
        else {
            return Ok(Change::Pending);
        };
        let Some(rotation) = super::plc_provisioning::account_rotation_key(env, account_id)? else {
            return Ok(Change::Pending);
        };
        let repo = super::atproto_repository_signing_key(env, &account.atproto_did)?;
        if !super::plc_provisioning::permitted_update(
            &op,
            &account.atproto_did,
            &account.handle,
            &repo,
            &rotation,
        ) {
            return Ok(Change::Pending);
        }
        let old = format!("at://{}.social.baudeberries.com", account.handle);
        let new = format!("at://{label}.social.baudeberries.com");
        op.also_known_as
            .retain(|alias| alias != &old && alias != &new);
        op.also_known_as.insert(0, new);
        op.prev = Some(head);
        op.sig = None;
        let signed = crate::atproto_plc::sign_operation(op, &rotation)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        Some(serde_json::to_string(&signed).map_err(|e| worker::Error::RustError(e.to_string()))?)
    } else if account.atproto_did == format!("did:web:api.baudeberries.com:users:{account_id}") {
        None
    } else {
        return Ok(Change::Unavailable);
    };
    let inserted = db.prepare("INSERT OR IGNORE INTO atproto_handle_updates(account_id,did,handle,operation_json,actor_account_id) SELECT ?1,?2,?3,?4,?5 WHERE NOT EXISTS(SELECT 1 FROM forum_accounts WHERE handle=?3 AND id<>?1) AND NOT EXISTS(SELECT 1 FROM atproto_reserved_handles WHERE handle=?3) AND NOT EXISTS(SELECT 1 FROM atproto_plc_jobs WHERE account_id=?1 AND stage<>'complete')")
        .bind_refs([&D1Type::Text(account_id), &D1Type::Text(&account.atproto_did), &D1Type::Text(label),
            &operation.as_deref().map(D1Type::Text).unwrap_or(D1Type::Null),
            &actor.map(D1Type::Text).unwrap_or(D1Type::Null)])?.run().await?;
    if inserted.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        let same = db
            .prepare(
                "SELECT 1 AS found FROM atproto_handle_updates WHERE account_id=?1 AND handle=?2",
            )
            .bind_refs([&D1Type::Text(account_id), &D1Type::Text(label)])?
            .first::<serde_json::Value>(None)
            .await?
            .is_some();
        if !same {
            return Ok(Change::Unavailable);
        }
    }
    process_one(env, Some(account_id)).await?;
    let done = db
        .prepare("SELECT 1 AS found FROM forum_accounts WHERE id=?1 AND handle=?2")
        .bind_refs([&D1Type::Text(account_id), &D1Type::Text(label)])?
        .first::<serde_json::Value>(None)
        .await?
        .is_some();
    Ok(if done { Change::Done } else { Change::Pending })
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
async fn process_one(env: &worker::Env, account: Option<&str>) -> worker::Result<()> {
    use worker::D1Type;
    #[derive(serde::Deserialize)]
    struct Job {
        account_id: String,
        did: String,
        handle: String,
        operation_json: Option<String>,
        actor_account_id: Option<String>,
    }
    let db = env.d1("DB")?;
    let job = db.prepare("UPDATE atproto_handle_updates SET lease_until=unixepoch()+300 WHERE account_id=(SELECT u.account_id FROM atproto_handle_updates u JOIN forum_accounts a ON a.id=u.account_id AND a.atproto_did=u.did AND a.status='active' WHERE u.lease_until<=unixepoch() AND u.next_attempt_at<=unixepoch() AND (?1 IS NULL OR u.account_id=?1) ORDER BY u.next_attempt_at,u.account_id LIMIT 1) RETURNING account_id,did,handle,operation_json,actor_account_id")
        .bind_refs([&account.map(D1Type::Text).unwrap_or(D1Type::Null)])?.first::<Job>(None).await?;
    let Some(job) = job else { return Ok(()) };
    if let Some(operation) = &job.operation_json
        && !super::plc_provisioning::publish(&job.did, operation).await
    {
        db.prepare("UPDATE atproto_handle_updates SET attempts=attempts+1,lease_until=0,next_attempt_at=unixepoch()+MIN(86400,60*(1 << MIN(attempts,10))) WHERE account_id=?1")
            .bind_refs([&D1Type::Text(&job.account_id)])?.run().await?;
        return Ok(());
    }
    let audit_id = uuid::Uuid::new_v4().to_string();
    db.batch(vec![
        db.prepare("UPDATE forum_accounts SET handle=?1 WHERE id=?2 AND atproto_did=?3 AND status='active'")
            .bind_refs([&D1Type::Text(&job.handle), &D1Type::Text(&job.account_id), &D1Type::Text(&job.did)])?,
        db.prepare("INSERT INTO atproto_admin_audit(id,actor_account_id,target_did,action) SELECT ?1,?2,?3,'updateAccountHandle' WHERE ?2 IS NOT NULL AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?4 AND handle=?5 AND atproto_did=?3)")
            .bind_refs([&D1Type::Text(&audit_id), &job.actor_account_id.as_deref().map(D1Type::Text).unwrap_or(D1Type::Null), &D1Type::Text(&job.did), &D1Type::Text(&job.account_id), &D1Type::Text(&job.handle)])?,
        db.prepare("DELETE FROM atproto_handle_updates WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND handle=?2 AND atproto_did=?3)")
            .bind_refs([&D1Type::Text(&job.account_id), &D1Type::Text(&job.handle), &D1Type::Text(&job.did)])?,
    ]).await?;
    Ok(())
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn process_updates(env: &worker::Env) -> worker::Result<()> {
    process_one(env, None).await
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

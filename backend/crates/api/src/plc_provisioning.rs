//! Explicit PLC provisioning for accounts without repository history.
use crate::atproto_crypto::{derive_repository_signing_key, repository_public_key_multibase};
use crate::atproto_plc::{self as plc, Operation, Service};
use k256::ecdsa::SigningKey;
use std::collections::BTreeMap;

struct Provision {
    did: String,
    genesis: Operation,
    update: Operation,
}

/// The genesis key cannot depend on the DID it creates. The second operation
/// installs the repository key derived from the resulting DID.
fn build_provision(
    handle: &str,
    genesis_key: &SigningKey,
    rotation_key: &SigningKey,
    repo_master: &[u8],
) -> Result<Provision, String> {
    let rotation = format!("did:key:{}", repository_public_key_multibase(rotation_key));
    let genesis = Operation {
        kind: "plc_operation".into(),
        rotation_keys: vec![rotation],
        verification_methods: BTreeMap::from([(
            "atproto".into(),
            format!("did:key:{}", repository_public_key_multibase(genesis_key)),
        )]),
        also_known_as: vec![format!("at://{handle}")],
        services: BTreeMap::from([(
            "atproto_pds".into(),
            Service {
                kind: "AtprotoPersonalDataServer".into(),
                endpoint: "https://api.baudeberries.com".into(),
            },
        )]),
        prev: None,
        sig: None,
    };
    let genesis = plc::sign_operation(genesis, rotation_key).map_err(|e| e.to_string())?;
    let did = plc::genesis_did(&genesis).map_err(|e| e.to_string())?;
    let key = derive_repository_signing_key(repo_master, &did).map_err(|e| e.to_string())?;
    let mut update = genesis.clone();
    update.prev = Some(plc::operation_cid(&genesis).map_err(|e| e.to_string())?);
    update.sig = None;
    update.verification_methods.insert(
        "atproto".into(),
        format!("did:key:{}", repository_public_key_multibase(&key)),
    );
    let kem = crate::atproto_space_kem::derive_kem_key(repo_master, &did)
        .ok_or("could not derive space KEM key")?;
    update.verification_methods.insert(
        "atproto_kem".into(),
        crate::atproto_space_kem::public_did(&kem.public_key()),
    );
    let update = plc::sign_operation(update, rotation_key).map_err(|e| e.to_string())?;
    plc::verify_chain(&did, &[genesis.clone(), update.clone()]).map_err(|e| e.to_string())?;
    Ok(Provision {
        did,
        genesis,
        update,
    })
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn enqueue(
    request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::json;
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
    let reply = |body, status| {
        super::api_cors_response(
            Response::from_json(&body)?.with_status(status),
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
    if !env
        .var("APP_ENV")
        .is_ok_and(|v| v.to_string() == "production")
    {
        return reply(json!({"error":"ProvisioningUnavailable"}), 503);
    }
    if !super::rate_limit_allowed(&request, env).await {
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
    if session.privileged != 1
        || session.app_password_id.is_some()
        || session.status != "active"
        || session.email_verified_at.is_none()
    {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let (Ok(rotation), Ok(repo)) = (
        env.secret("ATPROTO_PLC_ROTATION_SECRET"),
        env.secret("ATPROTO_REPO_SIGNING_SECRET"),
    ) else {
        return reply(json!({"error":"ProvisioningUnavailable"}), 503);
    };
    let rotation = rotation.to_string();
    let repo = repo.to_string();
    if rotation.len() < 32 || repo.len() < 32 || rotation == repo {
        return reply(json!({"error":"ProvisioningUnavailable"}), 503);
    }
    let label = format!(
        "did:web:api.baudeberries.com:plc-rotation:{}",
        session.account_id
    );
    let rotation_key = derive_repository_signing_key(rotation.as_bytes(), &label)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let genesis_key = derive_repository_signing_key(repo.as_bytes(), &session.atproto_did)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let handle = format!("{}.social.baudeberries.com", session.handle);
    let provision = build_provision(&handle, &genesis_key, &rotation_key, repo.as_bytes())
        .map_err(worker::Error::RustError)?;
    let genesis = serde_json::to_string(&provision.genesis)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let update = serde_json::to_string(&provision.update)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let db = env.d1("DB")?;
    // The INSERT and the write-blocking trigger serialize provisioning against
    // repository commits. Existing identities with history cannot be replaced.
    let inserted = db.prepare("INSERT INTO atproto_plc_jobs(account_id,original_did,did,genesis_json,update_json) SELECT id,atproto_did,?1,?2,?3 FROM forum_accounts a WHERE id=?4 AND atproto_did=?5 AND status='active' AND atproto_did LIKE 'did:web:api.baudeberries.com:users:%' AND NOT EXISTS(SELECT 1 FROM atproto_repo_events WHERE account_id=a.id) AND NOT EXISTS(SELECT 1 FROM atproto_repo_records WHERE account_id=a.id) AND NOT EXISTS(SELECT 1 FROM atproto_plc_jobs WHERE account_id=a.id)")
        .bind_refs([&D1Type::Text(&provision.did),&D1Type::Text(&genesis),&D1Type::Text(&update),&D1Type::Text(&session.account_id),&D1Type::Text(&session.atproto_did)])?.run().await?;
    if inserted.meta()?.and_then(|m| m.changes) != Some(1) {
        return reply(json!({"error":"IdentityNotEligible"}), 409);
    }
    reply(json!({"did":provision.did,"status":"pending"}), 202)
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn publish(did: &str, operation: &str) -> bool {
    use worker::{Method, Request, RequestInit};
    let url = format!("https://plc.directory/{did}");
    let headers = worker::Headers::new();
    if headers.set("Content-Type", "application/json").is_err() {
        return false;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(worker::RequestRedirect::Manual)
        .with_body(Some(worker::wasm_bindgen::JsValue::from_str(operation)));
    if let Ok(request) = Request::new_with_init(&url, &init)
        && let Ok(response) = worker::Fetch::Request(request).send().await
        && (200..300).contains(&response.status_code())
    {
        return true;
    }
    // A previous attempt may have succeeded before the worker lost its response.
    let Ok(expected) = serde_json::from_str::<plc::Operation>(operation) else {
        return false;
    };
    let Ok(expected) = plc::operation_cid(&expected) else {
        return false;
    };
    let Some(bytes) =
        super::atproto_federation::fetch_bytes(&format!("{url}/log"), 1_048_576).await
    else {
        return false;
    };
    let Ok(log) = serde_json::from_slice::<Vec<plc::Operation>>(&bytes) else {
        return false;
    };
    log.iter()
        .any(|op| plc::operation_cid(op).is_ok_and(|cid| cid == expected))
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn process(env: &worker::Env) -> worker::Result<()> {
    use serde::Deserialize;
    use worker::D1Type;
    #[derive(Deserialize)]
    struct Job {
        account_id: String,
        original_did: String,
        did: String,
        genesis_json: String,
        update_json: String,
        stage: String,
    }
    if !env
        .var("APP_ENV")
        .is_ok_and(|v| v.to_string() == "production")
        || env.secret("ATPROTO_PLC_ROTATION_SECRET").is_err()
    {
        return Ok(());
    }
    let db = env.d1("DB")?;
    let job = db.prepare("UPDATE atproto_plc_jobs SET lease_until=unixepoch()+300 WHERE account_id=(SELECT account_id FROM atproto_plc_jobs WHERE stage<>'complete' AND lease_until<=unixepoch() AND next_attempt_at<=unixepoch() AND EXISTS(SELECT 1 FROM forum_accounts a WHERE a.id=account_id AND a.status='active' AND a.atproto_did=original_did) ORDER BY next_attempt_at,account_id LIMIT 1) RETURNING account_id,original_did,did,genesis_json,update_json,stage")
        .first::<Job>(None).await?;
    let Some(job) = job else { return Ok(()) };
    let operation = if job.stage == "genesis" {
        &job.genesis_json
    } else {
        &job.update_json
    };
    if !publish(&job.did, operation).await {
        db.prepare("UPDATE atproto_plc_jobs SET attempts=attempts+1,lease_until=0,next_attempt_at=unixepoch()+MIN(86400,60*(1 << MIN(attempts,10))) WHERE account_id=?1")
            .bind_refs([&D1Type::Text(&job.account_id)])?.run().await?;
        return Ok(());
    }
    if job.stage == "genesis" {
        db.prepare("UPDATE atproto_plc_jobs SET stage='update',lease_until=0,next_attempt_at=0,attempts=0 WHERE account_id=?1 AND stage='genesis'")
            .bind_refs([&D1Type::Text(&job.account_id)])?.run().await?;
    } else {
        db.batch(vec![
            db.prepare("UPDATE forum_accounts SET atproto_did=?1 WHERE id=?2 AND atproto_did=?3 AND status='active'")
                .bind_refs([&D1Type::Text(&job.did),&D1Type::Text(&job.account_id),&D1Type::Text(&job.original_did)])?,
            db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND revoked_at IS NULL")
                .bind_refs([&D1Type::Text(&job.account_id)])?,
            db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1")
                .bind_refs([&D1Type::Text(&job.account_id)])?,
            db.prepare("UPDATE atproto_oauth_requests SET consumed=1 WHERE account_id=?1")
                .bind_refs([&D1Type::Text(&job.account_id)])?,
            db.prepare("UPDATE atproto_plc_jobs SET stage='complete',lease_until=0 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND atproto_did=?2)")
                .bind_refs([&D1Type::Text(&job.account_id),&D1Type::Text(&job.did)])?,
        ]).await?;
    }
    Ok(())
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn current_chain(did: &str) -> Option<(Operation, String)> {
    if !did.starts_with("did:plc:") || crate::atproto_data::document_url(did).is_none() {
        return None;
    }
    let bytes = super::atproto_federation::fetch_bytes(
        &format!("https://plc.directory/{did}/log/audit"),
        1_048_576,
    )
    .await?;
    let audit: Vec<plc::AuditEntry> = serde_json::from_slice(&bytes).ok()?;
    let chain = plc::verify_audit(did, &audit).ok()?;
    let last = chain.last()?.clone();
    if last.kind == "plc_tombstone" {
        return None;
    }
    let cid = audit
        .iter()
        .rev()
        .find(|entry| !entry.nullified)?
        .cid
        .clone();
    Some((last, cid))
}

pub(super) fn permitted_update(
    op: &Operation,
    did: &str,
    handle: &str,
    repo: &SigningKey,
    rotation: &SigningKey,
) -> bool {
    let signing = format!("did:key:{}", repository_public_key_multibase(repo));
    let rot = format!("did:key:{}", repository_public_key_multibase(rotation));
    op.verification_methods.get("atproto") == Some(&signing)
        && op.rotation_keys.contains(&rot)
        && op
            .also_known_as
            .contains(&format!("at://{handle}.social.baudeberries.com"))
        && op.services.get("atproto_pds").is_some_and(|s| {
            s.kind == "AtprotoPersonalDataServer" && s.endpoint == "https://api.baudeberries.com"
        })
        && did.starts_with("did:plc:")
}

/// Validate an imported operation against the current PLC head and our hosted keys.
#[allow(clippy::too_many_arguments)]
pub(super) fn valid_migration(
    op: &Operation,
    last: &Operation,
    head: &str,
    did: &str,
    handle: &str,
    repo: &SigningKey,
    rotation: &SigningKey,
    kem_public: &str,
) -> bool {
    permitted_update(op, did, handle, repo, rotation)
        && op
            .verification_methods
            .get("atproto_kem")
            .is_none_or(|key| key == kem_public)
        && op.prev.as_deref() == Some(head)
        && last
            .rotation_keys
            .iter()
            .any(|key| plc::verify_operation(op, key).is_ok())
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn identity_operation(
    mut request: worker::Request,
    env: &worker::Env,
    method: &str,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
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
    if !env
        .var("APP_ENV")
        .is_ok_and(|v| v.to_string() == "production")
    {
        return reply(json!({"error":"ProvisioningUnavailable"}), 503);
    }
    if !super::rate_limit_allowed(&request, env).await {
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
    if session.privileged != 1
        || session.app_password_id.is_some()
        || session.status != "active"
        || session.email_verified_at.is_none()
        || !session.atproto_did.starts_with("did:plc:")
    {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let (Ok(secret), Ok(repo_secret)) = (
        env.secret("ATPROTO_PLC_ROTATION_SECRET"),
        env.secret("ATPROTO_REPO_SIGNING_SECRET"),
    ) else {
        return reply(json!({"error":"ProvisioningUnavailable"}), 503);
    };
    let secret = secret.to_string();
    let repo_secret = repo_secret.to_string();
    if secret.len() < 32 || repo_secret.len() < 32 || secret == repo_secret {
        return reply(json!({"error":"ProvisioningUnavailable"}), 503);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 16_384 {
        return reply(json!({"error":"PayloadTooLarge"}), 413);
    }
    let input: Value = if bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => return reply(json!({"error":"InvalidRequest"}), 400),
        }
    };
    let db = env.d1("DB")?;
    if method == "requestPlcOperationSignature" {
        let Some(email) = session.email.as_deref() else {
            return reply(json!({"error":"EmailNotFound"}), 400);
        };
        let token = super::new_token();
        let hash = super::hash_token(&token);
        db.batch(vec![
            db.prepare("DELETE FROM atproto_plc_challenges WHERE account_id=?1 OR expires_at<=CURRENT_TIMESTAMP")
                .bind_refs([&D1Type::Text(&session.account_id)])?,
            db.prepare("INSERT INTO atproto_plc_challenges(account_id,token_hash,email,expires_at) VALUES (?1,?2,?3,datetime('now','+15 minutes'))")
                .bind_refs([&D1Type::Text(&session.account_id),&D1Type::Text(&hash),&D1Type::Text(email)])?,
        ]).await?;
        let sent = async {
            let from = env.var("EMAIL_FROM")?.to_string();
            let key = env.secret("RESEND_API_KEY")?.to_string();
            let headers = worker::Headers::new();
            headers.set("Authorization", &format!("Bearer {key}"))?;
            headers.set("Content-Type", "application/json")?;
            headers.set("Idempotency-Key", &hash)?;
            let text = format!("Seu código para assinar uma operação de identidade é {token}. Ele expira em 15 minutos.");
            let html = format!("<p>Seu código para assinar uma operação de identidade é <strong>{token}</strong>.</p><p>Ele expira em 15 minutos.</p>");
            let body = crate::resend_confirmation_payload(&from, email, "Confirmação de identidade do Baú de Berries", &text, &html);
            let mut init = worker::RequestInit::new();
            init.with_method(Method::Post).with_headers(headers)
                .with_body(Some(worker::wasm_bindgen::JsValue::from_str(&body.to_string())));
            let request = worker::Request::new_with_init("https://api.resend.com/emails", &init)?;
            let response = worker::Fetch::Request(request).send().await?;
            Ok::<bool, worker::Error>(crate::resend_request_succeeded(response.status_code()))
        }.await.unwrap_or(false);
        if !sent {
            db.prepare("DELETE FROM atproto_plc_challenges WHERE token_hash=?1")
                .bind_refs([&D1Type::Text(&hash)])?
                .run()
                .await?;
            return reply(json!({"error":"EmailDeliveryFailed"}), 502);
        }
        return reply(json!({}), 200);
    }
    let Some((last, last_cid)) = current_chain(&session.atproto_did).await else {
        return reply(json!({"error":"DirectoryUnavailable"}), 502);
    };
    let label = format!(
        "did:web:api.baudeberries.com:plc-rotation:{}",
        session.account_id
    );
    let rotation = derive_repository_signing_key(secret.as_bytes(), &label)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let repo = derive_repository_signing_key(repo_secret.as_bytes(), &session.atproto_did)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    if method == "signPlcOperation" {
        let Some(token) = input["token"]
            .as_str()
            .filter(|v| (32..=128).contains(&v.len()))
        else {
            return reply(json!({"error":"TokenRequired"}), 400);
        };
        let mut op = last.clone();
        op.sig = None;
        op.prev = Some(last_cid.clone());
        for field in [
            "rotationKeys",
            "verificationMethods",
            "alsoKnownAs",
            "services",
        ] {
            if let Some(value) = input.get(field) {
                let mut encoded = serde_json::to_value(&op)
                    .map_err(|e| worker::Error::RustError(e.to_string()))?;
                encoded[field] = value.clone();
                let Ok(updated) = serde_json::from_value::<Operation>(encoded) else {
                    return reply(json!({"error":"InvalidRequest"}), 400);
                };
                op = updated;
            }
        }
        if !permitted_update(&op, &session.atproto_did, &session.handle, &repo, &rotation)
            || !last.rotation_keys.contains(&format!(
                "did:key:{}",
                repository_public_key_multibase(&rotation)
            ))
        {
            return reply(json!({"error":"InvalidOperation"}), 400);
        }
        let Ok(signed) = plc::sign_operation(op, &rotation) else {
            return reply(json!({"error":"InvalidOperation"}), 400);
        };
        let hash = super::hash_token(token);
        let consumed = db.prepare("DELETE FROM atproto_plc_challenges WHERE account_id=?1 AND token_hash=?2 AND email=?3 AND expires_at>CURRENT_TIMESTAMP RETURNING account_id")
            .bind_refs([&D1Type::Text(&session.account_id),&D1Type::Text(&hash),&D1Type::Text(session.email.as_deref().unwrap_or(""))])?.first::<Value>(None).await?;
        if consumed.is_none() {
            return reply(json!({"error":"InvalidToken"}), 400);
        }
        return reply(json!({"operation":signed}), 200);
    }
    let Some(value) = input.get("operation") else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Ok(op) = serde_json::from_value::<Operation>(value.clone()) else {
        return reply(json!({"error":"InvalidOperation"}), 400);
    };
    if !permitted_update(&op, &session.atproto_did, &session.handle, &repo, &rotation)
        || op.prev.as_deref() != Some(last_cid.as_str())
        || !last
            .rotation_keys
            .iter()
            .any(|key| plc::verify_operation(&op, key).is_ok())
    {
        return reply(json!({"error":"InvalidOperation"}), 400);
    }
    if !publish(&session.atproto_did, &value.to_string()).await {
        return reply(json!({"error":"DirectoryUpdateFailed"}), 502);
    }
    reply(json!({}), 200)
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) fn account_rotation_key(
    env: &worker::Env,
    account_id: &str,
) -> worker::Result<Option<SigningKey>> {
    let Ok(secret) = env.secret("ATPROTO_PLC_ROTATION_SECRET") else {
        return Ok(None);
    };
    let secret = secret.to_string();
    let label = format!("did:web:api.baudeberries.com:plc-rotation:{account_id}");
    Ok(derive_repository_signing_key(secret.as_bytes(), &label).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_validates_head_owner_and_hosted_keys() {
        let owner = SigningKey::from_slice(&[1; 32]).unwrap();
        let rotation = SigningKey::from_slice(&[2; 32]).unwrap();
        let repo = SigningKey::from_slice(&[3; 32]).unwrap();
        let public = |key: &SigningKey| format!("did:key:{}", repository_public_key_multibase(key));
        let genesis = plc::sign_operation(
            Operation {
                kind: "plc_operation".into(),
                rotation_keys: vec![public(&owner)],
                verification_methods: BTreeMap::from([("atproto".into(), public(&owner))]),
                also_known_as: vec!["at://alice.example".into()],
                services: BTreeMap::from([(
                    "atproto_pds".into(),
                    Service {
                        kind: "AtprotoPersonalDataServer".into(),
                        endpoint: "https://old.example".into(),
                    },
                )]),
                prev: None,
                sig: None,
            },
            &owner,
        )
        .unwrap();
        let did = plc::genesis_did(&genesis).unwrap();
        let head = plc::operation_cid(&genesis).unwrap();
        let mut update = genesis.clone();
        update.prev = Some(head.clone());
        update.sig = None;
        update.rotation_keys = vec![public(&rotation)];
        update
            .verification_methods
            .insert("atproto".into(), public(&repo));
        let kem = public(&rotation);
        update
            .verification_methods
            .insert("atproto_kem".into(), kem.clone());
        update.also_known_as = vec!["at://alice.social.baudeberries.com".into()];
        update.services.get_mut("atproto_pds").unwrap().endpoint =
            "https://api.baudeberries.com".into();
        let signed = plc::sign_operation(update.clone(), &owner).unwrap();
        let valid = |op: &Operation, cid: &str, kem: &str| {
            valid_migration(op, &genesis, cid, &did, "alice", &repo, &rotation, kem)
        };
        assert!(valid(&signed, &head, &kem));
        assert!(!valid(&signed, "wrong-head", &kem));
        assert!(!valid(&signed, &head, "wrong-kem"));
        let forged = plc::sign_operation(update, &repo).unwrap();
        assert!(!valid(&forged, &head, &kem));
    }

    #[test]
    fn updates_preserve_hosted_identity_and_server_keys() {
        let repo = SigningKey::from_slice(&[3; 32]).unwrap();
        let rotation = SigningKey::from_slice(&[2; 32]).unwrap();
        let provision =
            build_provision("alice.social.baudeberries.com", &repo, &rotation, &[4; 32]).unwrap();
        {
            let final_repo = derive_repository_signing_key(&[4; 32], &provision.did).unwrap();
            assert!(permitted_update(
                &provision.update,
                &provision.did,
                "alice",
                &final_repo,
                &rotation
            ));
            let mut invalid = provision.update.clone();
            invalid.rotation_keys.clear();
            assert!(!permitted_update(
                &invalid,
                &provision.did,
                "alice",
                &final_repo,
                &rotation
            ));
            assert!(!permitted_update(
                &provision.update,
                &provision.did,
                "other",
                &final_repo,
                &rotation
            ));
        }
    }

    #[test]
    fn migration_requires_current_head_authorized_rotation_and_hosted_keys() {
        let genesis = SigningKey::from_slice(&[1; 32]).unwrap();
        let rotation = SigningKey::from_slice(&[2; 32]).unwrap();
        let master = [3; 32];
        let job = build_provision(
            "alice.social.baudeberries.com",
            &genesis,
            &rotation,
            &master,
        )
        .unwrap();
        let repo = derive_repository_signing_key(&master, &job.did).unwrap();
        let head = plc::operation_cid(&job.genesis).unwrap();
        let kem = crate::atproto_space_kem::public_did(
            &crate::atproto_space_kem::derive_kem_key(&master, &job.did)
                .unwrap()
                .public_key(),
        );
        assert!(permitted_update(
            &job.update,
            &job.did,
            "alice",
            &repo,
            &rotation
        ));
        assert!(valid_migration(
            &job.update,
            &job.genesis,
            &head,
            &job.did,
            "alice",
            &repo,
            &rotation,
            &kem
        ));
        assert!(!valid_migration(
            &job.update,
            &job.genesis,
            "wrong",
            &job.did,
            "alice",
            &repo,
            &rotation,
            &kem
        ));
        assert!(!valid_migration(
            &job.update,
            &job.genesis,
            &head,
            &job.did,
            "alice",
            &repo,
            &rotation,
            "wrong"
        ));
        assert!(!permitted_update(
            &job.update,
            "did:web:example.com",
            "alice",
            &repo,
            &rotation
        ));
        assert!(!permitted_update(
            &job.update,
            &job.did,
            "bob",
            &repo,
            &rotation
        ));
        assert!(!permitted_update(
            &job.update,
            &job.did,
            "alice",
            &genesis,
            &rotation
        ));
        assert!(!permitted_update(
            &job.update,
            &job.did,
            "alice",
            &repo,
            &genesis
        ));
        let mut bad = job.update.clone();
        bad.services.clear();
        assert!(!permitted_update(&bad, &job.did, "alice", &repo, &rotation));
        let mut bad_head = job.genesis.clone();
        bad_head.rotation_keys = vec![format!(
            "did:key:{}",
            repository_public_key_multibase(&genesis)
        )];
        assert!(!valid_migration(
            &job.update,
            &bad_head,
            &head,
            &job.did,
            "alice",
            &repo,
            &rotation,
            &kem
        ));
        assert!(
            build_provision(
                "alice.social.baudeberries.com",
                &genesis,
                &rotation,
                b"short"
            )
            .is_err()
        );
    }

    #[test]
    fn provision_binds_final_repository_key_to_derived_did() {
        let genesis = SigningKey::from_slice(&[1; 32]).unwrap();
        let rotation = SigningKey::from_slice(&[2; 32]).unwrap();
        let master = [3; 32];
        let job = build_provision(
            "alice.social.baudeberries.com",
            &genesis,
            &rotation,
            &master,
        )
        .unwrap();
        plc::verify_chain(&job.did, &[job.genesis.clone(), job.update.clone()]).unwrap();
        let key = derive_repository_signing_key(&master, &job.did).unwrap();
        assert_eq!(
            job.update.verification_methods["atproto"],
            format!("did:key:{}", repository_public_key_multibase(&key))
        );
        assert_ne!(
            job.genesis.verification_methods,
            job.update.verification_methods
        );
    }
}

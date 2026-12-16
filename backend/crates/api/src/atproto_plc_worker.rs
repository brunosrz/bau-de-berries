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
    let update = plc::sign_operation(update, rotation_key).map_err(|e| e.to_string())?;
    plc::verify_chain(&did, &[genesis.clone(), update.clone()]).map_err(|e| e.to_string())?;
    Ok(Provision {
        did,
        genesis,
        update,
    })
}

#[cfg(target_arch = "wasm32")]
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
    if session.privileged != 1 || session.app_password_id.is_some() || session.status != "active" {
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

#[cfg(target_arch = "wasm32")]
async fn publish(did: &str, operation: &str) -> bool {
    use worker::{Method, Request, RequestInit};
    let url = format!("https://plc.directory/{did}");
    let headers = worker::Headers::new();
    if headers.set("Content-Type", "application/json").is_err() {
        return false;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(worker::RequestRedirect::Error)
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

#[cfg(target_arch = "wasm32")]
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

#[cfg(test)]
mod tests {
    use super::*;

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

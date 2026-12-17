//! Import an externally controlled PLC identity into an existing shared Baú account.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn reserve(mut req: Request, env: &Env, kem: bool) -> Result<Response> {
    let fail =
        |error: &str, status| Ok(Response::from_json(&json!({"error":error}))?.with_status(status));
    if req.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 4096 {
        return fail("InvalidRequest", 413);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return fail("InvalidRequest", 400);
    };
    // DID-bound keys can be recomputed without storing private material.
    let Some(did) = input["did"]
        .as_str()
        .filter(|d| d.starts_with("did:plc:") && crate::atproto_data::document_url(d).is_some())
    else {
        return fail("DidRequired", 400);
    };
    if kem {
        let key = super::atproto_space_kem_key(env, did)?;
        Response::from_json(
            &json!({"kemKey":crate::atproto_space_kem::public_did(&key.public_key())}),
        )
    } else {
        let key = super::atproto_repository_signing_key(env, did)?;
        Response::from_json(
            &json!({"signingKey":format!("did:key:{}",super::repository_public_key_multibase(&key))}),
        )
    }
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub(super) async fn enqueue(
    env: &Env,
    email: &str,
    password: &str,
    label: &str,
    did: &str,
    operation: &Value,
) -> Result<Response> {
    let fail =
        |error: &str, status| Ok(Response::from_json(&json!({"error":error}))?.with_status(status));
    if !env
        .var("APP_ENV")
        .is_ok_and(|v| v.to_string() == "production")
    {
        return fail("ProvisioningUnavailable", 503);
    }
    if !did.starts_with("did:plc:") || crate::atproto_data::document_url(did).is_none() {
        return fail("InvalidDid", 400);
    }
    let db = env.d1("DB")?;
    let account = db.prepare("SELECT id,atproto_did,password_hash FROM forum_accounts WHERE provider='email' AND email=?1 AND email_verified_at IS NOT NULL AND status='active'")
        .bind_refs([&D1Type::Text(email)])?.first::<Value>(None).await?;
    let Some(account) = account else {
        return fail("AuthenticationRequired", 401);
    };
    if !account["password_hash"]
        .as_str()
        .is_some_and(|h| crate::account_auth::verify_password(password, h))
    {
        return fail("AuthenticationRequired", 401);
    }
    let Some(id) = account["id"].as_str() else {
        return fail("InvalidRequest", 400);
    };
    let Some(original) = account["atproto_did"].as_str() else {
        return fail("InvalidRequest", 400);
    };
    if original == did {
        return Ok(Response::from_json(&json!({"did":did,"status":"complete"}))?.with_status(200));
    }
    if !original.starts_with("did:web:api.baudeberries.com:users:") {
        return fail("IdentityNotEligible", 409);
    }
    let Some(rotation) = super::plc_provisioning::account_rotation_key(env, id)? else {
        return fail("ProvisioningUnavailable", 503);
    };
    let repo = super::atproto_repository_signing_key(env, did)?;
    let Ok(op) = serde_json::from_value::<crate::atproto_plc::Operation>(operation.clone()) else {
        return fail("InvalidOperation", 400);
    };
    let Some((last, cid)) = super::plc_provisioning::current_chain(did).await else {
        return fail("DirectoryUnavailable", 502);
    };
    let kem = super::atproto_space_kem_key(env, did)?;
    let kem_public = crate::atproto_space_kem::public_did(&kem.public_key());
    if !super::plc_provisioning::valid_migration(
        &op,
        &last,
        &cid,
        did,
        label,
        &repo,
        &rotation,
        &kem_public,
    ) {
        return fail("InvalidOperation", 400);
    }
    let encoded =
        serde_json::to_string(&op).map_err(|e| worker::Error::RustError(e.to_string()))?;
    // Only migrate an empty local repository. The outbox blocks writes until publication.
    let inserted = db.prepare("INSERT INTO atproto_plc_jobs(account_id,original_did,did,genesis_json,update_json,stage) SELECT id,atproto_did,?1,?2,?2,'update' FROM forum_accounts a WHERE id=?3 AND atproto_did=?4 AND status='active' AND handle=?5 AND NOT EXISTS(SELECT 1 FROM atproto_repo_events WHERE account_id=a.id) AND NOT EXISTS(SELECT 1 FROM atproto_repo_records WHERE account_id=a.id) AND NOT EXISTS(SELECT 1 FROM atproto_plc_jobs WHERE account_id=a.id) AND NOT EXISTS(SELECT 1 FROM forum_accounts WHERE atproto_did=?1)")
        .bind_refs([&D1Type::Text(did),&D1Type::Text(&encoded),&D1Type::Text(id),&D1Type::Text(original),&D1Type::Text(label)])?.run().await?;
    if inserted.meta()?.and_then(|m| m.changes) != Some(1) {
        return fail("IdentityNotEligible", 409);
    }
    Ok(Response::from_json(&json!({"did":did,"status":"pending"}))?.with_status(202))
}

#[cfg(test)]
mod tests {
    use crate::atproto_plc::{self as plc, Operation};
    #[test]
    fn migration_requires_a_signature_from_the_previous_rotation_key() {
        use k256::ecdsa::SigningKey;
        let key = SigningKey::from_slice(&[3; 32]).unwrap();
        let other = SigningKey::from_slice(&[4; 32]).unwrap();
        let public = format!(
            "did:key:{}",
            crate::atproto_crypto::repository_public_key_multibase(&key)
        );
        let operation = Operation {
            kind: "plc_operation".into(),
            rotation_keys: vec![public.clone()],
            verification_methods: std::collections::BTreeMap::from([(
                "atproto".into(),
                public.clone(),
            )]),
            also_known_as: vec!["at://alice.social.baudeberries.com".into()],
            services: std::collections::BTreeMap::from([(
                "atproto_pds".into(),
                plc::Service {
                    kind: "AtprotoPersonalDataServer".into(),
                    endpoint: "https://api.baudeberries.com".into(),
                },
            )]),
            prev: Some("bafyreidummy".into()),
            sig: None,
        };
        let signed = plc::sign_operation(operation.clone(), &key);
        assert!(signed.is_err()); // An invalid previous CID cannot be signed.
        let mut genesis = operation;
        genesis.prev = None;
        let signed = plc::sign_operation(genesis, &other);
        assert!(signed.is_err()); // Genesis cannot be signed by an unrelated key.
    }
}

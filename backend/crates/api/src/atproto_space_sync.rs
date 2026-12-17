//! Space synchronization authorization and credential issuance.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Space {
    policy_json: String,
    policy_type: String,
    revision: String,
    authority_id: String,
}

pub(super) async fn authorize(mut req: Request, env: &Env) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    let fail = |e: &str, status| reply(json!({"error":e}), status);
    if !super::request_origin_allowed(o, env) {
        return fail("OriginNotAllowed", 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "POST, OPTIONS");
    }
    if req.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 16384 {
        return fail("InvalidRequest", 413);
    }
    let Ok(p) = serde_json::from_slice::<Value>(&bytes) else {
        return fail("InvalidRequest", 400);
    };
    let Some(uri) = p["space"].as_str() else {
        return fail("InvalidSpaceUri", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    let Some(key_id) = p["credentialKey"]
        .as_str()
        .filter(|k| crate::atproto_space_kem::parse_did(k).is_some())
    else {
        return fail("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    let account = db
        .prepare("SELECT id,status FROM forum_accounts WHERE atproto_did=?1")
        .bind_refs([&D1Type::Text(authority)])?
        .first::<Value>(None)
        .await?;
    let Some(account) = account else {
        return fail("SpaceNotFound", 400);
    };
    if account["status"] != "active" {
        return fail("RepoDeactivated", 400);
    }
    let space = db
        .prepare(
            "SELECT policy_json,policy_type,revision,authority_id FROM atproto_spaces WHERE uri=?1",
        )
        .bind_refs([&D1Type::Text(uri)])?
        .first::<Space>(None)
        .await?;
    let Some(space) = space else {
        return fail("SpaceNotFound", 400);
    };
    let policy: Value = serde_json::from_str(&space.policy_json)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let now = super::unix_timestamp();
    let mut client_id = None;
    if let Some(attestation) = p.get("clientAttestation").filter(|v| !v.is_null()) {
        let Some(token) = attestation.as_str().filter(|s| s.len() <= 8192) else {
            return fail("InvalidClientAttestation", 400);
        };
        let issuer = token
            .split('.')
            .nth(1)
            .and_then(|v| URL_SAFE_NO_PAD.decode(v).ok())
            .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
            .and_then(|v| v["iss"].as_str().map(str::to_owned));
        let Some(issuer) = issuer else {
            return fail("InvalidClientAttestation", 400);
        };
        let Some(metadata) = super::atproto_federation::fetch_bytes(&issuer, 65536)
            .await
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(|m| m["client_id"] == issuer)
        else {
            return fail("InvalidClientAttestation", 400);
        };
        let jwks = if let Some(keys) = metadata.get("jwks") {
            keys.clone()
        } else {
            let Some(uri) = metadata["jwks_uri"].as_str() else {
                return fail("InvalidClientAttestation", 400);
            };
            let Some(keys) = super::atproto_federation::fetch_bytes(uri, 65536)
                .await
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            else {
                return fail("InvalidClientAttestation", 400);
            };
            keys
        };
        let Some((_, jti)) = crate::atproto_oauth::verify_client_jwt(
            token,
            &jwks,
            &issuer,
            &format!("{authority}#atproto_pds"),
            now as i64,
            Some("atproto-client-attestation+jwt"),
        ) else {
            return fail("InvalidClientAttestation", 400);
        };
        let hash = super::hash_token(&format!("space-attestation:{issuer}:{jti}"));
        let used = db
            .prepare(
                "INSERT OR IGNORE INTO atproto_oauth_proofs(proof_hash,expires_at) VALUES (?1,?2)",
            )
            .bind_refs([&D1Type::Text(&hash), &D1Type::Integer((now + 600) as i32)])?
            .run()
            .await?;
        if used.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return fail("InvalidClientAttestation", 400);
        }
        client_id = Some(issuer);
    }
    let mut delegation = None;
    if let Some(token) = p.get("delegationToken").filter(|v| !v.is_null()) {
        let Some(token) = token.as_str() else {
            return fail("InvalidDelegationToken", 400);
        };
        // The unverified issuer is used only to locate a local key.
        let issuer = token
            .split('.')
            .nth(1)
            .and_then(|v| URL_SAFE_NO_PAD.decode(v).ok())
            .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
            .and_then(|v| v["iss"].as_str().map(str::to_owned));
        let Some(issuer) = issuer.filter(|s| s.len() <= 2048) else {
            return fail("InvalidDelegationToken", 400);
        };
        let exists = db
            .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
            .bind_refs([&D1Type::Text(&issuer)])?
            .first::<Value>(None)
            .await?
            .is_some();
        let (public_key, p256) = if exists {
            let key = super::atproto_repository_signing_key(env, &issuer)?;
            (
                key.verifying_key()
                    .to_encoded_point(true)
                    .as_bytes()
                    .to_vec(),
                false,
            )
        } else {
            // Resolve the issuer's DID document independently of the JWT.
            let Some((_, _, doc)) = super::atproto_federation::resolve_identity(&issuer).await
            else {
                return fail("InvalidDelegationToken", 400);
            };
            let Some((_, key, p256)) = super::atproto_federation::identity(&doc, &issuer) else {
                return fail("InvalidDelegationToken", 400);
            };
            (key, p256)
        };
        let Some(claims) = crate::atproto_space_kem::verify_token(
            token,
            &public_key,
            p256,
            "atproto-space-delegation+jwt",
            now,
        ) else {
            return fail("InvalidDelegationToken", 400);
        };
        if claims.iss != issuer
            || claims.sub != uri
            || claims.aud.as_deref() != Some(&format!("{authority}#atproto_pds"))
            || claims.cnf.is_some()
        {
            return fail("InvalidDelegationToken", 400);
        }
        delegation = Some(claims);
    }
    let repo = delegation.as_ref().map(|c| c.iss.as_str());
    let authorized = if repo == Some(authority) {
        true
    } else if space.policy_type == "members" {
        if policy["publicRead"] == true {
            true
        } else if let Some(did) = repo {
            db.prepare("SELECT can_read FROM atproto_space_members WHERE space_uri=?1 AND did=?2")
                .bind_refs([&D1Type::Text(uri), &D1Type::Text(did)])?
                .first::<Value>(None)
                .await?
                .is_some_and(|m| m["can_read"] == 1)
        } else {
            false
        }
    } else if space.policy_type == "managed" {
        let Some((read, _)) =
            managed_access(env, authority, &policy, uri, repo, client_id.as_deref()).await
        else {
            return fail("UpstreamFailure", 502);
        };
        read
    } else {
        false
    };
    if !authorized {
        return fail("SpaceNotFound", 400);
    }
    if space.policy_type == "members" {
        if let Some(apps) = policy["allowedApps"].as_array() {
            if !client_id
                .as_ref()
                .is_some_and(|id| apps.iter().any(|v| v == id))
            {
                return fail("AppNotAuthorized", 400);
            }
        }
    }
    if let Some(claims) = delegation {
        let used = db.prepare("INSERT OR IGNORE INTO atproto_space_delegations_used(issuer,jti,expires_at) SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?4 AND revision=?5)")
            .bind_refs([&D1Type::Text(&claims.iss), &D1Type::Text(&claims.jti), &D1Type::Text(&claims.exp.to_string()), &D1Type::Text(uri), &D1Type::Text(&space.revision)])?.run().await?;
        if used.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return fail("InvalidDelegationToken", 400);
        }
    }
    let notify = if let Some(n) = p.get("notify").filter(|v| !v.is_null()) {
        let Some(endpoint) = n["endpoint"]
            .as_str()
            .filter(|s| s.len() <= 2048 && crate::atproto_oauth::public_https_url(s).is_some())
        else {
            return fail("RegistrationNotConfirmed", 400);
        };
        let Some(token) = n["token"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 512)
        else {
            return fail("RegistrationNotConfirmed", 400);
        };
        let exists = db.prepare("SELECT 1 AS found FROM atproto_space_notify WHERE space_uri=?1 AND endpoint=?2 AND token=?3")
            .bind_refs([&D1Type::Text(uri), &D1Type::Text(endpoint), &D1Type::Text(token)])?
            .first::<i32>(Some("found")).await?.is_some();
        if !exists {
            let challenge = uuid::Uuid::new_v4().to_string();
            let body = json!({"space":uri,"token":token,"challenge":challenge});
            let result =
                notify_request(endpoint, "com.atproto.space.confirmRegistration", &body).await;
            if !result.is_some_and(|v| v["challenge"] == challenge) {
                return fail("RegistrationNotConfirmed", 400);
            }
        }
        Some((endpoint, token))
    } else {
        None
    };
    let key = super::atproto_repository_signing_key(env, authority)?;
    let Some(credential) = crate::atproto_space_kem::space_credential(
        &key,
        authority,
        uri,
        key_id,
        now,
        &uuid::Uuid::new_v4().to_string(),
    ) else {
        return fail("InternalError", 500);
    };
    // Recheck policy revision before releasing the credential.
    let current = db
        .prepare("SELECT revision FROM atproto_spaces WHERE uri=?1 AND authority_id=?2")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(&space.authority_id)])?
        .first::<Value>(None)
        .await?;
    if !current.is_some_and(|r| r["revision"] == space.revision) {
        return fail("ConcurrentWrite", 409);
    }
    if let Some((endpoint, token)) = notify {
        db.prepare("INSERT INTO atproto_space_notify(space_uri,endpoint,token,expires_at) VALUES (?1,?2,?3,?4) ON CONFLICT(space_uri,endpoint,token) DO UPDATE SET expires_at=excluded.expires_at")
            .bind_refs([&D1Type::Text(uri), &D1Type::Text(endpoint), &D1Type::Text(token), &D1Type::Integer((now+600) as i32)])?.run().await?;
    }
    reply(
        json!({"credential":credential,"spaceRev":space.revision}),
        200,
    )
}

#[derive(Deserialize)]
struct SpaceRecord {
    collection: String,
    rkey: String,
    cid: String,
    value_json: String,
}

/// Read a writer's repository using an authority-issued, key-bound credential.
pub(super) async fn read(req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        r.headers_mut()
            .set("Vary", "Authorization, Accept-Signature, Origin")?;
        Ok(r)
    };
    let fail = |e: &str, status| reply(json!({"error":e}), status);
    if !super::request_origin_allowed(o, env) {
        return fail("OriginNotAllowed", 403);
    }
    if req.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let Some(authorization) = req.headers().get("Authorization")? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(token) = authorization.strip_prefix("Atproto-Space-Credential ") else {
        return fail("InvalidToken", 401);
    };
    let p: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let Some(uri) = p.get("space") else {
        return fail("InvalidSpaceUri", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    let repo = if method == "listWriters" {
        authority
    } else {
        let Some(repo) = p
            .get("repo")
            .map(String::as_str)
            .filter(|s| s.starts_with("did:") && s.len() <= 2048)
        else {
            return fail("InvalidRequest", 400);
        };
        repo
    };
    let Some(audience) = req.headers().get("Atproto-Space-Audience")? else {
        return fail("InvalidCredential", 401);
    };
    let Some(input) = req.headers().get("Signature-Input")? else {
        return fail("InvalidCredential", 401);
    };
    let Some(signature) = req.headers().get("Signature")? else {
        return fail("InvalidCredential", 401);
    };
    if audience != repo {
        return fail("BadSpaceAudience", 401);
    }
    let db = env.d1("DB")?;
    let active = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(authority)])?
        .first::<Value>(None)
        .await?
        .is_some();
    if !active {
        return fail("InvalidCredential", 401);
    }
    let key = super::atproto_repository_signing_key(env, authority)?;
    let Some(claims) = crate::atproto_space_kem::verify_token(
        token,
        key.verifying_key().to_encoded_point(true).as_bytes(),
        false,
        "atproto-space-credential+jwt",
        super::unix_timestamp(),
    ) else {
        return fail("InvalidCredential", 401);
    };
    if claims.iss != authority || claims.sub != *uri || claims.aud.is_some() {
        return fail("InvalidCredential", 401);
    }
    let revoked = db.prepare("SELECT 1 AS found FROM atproto_revoked_space_credentials WHERE space_uri=?1 AND audience=?2 AND jti=?3 AND expires_at>?4")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(repo), &D1Type::Text(&claims.jti),
            &D1Type::Integer(super::unix_timestamp() as i32)])?.first::<i32>(Some("found")).await?.is_some();
    if revoked {
        return fail("InvalidCredential", 401);
    }
    let Some(cnf) = claims.cnf else {
        return fail("InvalidCredential", 401);
    };
    if !crate::atproto_space_kem::verify_credential_proof(
        &authorization,
        &audience,
        &input,
        &signature,
        &cnf.kid,
    ) {
        return fail("InvalidCredential", 401);
    }
    let exists = db
        .prepare("SELECT uri FROM atproto_spaces WHERE uri=?1")
        .bind_refs([&D1Type::Text(uri)])?
        .first::<Value>(None)
        .await?
        .is_some();
    if !exists {
        return fail("SpaceNotFound", 400);
    }
    let available = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(repo)])?
        .first::<Value>(None)
        .await?
        .is_some();
    if !available {
        return fail("RepoNotFound", 400);
    }
    if method == "listWriters" {
        return list_writers(&db, uri, &p, o).await;
    }
    if method == "listRepoOps" {
        return list_repo_ops(&req, env, uri, repo, true).await;
    }
    if matches!(method, "getBlob" | "listBlobs") {
        return super::atproto_space_archive::blob_query(
            &req,
            env,
            uri,
            repo,
            method == "listBlobs",
        )
        .await;
    }
    if method == "getRepo" {
        return super::atproto_space_archive::repo_response(&req, env, uri, repo, true).await;
    }
    if method == "getLatestCommit" {
        return commit_response(&req, env, uri, repo, true, None).await;
    }
    let collection = p.get("collection").map(String::as_str).unwrap_or("");
    let rkey = p.get("rkey").map(String::as_str).unwrap_or("");
    if (!collection.is_empty() && !crate::atproto_data::valid_nsid(collection))
        || (method == "getRecord"
            && (collection.is_empty()
                || !crate::atproto_data::valid_rkey(rkey)
                || matches!(rkey, "." | "..")))
    {
        return fail("InvalidRequest", 400);
    }
    if method == "getRecord" {
        let Some(accept) = req.headers().get("Accept-Signature")? else {
            return fail("InvalidSpaceMac", 400);
        };
        let row = db.prepare("SELECT collection,rkey,cid,value_json FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4")
            .bind_refs([&D1Type::Text(uri),&D1Type::Text(repo),&D1Type::Text(collection),&D1Type::Text(rkey)])?
            .first::<SpaceRecord>(None).await?;
        let Some(row) = row else {
            return fail("RecordNotFound", 400);
        };
        let record_uri = format!("{uri}/{repo}/{collection}/{rkey}");
        let kem = super::atproto_space_kem_key(env, repo)?;
        let Some((covered, input, signature)) =
            crate::atproto_space_kem::record_mac(&accept, &kem, &record_uri, &row.cid)
        else {
            return fail("InvalidSpaceMac", 400);
        };
        let mut res = reply(
            json!({"uri":record_uri,"cid":row.cid,"value":serde_json::from_str::<Value>(&row.value_json).unwrap_or(Value::Null)}),
            200,
        )?;
        res.headers_mut().set("Atproto-Space-Record", &covered)?;
        res.headers_mut().set("Signature-Input", &input)?;
        res.headers_mut().set("Signature", &signature)?;
        res.headers_mut().set(
            "Access-Control-Expose-Headers",
            "Atproto-Space-Record, Signature-Input, Signature",
        )?;
        return Ok(res);
    }
    let Some(limit) = p
        .get("limit")
        .map_or(Some(50), |s| s.parse::<i32>().ok())
        .filter(|n| (1..=1000).contains(n))
    else {
        return fail("InvalidRequest", 400);
    };
    let cursor = p.get("cursor").map(String::as_str).unwrap_or("");
    let rows = db.prepare("SELECT collection,rkey,cid,value_json FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND (?3='' OR collection=?3) AND (collection || '/' || rkey)>?4 ORDER BY collection,rkey LIMIT ?5")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(repo),&D1Type::Text(collection),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?
        .all().await?.results::<SpaceRecord>()?;
    let mut out = json!({"records":rows.iter().take(limit as usize).map(|r| {
        let mut v=json!({"collection":r.collection,"rkey":r.rkey,"cid":r.cid});
        if p.get("excludeValues").is_none_or(|s| s != "true") { v["value"]=serde_json::from_str(&r.value_json).unwrap_or(Value::Null); }
        v
    }).collect::<Vec<_>>()});
    if rows.len() > limit as usize {
        let r = &rows[limit as usize - 1];
        out["cursor"] = json!(format!(
            "{}/{}/{}",
            uri,
            repo,
            format!("{}/{}", r.collection, r.rkey)
        ));
    }
    reply(out, 200)
}

pub(super) async fn latest_commit(req: Request, env: &Env) -> Result<Response> {
    if req
        .headers()
        .get("Authorization")?
        .is_some_and(|s| s.starts_with("Atproto-Space-Credential "))
    {
        return read(req, env, "getLatestCommit").await;
    }
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let fail = |e: &str, status| {
        super::api_cors_response(
            Response::from_json(&json!({"error":e}))?.with_status(status),
            o,
        )
    };
    if !super::request_origin_allowed(o, env) {
        return fail("OriginNotAllowed", 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, OPTIONS");
    }
    if req.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return fail("InvalidToken", 401);
    };
    if actor.status != "active"
        || (!token.starts_with("bdbat_")
            && (actor.privileged != 1 || actor.app_password_id.is_some()))
    {
        return fail("NotAuthorized", 403);
    }
    let p: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let Some(uri) = p.get("space") else {
        return fail("InvalidSpaceUri", 400);
    };
    if super::atproto_spaces::parse_ref(uri).is_none() || p.get("repo") != Some(&actor.atproto_did)
    {
        return fail("NotAuthorized", 403);
    }
    if !super::atproto_spaces::access(env, &token, &actor, uri, "read_self", None, false).await? {
        return fail("NotAuthorized", 403);
    }
    let exists = env
        .d1("DB")?
        .prepare("SELECT uri FROM atproto_spaces WHERE uri=?1")
        .bind_refs([&D1Type::Text(uri)])?
        .first::<Value>(None)
        .await?
        .is_some();
    if !exists {
        return fail("SpaceNotFound", 400);
    }
    commit_response(&req, env, uri, &actor.atproto_did, false, None).await
}

async fn commit_response(
    req: &Request,
    env: &Env,
    uri: &str,
    repo: &str,
    require_mac: bool,
    page: Option<Value>,
) -> Result<Response> {
    use base64::engine::general_purpose::STANDARD;
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        r.headers_mut()
            .set("Vary", "Authorization, Accept-Signature, Origin")?;
        Ok(r)
    };
    let fail = |e: &str, status| reply(json!({"error":e}), status);
    let db = env.d1("DB")?;
    let rev = db.prepare("SELECT MAX(revision) AS rev FROM atproto_space_record_ops WHERE space_uri=?1 AND repo_did=?2")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(repo)])?.first::<Value>(None).await?;
    let Some(rev) = rev.as_ref().and_then(|v| v["rev"].as_str()) else {
        return fail("RepoNotFound", 400);
    };
    let records = db.prepare("SELECT collection,rkey,cid,value_json FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 LIMIT 100001")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(repo)])?.all().await?.results::<SpaceRecord>()?;
    if records.len() > 100000 {
        return fail("RepoTooLarge", 400);
    }
    let mut hash = crate::atproto_space_kem::LtHash::default();
    for record in &records {
        hash.update(&record.collection, &record.rkey, &record.cid, false);
    }
    let digest = hash.digest();
    // Reject a snapshot that changed while the records were being read.
    let current = db.prepare("SELECT MAX(revision) AS rev FROM atproto_space_record_ops WHERE space_uri=?1 AND repo_did=?2")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(repo)])?.first::<Value>(None).await?;
    if !current.is_some_and(|v| v["rev"] == rev) {
        return fail("ConcurrentWrite", 409);
    }
    let mut body = json!({"commit":{"ver":1,"repo":repo,"space":uri,"rev":rev,"data":{"$bytes":STANDARD.encode(digest)}}});
    if let Some(page) = page {
        body["ops"] = page["ops"].clone();
        if let Some(cursor) = page.get("cursor") {
            body["cursor"] = cursor.clone();
        }
    }
    let mut response = reply(body, 200)?;
    let accept = req.headers().get("Accept-Signature")?;
    if require_mac && accept.is_none() {
        return fail("InvalidSpaceMac", 400);
    }
    if let Some(accept) = accept {
        let kem = super::atproto_space_kem_key(env, repo)?;
        let Some((header, input, signature)) =
            crate::atproto_space_kem::commit_mac(&accept, &kem, repo, uri, rev, &digest)
        else {
            return fail("InvalidSpaceMac", 400);
        };
        response
            .headers_mut()
            .set("Atproto-Space-Commit", &header)?;
        response.headers_mut().set("Signature-Input", &input)?;
        response.headers_mut().set("Signature", &signature)?;
        response.headers_mut().set(
            "Access-Control-Expose-Headers",
            "Atproto-Space-Commit, Signature-Input, Signature",
        )?;
    }
    Ok(response)
}

#[derive(Deserialize)]
struct Writer {
    repo_did: String,
    repo_rev: String,
    space_rev: String,
    removed: i32,
    remote_data: Option<String>,
}

async fn list_writers(
    db: &worker::D1Database,
    uri: &str,
    params: &std::collections::BTreeMap<String, String>,
    origin: Option<&str>,
) -> Result<Response> {
    use base64::engine::general_purpose::STANDARD;
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), origin)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    let Some(limit) = params
        .get("limit")
        .map_or(Some(100), |s| s.parse::<i32>().ok())
        .filter(|v| (1..=1000).contains(v))
    else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let cursor = params.get("cursor").map(String::as_str).unwrap_or("");
    if !cursor.is_empty()
        && (cursor.len() != 13
            || !cursor
                .bytes()
                .all(|b| b"234567abcdefghijklmnopqrstuvwxyz".contains(&b)))
    {
        return reply(json!({"error":"InvalidCursor"}), 400);
    }
    let writers = db.prepare("SELECT repo_did,repo_rev,space_rev,removed,remote_data FROM atproto_space_writers WHERE space_uri=?1 AND space_rev>?2 ORDER BY space_rev,repo_did LIMIT ?3")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(cursor),&D1Type::Integer(limit)])?.all().await?.results::<Writer>()?;
    let dids = serde_json::to_string(
        &writers
            .iter()
            .filter(|w| w.removed == 0)
            .map(|w| &w.repo_did)
            .collect::<Vec<_>>(),
    )
    .map_err(|e| worker::Error::RustError(e.to_string()))?;
    #[derive(Deserialize)]
    struct WriterRecord {
        repo_did: String,
        collection: String,
        rkey: String,
        cid: String,
    }
    let records = db.prepare("SELECT repo_did,collection,rkey,cid FROM atproto_space_records WHERE space_uri=?1 AND repo_did IN (SELECT value FROM json_each(?2)) LIMIT 100001")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(&dids)])?.all().await?.results::<WriterRecord>()?;
    if records.len() > 100000 {
        return reply(json!({"error":"RepoTooLarge"}), 400);
    }
    let mut hashes = std::collections::HashMap::<String, crate::atproto_space_kem::LtHash>::new();
    for r in records {
        hashes
            .entry(r.repo_did)
            .or_default()
            .update(&r.collection, &r.rkey, &r.cid, false);
    }
    let repos = writers.iter().map(|w| {
        if w.removed!=0 { json!({"$type":"com.atproto.space.defs#repoRemoved","repo":w.repo_did,"spaceRev":w.space_rev}) }
        else {
            let digest = hashes.remove(&w.repo_did).unwrap_or_default().digest();
            let data = w.remote_data.clone().unwrap_or_else(|| STANDARD.encode(digest));
            json!({"$type":"com.atproto.space.defs#repoWrite","repo":w.repo_did,"repoRev":w.repo_rev,"spaceRev":w.space_rev,"data":{"$bytes":data}})
        }
    }).collect::<Vec<_>>();
    let mut out = json!({"repos":repos});
    if let Some(last) = writers.last() {
        out["cursor"] = json!(last.space_rev);
    }
    reply(out, 200)
}

/// Consult the managing application's DID service for a managed space's access decision.
/// A failed lookup is distinct from a denial so callers can retry without revoking access.
pub(super) async fn managed_access(
    env: &Env,
    authority: &str,
    policy: &Value,
    space: &str,
    repo: Option<&str>,
    client_id: Option<&str>,
) -> Option<(bool, bool)> {
    let service = policy["managingApp"].as_str()?;
    let (did, fragment) = service.split_once('#')?;
    if fragment.is_empty() {
        return None;
    }
    let url = crate::atproto_data::document_url(did)?;
    let doc: Value =
        serde_json::from_slice(&super::atproto_federation::fetch_bytes(&url, 65536).await?).ok()?;
    if doc["id"] != did {
        return None;
    }
    let endpoint = doc["service"]
        .as_array()?
        .iter()
        .find(|s| s["id"] == service || s["id"] == format!("#{fragment}"))?["serviceEndpoint"]
        .as_str()?;
    let mut target = crate::atproto_oauth::public_https_url(endpoint)?;
    if target.query().is_some() {
        return None;
    }
    let path = format!(
        "{}/xrpc/com.atproto.managedspace.checkAccess",
        target.path().trim_end_matches('/')
    );
    target.set_path(&path);
    {
        let mut q = target.query_pairs_mut();
        q.append_pair("space", space);
        if let Some(repo) = repo {
            q.append_pair("repo", repo);
        }
        if let Some(client_id) = client_id {
            q.append_pair("clientId", client_id);
        }
    }
    let now = super::unix_timestamp();
    let key = super::atproto_repository_signing_key(env, authority).ok()?;
    let claims = json!({"iss":authority,"aud":service,"lxm":"com.atproto.managedspace.checkAccess",
        "iat":now,"exp":now+60,"jti":uuid::Uuid::new_v4().to_string()});
    let header = URL_SAFE_NO_PAD.encode(br##"{"alg":"ES256K","typ":"JWT","kid":"#atproto"}"##);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).ok()?);
    let input = format!("{header}.{payload}");
    let signature = crate::atproto_crypto::sign_commit(&key, input.as_bytes());
    let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature));
    let headers = worker::Headers::new();
    headers
        .set("Authorization", &format!("Bearer {token}"))
        .ok()?;
    let mut init = worker::RequestInit::new();
    init.with_headers(headers);
    init.with_redirect(worker::RequestRedirect::Manual);
    let request = Request::new_with_init(target.as_str(), &init).ok()?;
    let mut response = worker::Fetch::Request(request).send().await.ok()?;
    if response.status_code() != 200 {
        return None;
    }
    let mut stream = response.stream().ok()?;
    use futures_util::StreamExt;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.ok()?;
        if chunk.len() > 65536usize.saturating_sub(bytes.len()) {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let result: Value = serde_json::from_slice(&bytes).ok()?;
    Some((result["read"].as_bool()?, result["write"].as_bool()?))
}

async fn notify_request(endpoint: &str, method: &str, body: &Value) -> Option<Value> {
    let mut url = crate::atproto_oauth::public_https_url(endpoint)?;
    if url.query().is_some() {
        return None;
    }
    url.set_path(&format!(
        "{}/xrpc/{method}",
        url.path().trim_end_matches('/')
    ));
    let headers = worker::Headers::new();
    headers.set("Content-Type", "application/json").ok()?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(serde_json::to_string(body).ok()?.into()))
        .with_redirect(worker::RequestRedirect::Manual);
    let request = Request::new_with_init(url.as_str(), &init).ok()?;
    let mut response = worker::Fetch::Request(request).send().await.ok()?;
    if !(200..300).contains(&response.status_code()) {
        return None;
    }
    let mut stream = response.stream().ok()?;
    use futures_util::StreamExt;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.ok()?;
        if chunk.len() > 65536usize.saturating_sub(bytes.len()) {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).ok().or(Some(Value::Null))
}

#[derive(Deserialize)]
struct NotifyJob {
    space_uri: String,
    endpoint: String,
    token: String,
    repo_did: String,
    space_rev: String,
    attempts: i32,
    expires_at: i64,
    repo_rev: String,
    removed: i32,
    remote_data: Option<String>,
}

/// Deliver durable, coalesced space updates. A newer revision cannot be
/// acknowledged by a delivery of an older revision.
pub(super) async fn deliver_notifications(env: &Env) -> Result<()> {
    use base64::engine::general_purpose::STANDARD;
    let db = env.d1("DB")?;
    let now = super::unix_timestamp();
    let jobs = db.prepare("SELECT q.space_uri,q.endpoint,q.token,q.repo_did,q.space_rev,q.attempts,n.expires_at,w.repo_rev,w.removed,w.remote_data FROM atproto_space_notify_queue q JOIN atproto_space_notify n USING(space_uri,endpoint,token) JOIN atproto_space_writers w USING(space_uri,repo_did) WHERE q.next_attempt<=?1 ORDER BY q.next_attempt LIMIT 20")
        .bind_refs([&D1Type::Integer(now as i32)])?.all().await?.results::<NotifyJob>()?;
    #[derive(Deserialize)]
    struct Entry {
        collection: String,
        rkey: String,
        cid: String,
    }
    for job in jobs {
        let update = if job.expires_at <= now as i64 {
            json!({"$type":"com.atproto.space.notifySpaceUpdate#registrationExpired","spaceRev":job.space_rev})
        } else if job.removed != 0 {
            json!({"$type":"com.atproto.space.defs#repoRemoved","repo":job.repo_did,"spaceRev":job.space_rev})
        } else {
            let records = db.prepare("SELECT collection,rkey,cid FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 LIMIT 100001")
                .bind_refs([&D1Type::Text(&job.space_uri), &D1Type::Text(&job.repo_did)])?
                .all().await?.results::<Entry>()?;
            if records.len() > 100000 {
                continue;
            }
            let mut hash = crate::atproto_space_kem::LtHash::default();
            for r in records {
                hash.update(&r.collection, &r.rkey, &r.cid, false);
            }
            json!({"$type":"com.atproto.space.defs#repoWrite","repo":job.repo_did,"repoRev":job.repo_rev,
                "spaceRev":job.space_rev,"data":{"$bytes":job.remote_data.clone().unwrap_or_else(|| STANDARD.encode(hash.digest()))}})
        };
        let body = json!({"space":job.space_uri,"token":job.token,"update":update});
        let delivered = notify_request(&job.endpoint, "com.atproto.space.notifySpaceUpdate", &body)
            .await
            .is_some();
        let args = [
            &D1Type::Text(&job.space_uri),
            &D1Type::Text(&job.endpoint),
            &D1Type::Text(&job.token),
            &D1Type::Text(&job.repo_did),
            &D1Type::Text(&job.space_rev),
        ];
        if delivered {
            db.prepare("DELETE FROM atproto_space_notify_queue WHERE space_uri=?1 AND endpoint=?2 AND token=?3 AND repo_did=?4 AND space_rev=?5")
                .bind_refs(args)?.run().await?;
            if job.expires_at <= now as i64 {
                db.prepare("DELETE FROM atproto_space_notify WHERE space_uri=?1 AND endpoint=?2 AND token=?3 AND expires_at<=?4")
                    .bind_refs([&D1Type::Text(&job.space_uri), &D1Type::Text(&job.endpoint), &D1Type::Text(&job.token), &D1Type::Integer(now as i32)])?.run().await?;
            }
        } else {
            let delay = [60, 600, 3600, 21600, 43200][(job.attempts.max(0) as usize).min(4)];
            db.prepare("UPDATE atproto_space_notify_queue SET attempts=attempts+1,next_attempt=?6 WHERE space_uri=?1 AND endpoint=?2 AND token=?3 AND repo_did=?4 AND space_rev=?5")
                .bind_refs([args[0],args[1],args[2],args[3],args[4],&D1Type::Integer((now as i32).saturating_add(delay))])?.run().await?;
        }
    }
    Ok(())
}

/// Receive a writer's signed update from its PDS.
pub(super) async fn notify_repo(mut req: Request, env: &Env) -> Result<Response> {
    let fail =
        |name: &str, status| Ok(Response::from_json(&json!({"error":name}))?.with_status(status));
    if req.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    let Some(auth) = req.headers().get("Authorization")? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(token) = auth.strip_prefix("Bearer ") else {
        return fail("InvalidToken", 401);
    };
    let Some(issuer) = crate::atproto_service_auth::untrusted_issuer(token) else {
        return fail("InvalidToken", 401);
    };
    let bytes = req.bytes().await?;
    if bytes.len() > 16384 {
        return fail("InvalidRequest", 413);
    }
    let Ok(p) = serde_json::from_slice::<Value>(&bytes) else {
        return fail("InvalidRequest", 400);
    };
    let Some(uri) = p["space"].as_str() else {
        return fail("InvalidSpaceUri", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    if p["repo"] != issuer {
        return fail("Forbidden", 403);
    }
    let Some((_, _, doc)) = super::atproto_federation::resolve_identity(&issuer).await else {
        return fail("InvalidToken", 401);
    };
    let Some((_, key, p256)) = super::atproto_federation::identity(&doc, &issuer) else {
        return fail("InvalidToken", 401);
    };
    let now = super::unix_timestamp();
    if ![authority.to_owned(), format!("{authority}#atproto_pds")]
        .iter()
        .any(|aud| {
            crate::atproto_service_auth::verify_with_key(
                token,
                aud,
                "com.atproto.space.notifyRepoUpdate",
                now,
                &key,
                p256,
            )
            .is_some()
        })
    {
        return fail("InvalidToken", 401);
    }
    let Some(repo_rev) = p["repoRev"].as_str().filter(|r| {
        r.len() == 13
            && r.bytes()
                .all(|b| b"234567abcdefghijklmnopqrstuvwxyz".contains(&b))
    }) else {
        return fail("InvalidRequest", 400);
    };
    let alphabet = b"234567abcdefghijklmnopqrstuvwxyz";
    let timestamp = repo_rev
        .bytes()
        .try_fold(0u64, |n, b| {
            let digit = alphabet.iter().position(|v| *v == b)? as u64;
            n.checked_mul(32)?.checked_add(digit)
        })
        .map(|v| v >> 10);
    if timestamp.is_none_or(|t| t > now.saturating_add(300).saturating_mul(1_000_000)) {
        return fail("FutureRev", 400);
    }
    let Some(data) = p["data"]["$bytes"].as_str().filter(|s| {
        base64::engine::general_purpose::STANDARD
            .decode(s)
            .is_ok_and(|b| b.len() == 32)
    }) else {
        return fail("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    let Some(space) = db
        .prepare(
            "SELECT policy_type,policy_json,revision,authority_id FROM atproto_spaces WHERE uri=?1",
        )
        .bind_refs([&D1Type::Text(uri)])?
        .first::<Space>(None)
        .await?
    else {
        return fail("SpaceNotFound", 400);
    };
    let policy: Value = serde_json::from_str(&space.policy_json)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let allowed = if issuer == authority {
        true
    } else if space.policy_type == "members" {
        let member = db
            .prepare("SELECT can_write FROM atproto_space_members WHERE space_uri=?1 AND did=?2")
            .bind_refs([&D1Type::Text(uri), &D1Type::Text(&issuer)])?
            .first::<Value>(None)
            .await?;
        member.map_or(policy["publicWrite"] == true, |m| m["can_write"] == 1)
    } else if space.policy_type == "managed" {
        let Some((_, write)) =
            managed_access(env, authority, &policy, uri, Some(&issuer), None).await
        else {
            return fail("UpstreamFailure", 502);
        };
        write
    } else {
        false
    };
    if !allowed {
        return fail("NotAuthorized", 403);
    }
    let Some(rev) = super::atproto_records_worker::tid(
        worker::Date::now().as_millis() * 1000,
        &space.revision,
        0,
    ) else {
        return fail("InternalError", 500);
    };
    let nonce = uuid::Uuid::new_v4().to_string();
    let guard = db.prepare("UPDATE atproto_spaces SET revision=?1,write_nonce=?2 WHERE uri=?3 AND revision=?4 AND NOT EXISTS(SELECT 1 FROM atproto_space_writers WHERE space_uri=?3 AND repo_did=?5 AND repo_rev>=?6)")
        .bind_refs([&D1Type::Text(&rev),&D1Type::Text(&nonce),&D1Type::Text(uri),&D1Type::Text(&space.revision),&D1Type::Text(&issuer),&D1Type::Text(repo_rev)])?;
    let writer = db.prepare("INSERT INTO atproto_space_writers(space_uri,repo_did,repo_rev,space_rev,removed,remote_data) SELECT ?1,?2,?3,?4,0,?5 WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?6) ON CONFLICT(space_uri,repo_did) DO UPDATE SET repo_rev=excluded.repo_rev,space_rev=excluded.space_rev,removed=0,remote_data=excluded.remote_data")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(&issuer),&D1Type::Text(repo_rev),&D1Type::Text(&rev),&D1Type::Text(data),&D1Type::Text(&nonce)])?;
    db.batch(vec![guard, writer]).await?;
    Ok(Response::from_json(&json!({}))?)
}

pub(super) async fn list_repo_ops(
    req: &Request,
    env: &Env,
    uri: &str,
    repo: &str,
    require_mac: bool,
) -> Result<Response> {
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    let p: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let Some(limit) = p
        .get("limit")
        .map_or(Some(100), |v| v.parse::<i32>().ok())
        .filter(|v| (1..=1000).contains(v))
    else {
        return fail("InvalidRequest", 400);
    };
    let since = p.get("since").map_or("", String::as_str);
    if !since.is_empty() && !crate::atproto_repo::valid_tid(since) {
        return fail("InvalidRequest", 400);
    }
    let (cursor_rev, cursor_idx) = match p.get("cursor") {
        Some(c) => {
            let Some((rev, idx)) = c.split_once('/') else {
                return fail("InvalidCursor", 400);
            };
            let Some(idx) = idx.parse::<i32>().ok().filter(|n| *n >= 0) else {
                return fail("InvalidCursor", 400);
            };
            if !crate::atproto_repo::valid_tid(rev) {
                return fail("InvalidCursor", 400);
            }
            (rev, idx)
        }
        None => ("", 0),
    };
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Op {
        revision: String,
        collection: String,
        rkey: String,
        cid: Option<String>,
        prev: Option<String>,
        value_json: Option<String>,
        idx: i32,
    }
    let rows = db.prepare("WITH ranked AS (SELECT revision,collection,rkey,cid,prev,ROW_NUMBER() OVER (PARTITION BY revision ORDER BY collection,rkey) AS idx FROM atproto_space_record_ops WHERE space_uri=?1 AND repo_did=?2 AND revision>?3) SELECT o.*,r.value_json FROM ranked o LEFT JOIN atproto_space_records r ON r.space_uri=?1 AND r.repo_did=?2 AND r.collection=o.collection AND r.rkey=o.rkey AND r.cid=o.cid WHERE o.revision>?4 OR (o.revision=?4 AND o.idx>?5) ORDER BY o.revision,o.idx LIMIT ?6")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(repo),&D1Type::Text(since),&D1Type::Text(cursor_rev),&D1Type::Integer(cursor_idx),&D1Type::Integer(limit+1)])?.all().await?.results::<Op>()?;
    let more = rows.len() > limit as usize;
    let mut ops = Vec::new();
    for row in rows.iter().take(limit as usize) {
        let mut op = json!({"rev":row.revision,"collection":row.collection,"rkey":row.rkey,"cid":row.cid,"prev":row.prev});
        if p.get("excludeValues").is_none_or(|v| v != "true") {
            if let Some(value) = row
                .value_json
                .as_deref()
                .and_then(|v| serde_json::from_str::<Value>(v).ok())
            {
                op["value"] = value;
            }
        }
        ops.push(op);
    }
    let mut page = json!({"ops":ops});
    if more {
        let last = &rows[limit as usize - 1];
        page["cursor"] = json!(format!("{}/{}", last.revision, last.idx));
    }
    commit_response(req, env, uri, repo, require_mac, Some(page)).await
}

pub(super) async fn list_repo_ops_owner(req: Request, env: &Env) -> Result<Response> {
    if req
        .headers()
        .get("Authorization")?
        .is_some_and(|s| s.starts_with("Atproto-Space-Credential "))
    {
        return read(req, env, "listRepoOps").await;
    }
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    if req.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return fail("InvalidToken", 401);
    };
    if actor.status != "active"
        || (!token.starts_with("bdbat_")
            && (actor.privileged != 1 || actor.app_password_id.is_some()))
    {
        return fail("NotAuthorized", 403);
    }
    let p: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let Some(uri) = p.get("space") else {
        return fail("InvalidSpaceUri", 400);
    };
    if super::atproto_spaces::parse_ref(uri).is_none() || p.get("repo") != Some(&actor.atproto_did)
    {
        return fail("NotAuthorized", 403);
    }
    if !super::atproto_spaces::access(env, &token, &actor, uri, "read_self", None, false).await? {
        return fail("NotAuthorized", 403);
    }
    list_repo_ops(&req, env, uri, &actor.atproto_did, false).await
}

/// Accept a signed revocation from the space authority for a locally hosted repo.
pub(super) async fn revoke_credentials(mut req: Request, env: &Env) -> Result<Response> {
    let fail =
        |name: &str, status| Ok(Response::from_json(&json!({"error":name}))?.with_status(status));
    if req.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    let Some(auth) = req.headers().get("Authorization")? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(token) = auth.strip_prefix("Bearer ") else {
        return fail("InvalidToken", 401);
    };
    let Some(issuer) = crate::atproto_service_auth::untrusted_issuer(token) else {
        return fail("InvalidToken", 401);
    };
    let bytes = req.bytes().await?;
    if bytes.len() > 16384 {
        return fail("InvalidRequest", 413);
    }
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else {
        return fail("InvalidRequest", 400);
    };
    let Some(uri) = body["space"].as_str() else {
        return fail("InvalidSpaceUri", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    if issuer != authority {
        return fail("Forbidden", 403);
    }
    let Some(ids) = body["credentials"].as_array().filter(|v| {
        !v.is_empty()
            && v.len() <= 100
            && v.iter()
                .all(|id| id.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 128))
    }) else {
        return fail("InvalidRequest", 400);
    };
    let payload = token
        .split('.')
        .nth(1)
        .and_then(|p| URL_SAFE_NO_PAD.decode(p).ok())
        .and_then(|p| serde_json::from_slice::<Value>(&p).ok());
    let Some(aud) = payload
        .as_ref()
        .and_then(|p| p["aud"].as_str())
        .filter(|s| s.starts_with("did:") && s.len() <= 2048)
    else {
        return fail("InvalidToken", 401);
    };
    let db = env.d1("DB")?;
    let hosted = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1")
        .bind_refs([&D1Type::Text(aud)])?
        .first::<Value>(None)
        .await?
        .is_some();
    if !hosted {
        return fail("Forbidden", 403);
    }
    let Some((_, _, doc)) = super::atproto_federation::resolve_identity(&issuer).await else {
        return fail("InvalidToken", 401);
    };
    let Some((_, key, p256)) = super::atproto_federation::identity(&doc, &issuer) else {
        return fail("InvalidToken", 401);
    };
    let now = super::unix_timestamp();
    if crate::atproto_service_auth::verify_with_key(
        token,
        aud,
        "com.atproto.space.notifyCredentialsRevoked",
        now,
        &key,
        p256,
    )
    .is_none()
    {
        return fail("InvalidToken", 401);
    }
    let encoded = serde_json::to_string(ids).unwrap_or_default();
    db.batch(vec![
        db.prepare("INSERT INTO atproto_revoked_space_credentials(space_uri,audience,jti,expires_at) SELECT ?1,?2,value,?4 FROM json_each(?3) WHERE true ON CONFLICT(space_uri,audience,jti) DO UPDATE SET expires_at=MAX(expires_at,excluded.expires_at)")
            .bind_refs([&D1Type::Text(uri), &D1Type::Text(aud), &D1Type::Text(&encoded), &D1Type::Integer(now.saturating_add(3600) as i32)])?,
        db.prepare("DELETE FROM atproto_revoked_space_credentials WHERE expires_at<=?1")
            .bind_refs([&D1Type::Integer(now as i32)])?
    ]).await?;
    Ok(Response::empty()?)
}

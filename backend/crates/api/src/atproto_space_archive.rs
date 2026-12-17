//! STAR framing and space-authority migration archives.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

use crate::atproto_star::{read, write};

#[derive(Deserialize)]
struct Member {
    did: String,
    can_read: i32,
    can_write: i32,
}
#[derive(Deserialize)]
struct Writer {
    repo_did: String,
    repo_rev: String,
    space_rev: String,
    remote_data: Option<String>,
}
#[derive(Deserialize)]
struct Entry {
    repo_did: String,
    collection: String,
    rkey: String,
    cid: String,
}

pub(super) async fn handle(mut req: Request, env: &Env, import: bool) -> Result<Response> {
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    if req.method() != if import { Method::Post } else { Method::Get } {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return fail("RateLimitExceeded", 429);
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
    let db = env.d1("DB")?;
    if import {
        let bytes = req.bytes().await?;
        if bytes.len() > 16 * 1024 * 1024 {
            return fail("InvalidSpaceMeta", 413);
        }
        let Some((meta, pairs)) = read(&bytes) else {
            return fail("InvalidSpaceMeta", 400);
        };
        if meta["$type"] != "atproto-space-meta" || meta["ver"] != 1 {
            return fail("InvalidSpaceMeta", 400);
        }
        let Some(uri) = meta["space"].as_str() else {
            return fail("InvalidSpaceMeta", 400);
        };
        let Some((authority, kind, skey)) = super::atproto_spaces::parse_ref(uri) else {
            return fail("InvalidSpaceMeta", 400);
        };
        if authority != actor.atproto_did {
            return fail("NotAuthorized", 403);
        }
        if !super::atproto_spaces::access(env, &token, &actor, uri, "create", None, true).await?
            || !super::atproto_spaces::access(env, &token, &actor, uri, "update", None, true)
                .await?
        {
            return fail("NotAuthorized", 403);
        }
        let Some((first, rest)) = pairs.split_first() else {
            return fail("InvalidSpaceMeta", 400);
        };
        if first.0 != "policy" {
            return fail("InvalidSpaceMeta", 400);
        }
        let policy = &first.1;
        let Some(pt) = super::atproto_spaces::policy(policy) else {
            return fail("UnsupportedPolicy", 400);
        };
        let mut members = Vec::new();
        let mut writers = Vec::new();
        let mut previous = String::new();
        let mut writer_section = false;
        for (key, value) in rest {
            let is_writer = key.starts_with("writer/");
            if writer_section && !is_writer {
                return fail("InvalidSpaceMeta", 400);
            }
            if is_writer && !writer_section {
                previous.clear();
                writer_section = true;
            }
            if key <= &previous {
                return fail("InvalidSpaceMeta", 400);
            }
            previous = key.clone();
            if is_writer {
                let did = &key[7..];
                let Some(repo_rev) = value["repoRev"].as_str().filter(|s| valid_tid(s)) else {
                    return fail("InvalidSpaceMeta", 400);
                };
                let Some(space_rev) = value["spaceRev"].as_str().filter(|s| valid_tid(s)) else {
                    return fail("InvalidSpaceMeta", 400);
                };
                let Some(data) = value["data"]["$bytes"]
                    .as_str()
                    .filter(|s| STANDARD.decode(s).is_ok_and(|b| b.len() == 32))
                else {
                    return fail("InvalidSpaceMeta", 400);
                };
                if crate::atproto_data::document_url(did).is_none() {
                    return fail("InvalidSpaceMeta", 400);
                }
                writers.push((
                    did.to_owned(),
                    repo_rev.to_owned(),
                    space_rev.to_owned(),
                    data.to_owned(),
                ));
            } else {
                let Some(did) = key.strip_prefix("com.atproto.memberspace.member/") else {
                    return fail("InvalidSpaceMeta", 400);
                };
                if pt != "members"
                    || crate::atproto_data::document_url(did).is_none()
                    || value["$type"] != "com.atproto.memberspace.member"
                {
                    return fail("InvalidSpaceMeta", 400);
                }
                let (Some(read), Some(write)) = (value["read"].as_bool(), value["write"].as_bool())
                else {
                    return fail("InvalidSpaceMeta", 400);
                };
                members.push((did.to_owned(), read, write));
            }
        }
        let Some(rev) = writers
            .iter()
            .map(|w| w.2.as_str())
            .max()
            .map(str::to_owned)
            .or_else(|| {
                super::atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", 0)
            })
        else {
            return fail("InternalError", 500);
        };
        let exists = db
            .prepare("SELECT 1 AS found FROM atproto_spaces WHERE uri=?1")
            .bind_refs([&D1Type::Text(uri)])?
            .first::<i32>(Some("found"))
            .await?
            .is_some();
        if exists {
            return fail("SpaceAlreadyExists", 400);
        }
        let mut statements = vec![db.prepare("INSERT INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision) VALUES (?1,?2,?3,?4,?5,?6,?7)")
            .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.account_id),&D1Type::Text(kind),&D1Type::Text(skey),&D1Type::Text(&policy.to_string()),&D1Type::Text(pt),&D1Type::Text(&rev)])?];
        for (did, read, write) in members {
            statements.push(db.prepare("INSERT INTO atproto_space_members(space_uri,did,can_read,can_write) VALUES (?1,?2,?3,?4)")
                .bind_refs([&D1Type::Text(uri),&D1Type::Text(&did),&D1Type::Integer(i32::from(read)),&D1Type::Integer(i32::from(write))])?);
        }
        for (did, repo_rev, space_rev, data) in writers {
            statements.push(db.prepare("INSERT INTO atproto_space_writers(space_uri,repo_did,repo_rev,space_rev,remote_data) VALUES (?1,?2,?3,?4,?5)")
                .bind_refs([&D1Type::Text(uri),&D1Type::Text(&did),&D1Type::Text(&repo_rev),&D1Type::Text(&space_rev),&D1Type::Text(&data)])?);
        }
        db.batch(statements).await?;
        return Response::from_json(&json!({}));
    }
    let params: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let Some(uri) = params.get("space") else {
        return fail("InvalidSpaceUri", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    if authority != actor.atproto_did {
        return fail("NotAuthorized", 403);
    }
    if !super::atproto_spaces::access(env, &token, &actor, uri, "read_self", None, false).await? {
        return fail("NotAuthorized", 403);
    }
    let Some(row) = db
        .prepare("SELECT policy_json FROM atproto_spaces WHERE uri=?1 AND authority_id=?2")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(&actor.account_id)])?
        .first::<Value>(None)
        .await?
    else {
        return fail("SpaceNotFound", 400);
    };
    let policy: Value = serde_json::from_str(row["policy_json"].as_str().unwrap_or("null"))
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut pairs = vec![("policy".to_owned(), policy)];
    let members = db.prepare("SELECT did,can_read,can_write FROM atproto_space_members WHERE space_uri=?1 ORDER BY did")
        .bind_refs([&D1Type::Text(uri)])?.all().await?.results::<Member>()?;
    for m in members {
        pairs.push((format!("com.atproto.memberspace.member/{}",m.did.replace("%3A",":")),json!({"$type":"com.atproto.memberspace.member","read":m.can_read!=0,"write":m.can_write!=0})));
    }
    pairs[1..].sort_by(|a, b| a.0.cmp(&b.0));
    let writers = db.prepare("SELECT repo_did,repo_rev,space_rev,remote_data FROM atproto_space_writers WHERE space_uri=?1 AND removed=0 ORDER BY repo_did")
        .bind_refs([&D1Type::Text(uri)])?.all().await?.results::<Writer>()?;
    let entries = db.prepare("SELECT repo_did,collection,rkey,cid FROM atproto_space_records WHERE space_uri=?1 LIMIT 100001")
        .bind_refs([&D1Type::Text(uri)])?.all().await?.results::<Entry>()?;
    if entries.len() > 100000 {
        return fail("RepoTooLarge", 400);
    }
    let mut hashes = std::collections::HashMap::<String, crate::atproto_space_kem::LtHash>::new();
    for e in entries {
        hashes
            .entry(e.repo_did)
            .or_default()
            .update(&e.collection, &e.rkey, &e.cid, false);
    }
    for w in writers {
        let data = w.remote_data.unwrap_or_else(|| {
            STANDARD.encode(hashes.remove(&w.repo_did).unwrap_or_default().digest())
        });
        pairs.push((
            format!("writer/{}", w.repo_did),
            json!({"repoRev":w.repo_rev,"spaceRev":w.space_rev,"data":{"$bytes":data}}),
        ));
    }
    let Some(bytes) = write(
        &json!({"$type":"atproto-space-meta","ver":1,"space":uri}),
        &pairs,
    ) else {
        return fail("InternalError", 500);
    };
    let mut response = Response::from_bytes(bytes)?;
    response
        .headers_mut()
        .set("Content-Type", "application/vnd.dasl.star")?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
fn valid_tid(s: &str) -> bool {
    s.len() == 13
        && s.bytes()
            .all(|b| b"234567abcdefghijklmnopqrstuvwxyz".contains(&b))
}

/// Export a local writer's repository as a STAR archive, optionally authenticated
/// with the same commit MAC used by getLatestCommit.
pub(super) async fn repo_response(
    req: &Request,
    env: &Env,
    uri: &str,
    repo: &str,
    require_mac: bool,
) -> Result<Response> {
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    let db = env.d1("DB")?;
    let rev = db.prepare("SELECT MAX(revision) AS rev FROM atproto_space_record_ops WHERE space_uri=?1 AND repo_did=?2")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(repo)])?.first::<Value>(None).await?;
    let Some(rev) = rev.as_ref().and_then(|v| v["rev"].as_str()) else {
        return fail("RepoNotFound", 400);
    };
    #[derive(Deserialize)]
    struct Record {
        collection: String,
        rkey: String,
        cid: String,
        value_json: String,
    }
    let rows = db.prepare("SELECT collection,rkey,cid,value_json FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 ORDER BY collection,rkey LIMIT 100001")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(repo)])?.all().await?.results::<Record>()?;
    if rows.len() > 100000 {
        return fail("RepoTooLarge", 400);
    }
    let mut hash = crate::atproto_space_kem::LtHash::default();
    let mut pairs = Vec::new();
    for row in rows {
        hash.update(&row.collection, &row.rkey, &row.cid, false);
        let Ok(value) = serde_json::from_str::<Value>(&row.value_json) else {
            return fail("InvalidRecord", 500);
        };
        pairs.push((format!("{}/{}", row.collection, row.rkey), value));
    }
    let digest = hash.digest();
    let current = db.prepare("SELECT MAX(revision) AS rev FROM atproto_space_record_ops WHERE space_uri=?1 AND repo_did=?2")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(repo)])?.first::<Value>(None).await?;
    if !current.is_some_and(|v| v["rev"] == rev) {
        return fail("ConcurrentWrite", 409);
    }
    let meta = json!({"$type":"atproto-space-repo","ver":1,"space":uri,"repo":repo,"rev":rev,"data":{"$bytes":STANDARD.encode(digest)}});
    let Some(bytes) = write(&meta, &pairs) else {
        return fail("InternalError", 500);
    };
    let mut response = Response::from_bytes(bytes)?;
    response
        .headers_mut()
        .set("Content-Type", "application/vnd.dasl.star")?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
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

pub(super) async fn get_repo(req: Request, env: &Env) -> Result<Response> {
    if req
        .headers()
        .get("Authorization")?
        .is_some_and(|s| s.starts_with("Atproto-Space-Credential "))
    {
        return super::atproto_space_sync::read(req, env, "getRepo").await;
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
    repo_response(&req, env, uri, &actor.atproto_did, false).await
}

/// Verify and replace the authenticated account's space repository.
pub(super) async fn import_repo(mut req: Request, env: &Env) -> Result<Response> {
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    if req.method() != Method::Post {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return fail("RateLimitExceeded", 429);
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
    let bytes = req.bytes().await?;
    if bytes.len() > 16 * 1024 * 1024 {
        return fail("InvalidRepoFile", 413);
    }
    let Some((meta, pairs)) = read(&bytes) else {
        return fail("InvalidRepoFile", 400);
    };
    if meta["$type"] != "atproto-space-repo" || meta["ver"] != 1 {
        return fail("InvalidRepoFile", 400);
    }
    if meta["repo"] != actor.atproto_did {
        return fail("RepoMismatch", 400);
    }
    let Some(uri) = meta["space"].as_str() else {
        return fail("InvalidRepoFile", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidRepoFile", 400);
    };
    if token.starts_with("bdbat_") {
        if !super::atproto_spaces::access(env, &token, &actor, uri, "read", None, false).await? {
            return fail("NotAuthorized", 403);
        }
        for action in ["create", "update", "delete"] {
            if !super::atproto_spaces::access(
                env,
                &token,
                &actor,
                uri,
                action,
                Some("__all__"),
                false,
            )
            .await?
            {
                return fail("NotAuthorized", 403);
            }
        }
    }
    if !meta["rev"].as_str().is_some_and(valid_tid) {
        return fail("InvalidRepoFile", 400);
    }
    let db = env.d1("DB")?;
    let Some(space) = db
        .prepare("SELECT policy_json,policy_type,revision FROM atproto_spaces WHERE uri=?1")
        .bind_refs([&D1Type::Text(uri)])?
        .first::<Value>(None)
        .await?
    else {
        return fail("SpaceNotFound", 400);
    };
    let policy: Value = serde_json::from_str(space["policy_json"].as_str().unwrap_or("null"))
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let allowed = if authority == actor.atproto_did {
        true
    } else if space["policy_type"] == "members" {
        let member = db
            .prepare("SELECT can_write FROM atproto_space_members WHERE space_uri=?1 AND did=?2")
            .bind_refs([&D1Type::Text(uri), &D1Type::Text(&actor.atproto_did)])?
            .first::<Value>(None)
            .await?;
        member.map_or(policy["publicWrite"] == true, |m| m["can_write"] == 1)
    } else if space["policy_type"] == "managed" {
        let Some((_, write)) = super::atproto_space_sync::managed_access(
            env,
            authority,
            &policy,
            uri,
            Some(&actor.atproto_did),
            None,
        )
        .await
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
    let mut hash = crate::atproto_space_kem::LtHash::default();
    let mut records = Vec::new();
    let mut prev = String::new();
    for (key, value) in pairs {
        let Some((collection, rkey)) = key.split_once('/') else {
            return fail("InvalidRepoFile", 400);
        };
        if key <= prev
            || !crate::atproto_data::valid_nsid(collection)
            || !crate::atproto_data::valid_rkey(rkey)
            || matches!(rkey, "." | "..")
        {
            return fail("InvalidRepoFile", 400);
        }
        let Ok(cid) = crate::atproto_data::record_cid(&value, collection) else {
            return fail("InvalidRepoFile", 400);
        };
        let cid = cid.to_string();
        hash.update(collection, rkey, &cid, false);
        if !super::atproto_space_records::protected(collection) {
            records.push((
                collection.to_owned(),
                rkey.to_owned(),
                cid,
                value.to_string(),
            ));
        }
        prev = key;
    }
    if meta["data"]["$bytes"] != STANDARD.encode(hash.digest()) {
        return fail("InvalidRepoFile", 400);
    }
    #[derive(Deserialize)]
    struct Old {
        collection: String,
        rkey: String,
        cid: String,
    }
    let old = db.prepare("SELECT collection,rkey,cid FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 LIMIT 1001")
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(&actor.atproto_did)])?.all().await?.results::<Old>()?;
    if old.len() > 1000 || records.len() > 1000 {
        return fail("RepoTooLarge", 400);
    }
    let Some(rev) = super::atproto_records_worker::tid(
        worker::Date::now().as_millis() * 1000,
        space["revision"].as_str().unwrap_or(""),
        0,
    ) else {
        return fail("InternalError", 500);
    };
    let nonce = uuid::Uuid::new_v4().to_string();
    let mut statements = vec![
        db.prepare(
            "UPDATE atproto_spaces SET revision=?1,write_nonce=?2 WHERE uri=?3 AND revision=?4",
        )
        .bind_refs([
            &D1Type::Text(&rev),
            &D1Type::Text(&nonce),
            &D1Type::Text(uri),
            &D1Type::Text(space["revision"].as_str().unwrap_or("")),
        ])?,
    ];
    for row in old {
        if super::atproto_space_records::protected(&row.collection) {
            continue;
        }
        statements.push(db.prepare("DELETE FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?5)")
            .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&row.collection),&D1Type::Text(&row.rkey),&D1Type::Text(&nonce)])?);
        statements.push(db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,prev) SELECT ?1,?2,?3,?4,?5,?6 WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?7)")
            .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&rev),&D1Type::Text(&row.collection),&D1Type::Text(&row.rkey),&D1Type::Text(&row.cid),&D1Type::Text(&nonce)])?);
    }
    // A replacement has one operation per path. Remove the intermediate delete
    // operation when the same path is present in the imported archive.
    for (collection, rkey, cid, value) in records {
        statements.push(db.prepare("INSERT INTO atproto_space_records(space_uri,repo_did,collection,rkey,cid,value_json,revision) SELECT ?1,?2,?3,?4,?5,?6,?7 WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?8)")
            .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&collection),&D1Type::Text(&rkey),&D1Type::Text(&cid),&D1Type::Text(&value),&D1Type::Text(&rev),&D1Type::Text(&nonce)])?);
        statements.push(db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,cid) SELECT ?1,?2,?3,?4,?5,?6 WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?7) ON CONFLICT(space_uri,repo_did,revision,collection,rkey) DO UPDATE SET cid=excluded.cid")
            .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&rev),&D1Type::Text(&collection),&D1Type::Text(&rkey),&D1Type::Text(&cid),&D1Type::Text(&nonce)])?);
    }
    let result = db.batch(statements).await?;
    if result[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        return fail("ConcurrentWrite", 409);
    }
    Response::from_json(&json!({}))
}

/// Read only blobs actually referenced by this writer's private space records.
pub(super) async fn blob_query(
    req: &Request,
    env: &Env,
    uri: &str,
    repo: &str,
    list: bool,
) -> Result<Response> {
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    let p: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let db = env.d1("DB")?;
    let references = "FROM atproto_space_records r JOIN forum_accounts a ON a.atproto_did=r.repo_did JOIN atproto_blobs b ON b.account_id=a.id WHERE r.space_uri=?1 AND r.repo_did=?2 AND a.status='active' AND EXISTS(SELECT 1 FROM json_tree(r.value_json) j WHERE j.type='object' AND json_extract(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$.\"$type\"')='blob' AND json_extract(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$.ref.\"$link\"')=b.cid) AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE s.subject_key=a.atproto_did || '#' || b.cid AND s.takedown=1)";
    if list {
        let Some(limit) = p
            .get("limit")
            .map_or(Some(500), |v| v.parse::<i32>().ok())
            .filter(|v| (1..=1000).contains(v))
        else {
            return fail("InvalidRequest", 400);
        };
        let cursor = p.get("cursor").map_or("", String::as_str);
        #[derive(Deserialize)]
        struct Row {
            cid: String,
        }
        let rows = db
            .prepare(&format!(
                "SELECT DISTINCT b.cid {references} AND b.cid>?3 ORDER BY b.cid LIMIT ?4"
            ))
            .bind_refs([
                &D1Type::Text(uri),
                &D1Type::Text(repo),
                &D1Type::Text(cursor),
                &D1Type::Integer(limit + 1),
            ])?
            .all()
            .await?
            .results::<Row>()?;
        let more = rows.len() > limit as usize;
        let cids = rows
            .into_iter()
            .take(limit as usize)
            .map(|r| r.cid)
            .collect::<Vec<_>>();
        let mut body = json!({"cids":cids});
        if more {
            body["cursor"] = json!(cids.last());
        }
        return Response::from_json(&body);
    }
    let Some(cid) = p
        .get("cid")
        .and_then(|v| v.parse::<cid::Cid>().ok())
        .filter(|v| v.codec() == 0x55)
    else {
        return fail("InvalidRequest", 400);
    };
    #[derive(Deserialize)]
    struct Blob {
        object_key: String,
        mime_type: String,
    }
    let Some(row) = db
        .prepare(&format!(
            "SELECT DISTINCT b.object_key,b.mime_type {references} AND b.cid=?3 LIMIT 1"
        ))
        .bind_refs([
            &D1Type::Text(uri),
            &D1Type::Text(repo),
            &D1Type::Text(&cid.to_string()),
        ])?
        .first::<Blob>(None)
        .await?
    else {
        return fail("BlobNotFound", 404);
    };
    let Some(object) = env
        .bucket("OBJECTS")?
        .get(&row.object_key)
        .execute()
        .await?
    else {
        return fail("BlobNotFound", 404);
    };
    let Some(body) = object.body() else {
        return fail("BlobNotFound", 404);
    };
    let mut response = Response::from_body(body.response_body()?)?;
    response.headers_mut().set("Content-Type", &row.mime_type)?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    response
        .headers_mut()
        .set("X-Content-Type-Options", "nosniff")?;
    Ok(response)
}

pub(super) async fn get_blob(req: Request, env: &Env, list: bool) -> Result<Response> {
    if req
        .headers()
        .get("Authorization")?
        .is_some_and(|s| s.starts_with("Atproto-Space-Credential "))
    {
        return super::atproto_space_sync::read(
            req,
            env,
            if list { "listBlobs" } else { "getBlob" },
        )
        .await;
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
    blob_query(&req, env, uri, &actor.atproto_did, list).await
}

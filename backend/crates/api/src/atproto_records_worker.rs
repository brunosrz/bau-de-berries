//! Persistent XRPC repository records and signed commit history.
use super::{
    atproto_repository_signing_key, atproto_session_from_token, bearer_token,
    request_origin_allowed,
};
use crate::{
    atproto_data::{encode_record, parse_at_uri, record_cid},
    atproto_repo::{build_mst, sign_repository_commit},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use cid::Cid;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Account {
    id: String,
    atproto_did: String,
}
#[derive(Deserialize)]
struct Record {
    collection: String,
    rkey: String,
    cid: String,
    value_json: String,
}
#[derive(Deserialize)]
struct Head {
    rev: String,
    commit_cid: String,
    commit_bytes: String,
}

fn error(code: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error": code, "message": code}))?.with_status(status))
}

fn valid_path(collection: &str, rkey: &str) -> bool {
    rkey != "."
        && rkey != ".."
        && parse_at_uri(&format!(
            "at://did:plc:abcdefghijklmnopqrstuvwx/{collection}/{rkey}"
        ))
        .is_ok()
}

pub(super) fn tid(now_micros: u64, previous: &str, clock: u16) -> Option<String> {
    const ALPHABET: &[u8] = b"234567abcdefghijklmnopqrstuvwxyz";
    let prior = if previous.is_empty() {
        0
    } else {
        if previous.len() != 13 {
            return None;
        }
        previous.bytes().try_fold(0u64, |n, c| {
            let digit = ALPHABET.iter().position(|b| *b == c)? as u64;
            n.checked_mul(32)?.checked_add(digit)
        })?
    };
    let mut value = now_micros
        .checked_mul(1024)?
        .checked_add(u64::from(clock & 1023))?
        .max(prior.checked_add(1)?);
    let mut out = [b'2'; 13];
    for byte in out.iter_mut().rev() {
        *byte = ALPHABET[(value & 31) as usize];
        value >>= 5;
    }
    if value != 0 {
        return None;
    }
    String::from_utf8(out.to_vec()).ok()
}

/// Interaction gates can only govern the post with the same key in their
/// owner's repository. Validate references before signing a repository commit.
fn valid_interaction_gate(collection: &str, rkey: &str, did: &str, value: &Value) -> bool {
    if !matches!(
        collection,
        "app.bsky.feed.threadgate" | "app.bsky.feed.postgate"
    ) {
        return true;
    }
    let expected = format!("at://{did}/app.bsky.feed.post/{rkey}");
    if value["post"].as_str() != Some(expected.as_str()) || !value["createdAt"].is_string() {
        return false;
    }
    let (field, limit) = if collection == "app.bsky.feed.threadgate" {
        ("hiddenReplies", 300)
    } else {
        ("detachedEmbeddingUris", 50)
    };
    if let Some(items) = value.get(field) {
        let Some(items) = items.as_array().filter(|items| items.len() <= limit) else {
            return false;
        };
        if items.iter().any(|item| {
            !item.as_str().is_some_and(|uri| {
                parse_at_uri(uri).is_ok_and(|uri| uri.collection == "app.bsky.feed.post")
            })
        }) {
            return false;
        }
    }
    let rules = if collection == "app.bsky.feed.threadgate" {
        "allow"
    } else {
        "embeddingRules"
    };
    value
        .get(rules)
        .is_none_or(|rules| rules.as_array().is_some_and(|rules| rules.len() <= 5))
}

async fn account(env: &Env, repo: &str) -> Result<Option<Account>> {
    let short = repo
        .strip_suffix(".social.baudeberries.com")
        .unwrap_or(repo);
    env.d1("DB")?.prepare("SELECT id, atproto_did FROM forum_accounts WHERE status = 'active' AND (atproto_did = ?1 OR handle = ?2) LIMIT 1")
        .bind_refs([&D1Type::Text(repo), &D1Type::Text(short)])?.first(None).await
}

fn response(value: &Value, origin: Option<&str>) -> Result<Response> {
    super::api_cors_response(Response::from_json(value)?, origin)
}

fn query(request: &Request) -> Result<BTreeMap<String, String>> {
    Ok(request.url()?.query_pairs().into_owned().collect())
}

/// Read-only synchronization endpoints for repository consumers.
pub async fn sync_query(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params = query(&request)?;
    let db = env.d1("DB")?;
    if matches!(method, "listHosts" | "getHostStatus") {
        #[derive(Deserialize)]
        struct Host {
            hostname: String,
            account_count: i64,
        }
        if method == "getHostStatus" {
            let Some(host) = params.get("hostname").filter(|host| {
                crate::atproto_oauth::public_https_url(&format!("https://{host}"))
                    .is_some_and(|url| url.host_str() == Some(host.as_str()) && url.path() == "/")
            }) else {
                return error("InvalidRequest", 400);
            };
            let row = db.prepare("SELECT substr(pds,9) AS hostname,COUNT(*) AS account_count FROM atproto_federated_repos WHERE pds=?1 GROUP BY pds")
              .bind_refs([&D1Type::Text(&format!("https://{host}"))])?.first::<Host>(None).await?;
            let Some(row) = row else {
                return error("HostNotFound", 400);
            };
            return response(
                &json!({"hostname":row.hostname,"accountCount":row.account_count}),
                origin.as_deref(),
            );
        }
        let Some(limit) = params
            .get("limit")
            .map_or(Some(200), |v| v.parse::<i32>().ok())
            .filter(|n| (1..=1000).contains(n))
        else {
            return error("InvalidRequest", 400);
        };
        let cursor = params.get("cursor").map_or("", String::as_str);
        let rows = db.prepare("SELECT substr(pds,9) AS hostname,COUNT(*) AS account_count FROM atproto_federated_repos WHERE pds LIKE 'https://%' AND substr(pds,9)>?1 GROUP BY pds ORDER BY hostname LIMIT ?2")
          .bind_refs([&D1Type::Text(cursor), &D1Type::Integer(limit+1)])?.all().await?.results::<Host>()?;
        let more = rows.len() > limit as usize;
        let next = if more {
            Some(rows[limit as usize - 1].hostname.clone())
        } else {
            None
        };
        let hosts: Vec<_> = rows
            .into_iter()
            .take(limit as usize)
            .map(|row| json!({"hostname":row.hostname,"accountCount":row.account_count}))
            .collect();
        return response(&json!({"hosts":hosts,"cursor":next}), origin.as_deref());
    }
    if method == "listReposByCollection" {
        #[derive(Deserialize)]
        struct Row {
            id: String,
            atproto_did: String,
        }
        let Some(collection) = params.get("collection").filter(|c| valid_path(c, "test")) else {
            return error("InvalidRequest", 400);
        };
        let Some(limit) = params
            .get("limit")
            .map_or(Some(500), |v| v.parse::<i32>().ok())
            .filter(|n| (1..=2000).contains(n))
        else {
            return error("InvalidRequest", 400);
        };
        let cursor = params.get("cursor").map_or("", String::as_str);
        let rows=db.prepare("SELECT a.id,a.atproto_did FROM forum_accounts a WHERE a.status='active' AND a.id>?1 AND EXISTS(SELECT 1 FROM atproto_repo_records r WHERE r.account_id=a.id AND r.collection=?2) ORDER BY a.id LIMIT ?3")
            .bind_refs([&D1Type::Text(cursor),&D1Type::Text(collection),&D1Type::Integer(limit+1)])?.all().await?.results::<Row>()?;
        let more = rows.len() > limit as usize;
        let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
        let next = if more {
            rows.last().map(|r| r.id.clone())
        } else {
            None
        };
        let repos: Vec<_> = rows
            .into_iter()
            .map(|r| json!({"did":r.atproto_did}))
            .collect();
        return response(&json!({"repos":repos,"cursor":next}), origin.as_deref());
    }
    if method == "listRepos" {
        #[derive(Deserialize)]
        struct RepoRow {
            id: String,
            atproto_did: String,
            rev: String,
            commit_cid: String,
        }
        let limit = params
            .get("limit")
            .map_or(Some(500), |v| v.parse::<i32>().ok())
            .filter(|v| (1..=1000).contains(v));
        let Some(limit) = limit else {
            return error("InvalidRequest", 400);
        };
        let cursor = params.get("cursor").map(String::as_str).unwrap_or("");
        let rows = db.prepare("SELECT a.id, a.atproto_did, h.rev, h.commit_cid FROM forum_accounts a JOIN atproto_repo_heads h ON h.account_id = a.id WHERE a.status = 'active' AND h.rev <> '' AND a.id > ?1 ORDER BY a.id LIMIT ?2")
            .bind_refs([&D1Type::Text(cursor), &D1Type::Integer(limit + 1)])?.all().await?.results::<RepoRow>()?;
        let more = rows.len() > limit as usize;
        let mut repos = Vec::new();
        let mut next = None;
        for row in rows.into_iter().take(limit as usize) {
            next = Some(row.id);
            repos.push(json!({"did": row.atproto_did, "head": row.commit_cid, "rev": row.rev, "active": true}));
        }
        return response(
            &json!({"repos": repos, "cursor": if more { next } else { None }}),
            origin.as_deref(),
        );
    }
    let Some(did) = params.get("did").filter(|d| d.starts_with("did:")) else {
        return error("InvalidRequest", 400);
    };
    let Some(account) = account(env, did).await? else {
        return error("RepoNotFound", 400);
    };
    if method == "getHead" {
        let head = ensure_head(env, &account).await?;
        return response(&json!({"root":head.commit_cid}), origin.as_deref());
    }
    if method == "getBlocks" {
        let cids: Vec<_> = request
            .url()?
            .query_pairs()
            .filter(|(k, _)| k == "cids")
            .map(|(_, v)| v.parse::<Cid>())
            .collect::<std::result::Result<_, _>>()
            .map_err(|_| worker::Error::RustError("Invalid CID".into()))?;
        if cids.is_empty() || cids.len() > 500 {
            return error("InvalidRequest", 400);
        }
        let unique: std::collections::BTreeSet<_> = cids.into_iter().collect();
        let names: Vec<_> = unique.iter().map(ToString::to_string).collect();
        let names =
            serde_json::to_string(&names).map_err(|e| worker::Error::RustError(e.to_string()))?;
        #[derive(Deserialize)]
        struct Block {
            cid: String,
            bytes_base64: String,
        }
        let rows = db.prepare("SELECT DISTINCT b.cid, b.bytes_base64 FROM atproto_repo_blocks b JOIN atproto_repo_event_blocks eb ON eb.cid = b.cid JOIN atproto_repo_events e ON e.seq = eb.event_seq WHERE e.account_id = ?1 AND b.cid IN (SELECT value FROM json_each(?2))")
            .bind_refs([&D1Type::Text(&account.id), &D1Type::Text(&names)])?.all().await?.results::<Block>()?;
        if rows.len() != unique.len() {
            return error("BlockNotFound", 400);
        }
        let mut blocks = crate::atproto_repo::Blocks::new();
        for row in rows {
            let cid = row
                .cid
                .parse()
                .map_err(|_| worker::Error::RustError("Invalid stored CID".into()))?;
            let bytes = STANDARD
                .decode(row.bytes_base64)
                .map_err(|_| worker::Error::RustError("Invalid stored block".into()))?;
            blocks.insert(cid, bytes);
        }
        let car = crate::atproto_repo::export_car_with_roots(&[], &blocks)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        let mut result = Response::from_bytes(car)?;
        result
            .headers_mut()
            .set("Content-Type", "application/vnd.ipld.car")?;
        return super::api_cors_response(result, origin.as_deref());
    }
    let head = ensure_head(env, &account).await?;
    match method {
        "getLatestCommit" => response(
            &json!({"cid": head.commit_cid, "rev": head.rev}),
            origin.as_deref(),
        ),
        "getRepoStatus" => response(
            &json!({"did": account.atproto_did, "active": true, "rev": head.rev}),
            origin.as_deref(),
        ),
        _ => error("MethodNotAllowed", 405),
    }
}

fn encode_event_blocks(blocks: &crate::atproto_repo::Blocks) -> Result<String> {
    let rows: Vec<_> = blocks
        .iter()
        .map(|(cid, bytes)| json!({"cid": cid.to_string(), "bytes": STANDARD.encode(bytes)}))
        .collect();
    let encoded =
        serde_json::to_string(&rows).map_err(|e| worker::Error::RustError(e.to_string()))?;
    if encoded.len() > 1_000_000 {
        return Err(worker::Error::RustError(
            "Repository event exceeds D1 size limit".into(),
        ));
    }
    Ok(encoded)
}

async fn ensure_head(env: &Env, account: &Account) -> Result<Head> {
    let db = env.d1("DB")?;
    let id = D1Type::Text(&account.id);
    db.prepare("INSERT OR IGNORE INTO atproto_repo_heads (account_id) VALUES (?1)")
        .bind_refs([&id])?
        .run()
        .await?;
    let Some(mut head) = db
        .prepare(
            "SELECT rev, commit_cid, commit_bytes FROM atproto_repo_heads WHERE account_id = ?1",
        )
        .bind_refs([&id])?
        .first::<Head>(None)
        .await?
    else {
        return Err(worker::Error::RustError(
            "Repository head unavailable".into(),
        ));
    };
    if head.rev.is_empty() {
        let Some(rev) = tid(worker::Date::now().as_millis() * 1000, "", 0) else {
            return Err(worker::Error::RustError("Invalid revision".into()));
        };
        let mst =
            build_mst(&BTreeMap::new()).map_err(|e| worker::Error::RustError(e.to_string()))?;
        let key = atproto_repository_signing_key(env, &account.atproto_did)?;
        let commit = sign_repository_commit(&key, &account.atproto_did, &rev, mst.root)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        let cid = commit.cid.to_string();
        let bytes = STANDARD.encode(&commit.bytes);
        let mut blocks = mst.blocks;
        blocks.insert(commit.cid, commit.bytes);
        let encoded_blocks = encode_event_blocks(&blocks)?;
        let result = db.batch(vec![
            db.prepare("INSERT INTO atproto_repo_events (account_id, previous_rev, rev, commit_cid, commit_bytes, operations_json) VALUES (?1, '', ?2, ?3, ?4, '[]')")
                .bind_refs([&id, &D1Type::Text(&rev), &D1Type::Text(&cid), &D1Type::Text(&bytes)])?,
            db.prepare("INSERT OR IGNORE INTO atproto_repo_blocks (cid, bytes_base64) SELECT json_extract(value, '$.cid'), json_extract(value, '$.bytes') FROM json_each(?1)")
                .bind_refs([&D1Type::Text(&encoded_blocks)])?,
            db.prepare("INSERT INTO atproto_repo_event_blocks (event_seq, cid) SELECT seq, json_extract(value, '$.cid') FROM atproto_repo_events, json_each(?3) WHERE account_id = ?1 AND rev = ?2")
                .bind_refs([&id, &D1Type::Text(&rev), &D1Type::Text(&encoded_blocks)])?,
        ]).await;
        if result.is_err() {
            let current = db.prepare("SELECT rev, commit_cid, commit_bytes FROM atproto_repo_heads WHERE account_id = ?1")
                .bind_refs([&id])?.first::<Head>(None).await?;
            return current
                .filter(|h| !h.rev.is_empty())
                .ok_or_else(|| worker::Error::RustError("Repository conflict".into()));
        }
        head = Head {
            rev,
            commit_cid: cid,
            commit_bytes: bytes,
        };
    }
    Ok(head)
}

/// Reports the authenticated account's repository and blob inventory.
pub(super) async fn account_status(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if session.status != "active" || session.privileged == 0 && !token.starts_with("bdbat_") {
        return error("Forbidden", 403);
    }
    let Some(account) = account(env, &session.atproto_did).await? else {
        return error("AccountNotFound", 404);
    };
    let head = ensure_head(env, &account).await?;
    let (_, _, blocks) = snapshot(env, &account).await?;
    let counts=env.d1("DB")?.prepare("SELECT
      (SELECT COUNT(*) FROM atproto_repo_records WHERE account_id=?1) AS records,
      (SELECT COUNT(DISTINCT cid) FROM atproto_record_blobs WHERE account_id=?1) AS expected,
      (SELECT COUNT(*) FROM atproto_blobs WHERE account_id=?1) AS imported,
      (SELECT COUNT(*) FROM atproto_drafts WHERE account_id=?1)+(SELECT COUNT(*) FROM forum_bookmarks WHERE account_id=?1) AS private_values")
      .bind_refs([&D1Type::Text(&account.id)])?.first::<Value>(None).await?;
    let Some(counts) = counts else {
        return error("RepositoryUnavailable", 500);
    };
    let mut result = response(
        &json!({"activated":true,"validDid":true,"repoCommit":head.commit_cid,
      "repoRev":head.rev,"repoBlocks":blocks.len(),"indexedRecords":counts["records"],
      "privateStateValues":counts["private_values"],"expectedBlobs":counts["expected"],"importedBlobs":counts["imported"]}),
        origin.as_deref(),
    )?;
    result
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(result)
}

/// Returns a complete signed CAR snapshot of the public repository.
pub async fn get_repo(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params = query(&request)?;
    let Some(did) = params.get("did").filter(|d| d.starts_with("did:")) else {
        return error("InvalidRequest", 400);
    };
    let Some(account) = account(env, did).await? else {
        return error("RepoNotFound", 400);
    };
    let (commit_cid, _, blocks) = snapshot(env, &account).await?;
    let car = crate::atproto_repo::export_car(commit_cid, &blocks)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut response = Response::from_bytes(car)?;
    response
        .headers_mut()
        .set("Content-Type", "application/vnd.ipld.car")?;
    super::api_cors_response(response, origin.as_deref())
}

async fn snapshot(env: &Env, account: &Account) -> Result<(Cid, Cid, crate::atproto_repo::Blocks)> {
    let mut head = ensure_head(env, account).await?;
    let db = env.d1("DB")?;
    let id = D1Type::Text(&account.id);
    // Read the head and records in one D1 batch to avoid exporting mixed revisions.
    let results = db.batch(vec![
        db.prepare("SELECT rev, commit_cid, commit_bytes FROM atproto_repo_heads WHERE account_id = ?1").bind_refs([&id])?,
        db.prepare("SELECT collection, rkey, cid, value_json FROM atproto_repo_records WHERE account_id = ?1 ORDER BY collection, rkey LIMIT 100001").bind_refs([&id])?,
    ]).await?;
    if let Some(current) = results[0].results::<Head>()?.into_iter().next() {
        head = current;
    }
    let rows = results[1].results::<Record>()?;
    if rows.len() > 100000 {
        return Err(worker::Error::RustError(
            "Repository exceeds snapshot limit".into(),
        ));
    }
    let mut entries = BTreeMap::new();
    let mut blocks = crate::atproto_repo::Blocks::new();
    for row in rows {
        let value: Value = serde_json::from_str(&row.value_json)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        let cid: Cid = row
            .cid
            .parse()
            .map_err(|_| worker::Error::RustError("Invalid stored CID".into()))?;
        if record_cid(&value, &row.collection).ok() != Some(cid) {
            return Err(worker::Error::RustError(
                "Stored record CID mismatch".into(),
            ));
        }
        let bytes = encode_record(&value, &row.collection)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        blocks.insert(cid, bytes);
        entries.insert(format!("{}/{}", row.collection, row.rkey), cid);
    }
    let mst = build_mst(&entries).map_err(|e| worker::Error::RustError(e.to_string()))?;
    blocks.extend(mst.blocks);
    let commit_cid: Cid = head
        .commit_cid
        .parse()
        .map_err(|_| worker::Error::RustError("Invalid head CID".into()))?;
    let bytes = STANDARD
        .decode(head.commit_bytes)
        .map_err(|_| worker::Error::RustError("Invalid head bytes".into()))?;
    blocks.insert(commit_cid, bytes);
    Ok((commit_cid, mst.root, blocks))
}

pub async fn sync_record(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params = query(&request)?;
    let (Some(did), Some(collection), Some(rkey)) = (
        params.get("did"),
        params.get("collection"),
        params.get("rkey"),
    ) else {
        return error("InvalidRequest", 400);
    };
    if !did.starts_with("did:") || !valid_path(collection, rkey) {
        return error("InvalidRequest", 400);
    }
    let Some(account) = account(env, did).await? else {
        return error("RepoNotFound", 400);
    };
    let (commit, root, blocks) = snapshot(env, &account).await?;
    let (mut proof, record) =
        crate::atproto_repo::mst_proof(root, &blocks, &format!("{collection}/{rkey}"))
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
    proof.insert(
        commit,
        blocks
            .get(&commit)
            .ok_or_else(|| worker::Error::RustError("Missing commit".into()))?
            .clone(),
    );
    if let Some(cid) = record {
        proof.insert(
            cid,
            blocks
                .get(&cid)
                .ok_or_else(|| worker::Error::RustError("Missing record".into()))?
                .clone(),
        );
    }
    let car = crate::atproto_repo::export_car(commit, &proof)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut result = Response::from_bytes(car)?;
    result
        .headers_mut()
        .set("Content-Type", "application/vnd.ipld.car")?;
    super::api_cors_response(result, origin.as_deref())
}

pub async fn describe_repo(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params = query(&request)?;
    let Some(repo) = params.get("repo") else {
        return error("InvalidRequest", 400);
    };
    let Some(account) = account(env, repo).await? else {
        return error("RepoNotFound", 400);
    };
    #[derive(Deserialize)]
    struct Collection {
        collection: String,
    }
    let rows=env.d1("DB")?.prepare("SELECT DISTINCT collection FROM atproto_repo_records WHERE account_id=?1 ORDER BY collection")
        .bind_refs([&D1Type::Text(&account.id)])?.all().await?.results::<Collection>()?;
    let short = env
        .d1("DB")?
        .prepare("SELECT handle FROM forum_accounts WHERE id=?1")
        .bind_refs([&D1Type::Text(&account.id)])?
        .first::<String>(Some("handle"))
        .await?
        .ok_or_else(|| worker::Error::RustError("Missing account handle".into()))?;
    let handle = format!("{short}.social.baudeberries.com");
    let doc = super::atproto_account_did_document(env, &account.atproto_did, &handle)?;
    response(
        &json!({"did":account.atproto_did,"handle":handle,"didDoc":doc,
      "collections":rows.into_iter().map(|r|r.collection).collect::<Vec<_>>(),"handleIsCorrect":true}),
        origin.as_deref(),
    )
}

pub async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    let read = matches!(method, "getRecord" | "listRecords");
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if (read && request.method() != Method::Get) || (!read && request.method() != Method::Post) {
        return error("MethodNotAllowed", 405);
    }
    if read {
        let params = query(&request)?;
        let (Some(repo), Some(collection)) = (params.get("repo"), params.get("collection")) else {
            return error("InvalidRequest", 400);
        };
        if !valid_path(collection, "test") {
            return error("InvalidRequest", 400);
        }
        let Some(account) = account(env, repo).await? else {
            return error("RepoNotFound", 400);
        };
        let db = env.d1("DB")?;
        let id = D1Type::Text(&account.id);
        let col = D1Type::Text(collection);
        if method == "getRecord" {
            let Some(key) = params.get("rkey").filter(|k| valid_path(collection, k)) else {
                return error("InvalidRequest", 400);
            };
            let row = db.prepare("SELECT collection, rkey, cid, value_json FROM atproto_visible_repo_records WHERE account_id = ?1 AND collection = ?2 AND rkey = ?3")
                .bind_refs([&id, &col, &D1Type::Text(key)])?.first::<Record>(None).await?;
            let Some(row) = row else {
                return error("RecordNotFound", 400);
            };
            if params.get("cid").is_some_and(|cid| cid != &row.cid) {
                return error("RecordNotFound", 400);
            }
            let value: Value = serde_json::from_str(&row.value_json)
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            return response(
                &json!({"uri": format!("at://{}/{}/{}", account.atproto_did, row.collection, row.rkey), "cid": row.cid, "value": value}),
                origin.as_deref(),
            );
        }
        let limit = params
            .get("limit")
            .map_or(Some(50), |s| s.parse::<u32>().ok())
            .filter(|n| (1..=100).contains(n));
        let Some(limit) = limit else {
            return error("InvalidRequest", 400);
        };
        let reverse = params.get("reverse").is_some_and(|s| s == "true");
        let cursor = params.get("cursor").map(String::as_str).unwrap_or("");
        let sql = if reverse {
            "SELECT collection, rkey, cid, value_json FROM atproto_visible_repo_records WHERE account_id = ?1 AND collection = ?2 AND (?3 = '' OR rkey > ?3) ORDER BY rkey ASC LIMIT ?4"
        } else {
            "SELECT collection, rkey, cid, value_json FROM atproto_visible_repo_records WHERE account_id = ?1 AND collection = ?2 AND (?3 = '' OR rkey < ?3) ORDER BY rkey DESC LIMIT ?4"
        };
        let rows = db
            .prepare(sql)
            .bind_refs([
                &id,
                &col,
                &D1Type::Text(cursor),
                &D1Type::Integer(limit as i32 + 1),
            ])?
            .all()
            .await?
            .results::<Record>()?;
        let more = rows.len() > limit as usize;
        let mut records = Vec::new();
        let mut next = None;
        for row in rows.into_iter().take(limit as usize) {
            let value: Value = serde_json::from_str(&row.value_json)
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            next = Some(row.rkey.clone());
            records.push(json!({"uri": format!("at://{}/{}/{}", account.atproto_did, row.collection, row.rkey), "cid": row.cid, "value": value}));
        }
        return response(
            &json!({"records": records, "cursor": if more { next } else { None }}),
            origin.as_deref(),
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(viewer) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if viewer.status != "active" {
        return error("AccountTakedown", 403);
    }
    let mut request = request;
    let bytes = request.bytes().await?;
    if bytes.len() > 64 * 1024 {
        return error("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(repo) = input["repo"].as_str() else {
        return error("InvalidRequest", 400);
    };
    if repo != viewer.atproto_did
        && repo != viewer.handle
        && repo != format!("{}.social.baudeberries.com", viewer.handle)
    {
        return error("Forbidden", 403);
    }
    let writes = if method == "applyWrites" {
        let Some(writes) = input["writes"].as_array() else {
            return error("InvalidRequest", 400);
        };
        if writes.is_empty() || writes.len() > 200 {
            return error("InvalidRequest", 400);
        }
        writes.clone()
    } else {
        let action = match method {
            "createRecord" => "create",
            "putRecord" => "put",
            "deleteRecord" => "delete",
            _ => return error("MethodNotAllowed", 405),
        };
        vec![
            json!({"action": action, "collection": input["collection"], "rkey": input["rkey"], "value": input["record"], "swapRecord": input.get("swapRecord")}),
        ]
    };
    let mut input = input;
    if token.starts_with("bdbat_") {
        let hash = super::hash_token(&token);
        let scope = env
            .d1("DB")?
            .prepare(
                "SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash = ?1 AND revoked = 0",
            )
            .bind_refs([&D1Type::Text(&hash)])?
            .first::<super::atproto_oauth_worker::ResourceGrant>(None)
            .await?;
        let Some(scope) = scope else {
            return error("InvalidToken", 401);
        };
        input["_oauthScope"] = json!(scope.scope);
    } else if let Some(object) = input.as_object_mut() {
        object.remove("_oauthScope");
    }
    write_records(
        env,
        &viewer.account_id,
        &viewer.atproto_did,
        input,
        writes,
        method,
        origin.as_deref(),
        Vec::new(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn write_records(
    env: &Env,
    account_id: &str,
    did: &str,
    input: Value,
    writes: Vec<Value>,
    method: &str,
    origin: Option<&str>,
    extra: Vec<worker::D1PreparedStatement>,
) -> Result<Response> {
    let db = env.d1("DB")?;
    let id = D1Type::Text(account_id);
    db.prepare("INSERT OR IGNORE INTO atproto_repo_heads (account_id) VALUES (?1)")
        .bind_refs([&id])?
        .run()
        .await?;
    let Some(head) = db
        .prepare(
            "SELECT rev, commit_cid, commit_bytes FROM atproto_repo_heads WHERE account_id = ?1",
        )
        .bind_refs([&id])?
        .first::<Head>(None)
        .await?
    else {
        return error("RepoNotFound", 400);
    };
    if input
        .get("swapCommit")
        .is_some_and(|v| v.as_str().unwrap_or("") != head.commit_cid)
    {
        return error("InvalidSwap", 400);
    }
    let rows = db.prepare("SELECT collection, rkey, cid, value_json FROM atproto_repo_records WHERE account_id = ?1 ORDER BY collection, rkey LIMIT 100001")
        .bind_refs([&id])?.all().await?.results::<Record>()?;
    if rows.len() > 100000 {
        return error("RepoTooLarge", 400);
    }
    let mut entries = BTreeMap::<String, Cid>::new();
    for row in &rows {
        let cid: Cid = row
            .cid
            .parse()
            .map_err(|_| worker::Error::RustError("Invalid stored CID".into()))?;
        entries.insert(format!("{}/{}", row.collection, row.rkey), cid);
    }
    let mut blocks = crate::atproto_repo::Blocks::new();
    let mut operations = Vec::new();
    let mut mutations = Vec::new();
    let mut required_blobs = std::collections::BTreeSet::new();
    let mut results = Vec::new();
    let mut touched = std::collections::BTreeSet::new();
    let mut next_tid = head.rev.clone();
    let now = worker::Date::now().as_millis() * 1000;
    let random = uuid::Uuid::new_v4();
    let clock = u16::from_be_bytes([random.as_bytes()[0], random.as_bytes()[1]]);
    for write in writes {
        let action = if method == "applyWrites" {
            match write["$type"].as_str() {
                Some("com.atproto.repo.applyWrites#create") => "create",
                Some("com.atproto.repo.applyWrites#update") => "update",
                Some("com.atproto.repo.applyWrites#delete") => "delete",
                _ => return error("InvalidRequest", 400),
            }
        } else {
            write["action"].as_str().unwrap_or("")
        };
        let Some(collection) = write["collection"].as_str() else {
            return error("InvalidRequest", 400);
        };
        let rkey = match write["rkey"].as_str() {
            Some(key) => key.to_owned(),
            None if action == "create" => {
                let Some(key) = tid(now, &next_tid, clock) else {
                    return error("InternalServerError", 500);
                };
                next_tid = key.clone();
                key
            }
            None => return error("InvalidRequest", 400),
        };
        if !valid_path(collection, &rkey)
            || (matches!(
                collection,
                "app.bsky.actor.contentVisibilityDeclaration"
                    | "app.bsky.notification.declaration"
                    | "chat.bsky.actor.declaration"
            ) && rkey != "self")
        {
            return error("InvalidRequest", 400);
        }
        let path = format!("{collection}/{rkey}");
        if !touched.insert(path.clone()) {
            return error("InvalidRequest", 400);
        }
        let old = entries.get(&path).copied();
        if let Some(scope) = input.get("_oauthScope").and_then(Value::as_str) {
            let effective = match action {
                "put" if old.is_some() => "update",
                "put" => "create",
                other => other,
            };
            if !crate::atproto_oauth::permits_record(scope, collection, effective) {
                return error("InsufficientScope", 403);
            }
        }
        if action == "create" && old.is_some() {
            return error("RecordAlreadyExists", 400);
        }
        if matches!(action, "update" | "delete") && old.is_none() {
            return error("RecordNotFound", 400);
        }
        if let Some(swap) = write.get("swapRecord").filter(|v| !v.is_null())
            && swap.as_str() != old.as_ref().map(ToString::to_string).as_deref()
        {
            return error("InvalidSwap", 400);
        }
        let uri = format!("at://{}/{path}", did);
        if collection == "app.bsky.graph.verification" && extra.is_empty() && old.is_some() {
            let managed = db
                .prepare("SELECT uri FROM ozone_verifications WHERE uri=?1 AND revoked_at IS NULL")
                .bind_refs([&D1Type::Text(&uri)])?
                .first::<String>(Some("uri"))
                .await?;
            if managed.is_some() {
                return error("Forbidden", 403);
            }
        }
        if action == "delete" {
            entries.remove(&path);
            operations.push(json!({"action": "delete", "path": path, "cid": null, "prev": old.map(|c| c.to_string())}));
            mutations.push(json!({"action": "delete", "collection": collection, "rkey": rkey}));
            results.push(json!({"$type": "com.atproto.repo.applyWrites#deleteResult"}));
        } else if matches!(action, "create" | "update" | "put") {
            let value = &write["value"];
            if collection == "app.bsky.feed.post" {
                let mut text = value["text"].as_str().unwrap_or("").to_owned();
                if let Some(facets) = value["facets"].as_array() {
                    for facet in facets {
                        for feature in facet["features"].as_array().into_iter().flatten() {
                            if feature["$type"] == "app.bsky.richtext.facet#link"
                                && let Some(uri) = feature["uri"].as_str()
                            {
                                text.push(' ');
                                text.push_str(uri);
                            }
                        }
                    }
                }
                if super::ozone_safelink::blocked(&db, &text).await? {
                    return error("UnsafeLink", 400);
                }
            }
            if !valid_interaction_gate(collection, &rkey, did, value) {
                return error("InvalidRecord", 400);
            }
            // A follow's subject identifies the relationship. Changing it would
            // bypass the native block and notification checks.
            if matches!(
                collection,
                "app.bsky.graph.follow"
                    | "app.bsky.graph.block"
                    | "app.bsky.feed.like"
                    | "app.bsky.feed.repost"
            ) && old.is_some()
            {
                let previous = rows
                    .iter()
                    .find(|row| row.collection == collection && row.rkey == rkey)
                    .and_then(|row| serde_json::from_str::<Value>(&row.value_json).ok());
                if previous
                    .as_ref()
                    .is_some_and(|previous| previous["subject"] != value["subject"])
                {
                    return error("InvalidRecord", 400);
                }
            }
            let Some(blobs) = super::atproto_blobs::references(value) else {
                return error("InvalidBlob", 400);
            };
            required_blobs.extend(blobs.iter().cloned());
            let blob_cids: Vec<_> = blobs.iter().map(|(cid, _, _)| cid.clone()).collect();
            let Ok(bytes) = encode_record(value, collection) else {
                return error("InvalidRecord", 400);
            };
            let Ok(cid) = record_cid(value, collection) else {
                return error("InvalidRecord", 400);
            };
            blocks.insert(cid, bytes);
            entries.insert(path.clone(), cid);
            let op = if old.is_some() { "update" } else { "create" };
            operations.push(json!({"action": op, "path": path, "cid": cid.to_string(), "prev": old.map(|c| c.to_string())}));
            mutations.push(json!({"action": "put", "operation": op, "nativeId": uuid::Uuid::new_v4().to_string(), "collection": collection, "rkey": rkey, "cid": cid.to_string(), "value": value, "blobs": blob_cids}));
            let tag = if op == "create" {
                "com.atproto.repo.applyWrites#createResult"
            } else {
                "com.atproto.repo.applyWrites#updateResult"
            };
            results.push(json!({"$type": tag, "uri": uri, "cid": cid.to_string()}));
        } else {
            return error("InvalidRequest", 400);
        }
    }
    if !required_blobs.is_empty() {
        #[derive(serde::Deserialize)]
        struct Blob {
            cid: String,
            mime_type: String,
            size: i32,
        }
        let cids = serde_json::to_string(
            &required_blobs
                .iter()
                .map(|(cid, _, _)| cid)
                .collect::<Vec<_>>(),
        )
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
        let stored = db.prepare("SELECT cid,mime_type,size FROM atproto_blobs WHERE account_id=?1 AND cid IN (SELECT value FROM json_each(?2))")
            .bind_refs([&id, &D1Type::Text(&cids)])?.all().await?.results::<Blob>()?;
        if required_blobs.iter().any(|(cid, mime, size)| {
            !stored
                .iter()
                .any(|b| &b.cid == cid && &b.mime_type == mime && &b.size == size)
        }) {
            return error("BlobNotFound", 400);
        }
    }
    let Some(rev) = tid(now, &next_tid, clock) else {
        return error("InternalServerError", 500);
    };
    let Ok(mst) = build_mst(&entries) else {
        return error("InvalidRecord", 400);
    };
    let key = atproto_repository_signing_key(env, did)?;
    let commit = sign_repository_commit(&key, did, &rev, mst.root)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let commit_cid = commit.cid.to_string();
    let commit_bytes = STANDARD.encode(&commit.bytes);
    blocks.extend(mst.blocks);
    blocks.insert(commit.cid, commit.bytes);
    let encoded_blocks = encode_event_blocks(&blocks)?;
    let operations =
        serde_json::to_string(&operations).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mutations =
        serde_json::to_string(&mutations).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut statements = vec![
        db.prepare("INSERT INTO atproto_repo_events (account_id, previous_rev, rev, commit_cid, commit_bytes, operations_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
            .bind_refs([&id, &D1Type::Text(&head.rev), &D1Type::Text(&rev), &D1Type::Text(&commit_cid), &D1Type::Text(&commit_bytes), &D1Type::Text(&operations)])?,
        db.prepare("INSERT OR IGNORE INTO atproto_repo_blocks (cid, bytes_base64) SELECT json_extract(value, '$.cid'), json_extract(value, '$.bytes') FROM json_each(?1)")
            .bind_refs([&D1Type::Text(&encoded_blocks)])?,
        db.prepare("INSERT INTO atproto_repo_event_blocks (event_seq, cid) SELECT seq, json_extract(value, '$.cid') FROM atproto_repo_events, json_each(?3) WHERE account_id = ?1 AND rev = ?2")
            .bind_refs([&id, &D1Type::Text(&rev), &D1Type::Text(&encoded_blocks)])?,
        db.prepare("DELETE FROM atproto_repo_records WHERE account_id = ?1 AND (collection, rkey) IN (SELECT json_extract(value, '$.collection'), json_extract(value, '$.rkey') FROM json_each(?2) WHERE json_extract(value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(&mutations)])?,
        db.prepare("INSERT INTO atproto_repo_records (account_id, collection, rkey, cid, value_json) SELECT ?1, json_extract(value, '$.collection'), json_extract(value, '$.rkey'), json_extract(value, '$.cid'), json_extract(value, '$.value') FROM json_each(?2) WHERE json_extract(value, '$.action') = 'put' ON CONFLICT(account_id, collection, rkey) DO UPDATE SET cid=excluded.cid, value_json=excluded.value_json")
            .bind_refs([&id, &D1Type::Text(&mutations)])?,
    ];
    statements.push(db.prepare("DELETE FROM atproto_record_blobs WHERE account_id=?1 AND (collection,rkey) IN (SELECT json_extract(value,'$.collection'),json_extract(value,'$.rkey') FROM json_each(?2) WHERE json_extract(value,'$.action')='put')")
        .bind_refs([&id, &D1Type::Text(&mutations)])?);
    statements.push(db.prepare("INSERT INTO atproto_record_blobs (account_id,collection,rkey,cid,rev) SELECT ?1,json_extract(m.value,'$.collection'),json_extract(m.value,'$.rkey'),b.value,?3 FROM json_each(?2) m, json_each(m.value,'$.blobs') b WHERE json_extract(m.value,'$.action')='put'")
        .bind_refs([&id, &D1Type::Text(&mutations), &D1Type::Text(&rev)])?);
    // XRPC writes to the social collection use the same public posts as the Baú UI.
    // Native writes already carry their own statements in the same transaction.
    if extra.is_empty() {
        let projection = &mutations;
        statements.push(db.prepare("INSERT INTO forum_posts (id, title, body_markdown, author_display_name, author_avatar_url, author_account_id, status, published_at, post_type, topic) SELECT json_extract(m.value, '$.nativeId'), substr(replace(COALESCE(NULLIF(trim(json_extract(m.value, '$.value.text')), ''), 'Mídia'), char(10), ' '), 1, 120), COALESCE(NULLIF(trim(json_extract(m.value, '$.value.text')), ''), 'Mídia'), a.display_name, a.avatar_url, a.id, 'published', CURRENT_TIMESTAMP, 'discussion', 'games' FROM json_each(?2) m JOIN forum_accounts a ON a.id = ?1 WHERE json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.operation') = 'create' AND json_type(m.value, '$.value.reply') IS NULL ")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT INTO atproto_native_posts (post_id, account_id, rkey) SELECT p.id, ?1, json_extract(m.value, '$.rkey') FROM json_each(?2) m JOIN forum_posts p ON p.id = json_extract(m.value, '$.nativeId') WHERE json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.operation') = 'create'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("UPDATE forum_posts SET body_markdown = json_extract(m.value, '$.value.text'), updated_at = CURRENT_TIMESTAMP FROM atproto_native_posts l, json_each(?2) m WHERE forum_posts.id = l.post_id AND l.account_id = ?1 AND l.rkey = json_extract(m.value, '$.rkey') AND json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.operation') = 'update' AND forum_posts.status = 'published' ")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("UPDATE forum_posts SET status = 'deleted', updated_at = CURRENT_TIMESTAMP WHERE id IN (SELECT l.post_id FROM atproto_native_posts l JOIN json_each(?2) m ON l.rkey = json_extract(m.value, '$.rkey') WHERE l.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.action') = 'delete') AND status = 'published'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("DELETE FROM atproto_native_posts WHERE account_id = ?1 AND rkey IN (SELECT json_extract(value, '$.rkey') FROM json_each(?2) WHERE json_extract(value, '$.collection') = 'app.bsky.feed.post' AND json_extract(value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT INTO forum_comments (id, post_id, author_account_id, body_markdown, parent_comment_id) SELECT json_extract(m.value, '$.nativeId'), l.post_id, ?1, COALESCE(NULLIF(trim(json_extract(m.value, '$.value.text')), ''), 'Mídia'), parent.comment_id FROM json_each(?2) m JOIN atproto_native_posts l JOIN forum_accounts a ON a.id = l.account_id JOIN forum_posts p ON p.id = l.post_id LEFT JOIN atproto_native_comments parent ON ('at://' || (SELECT atproto_did FROM forum_accounts WHERE id = parent.account_id) || '/app.bsky.feed.post/' || parent.rkey) = json_extract(m.value, '$.value.reply.parent.uri') LEFT JOIN forum_comments pc ON pc.id = parent.comment_id WHERE json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.operation') = 'create' AND ('at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey) = json_extract(m.value, '$.value.reply.root.uri') AND (json_extract(m.value, '$.value.reply.parent.uri') = json_extract(m.value, '$.value.reply.root.uri') OR pc.post_id = l.post_id) AND p.status = 'published'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT INTO atproto_native_comments (comment_id, account_id, rkey) SELECT c.id, ?1, json_extract(m.value, '$.rkey') FROM json_each(?2) m JOIN forum_comments c ON c.id = json_extract(m.value, '$.nativeId') WHERE json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.operation') = 'create'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("UPDATE forum_comments SET body_markdown = COALESCE(NULLIF(trim(json_extract(m.value, '$.value.text')), ''), 'Mídia') FROM atproto_native_comments l, json_each(?2) m WHERE forum_comments.id = l.comment_id AND l.account_id = ?1 AND l.rkey = json_extract(m.value, '$.rkey') AND json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.operation') = 'update' AND forum_comments.status = 'published'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("UPDATE forum_comments SET status = 'deleted' WHERE id IN (SELECT l.comment_id FROM atproto_native_comments l JOIN json_each(?2) m ON l.rkey = json_extract(m.value, '$.rkey') WHERE l.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.feed.post' AND json_extract(m.value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("DELETE FROM atproto_native_comments WHERE account_id = ?1 AND rkey IN (SELECT json_extract(value, '$.rkey') FROM json_each(?2) WHERE json_extract(value, '$.collection') = 'app.bsky.feed.post' AND json_extract(value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        for (kind, collection, table, column, value) in [
            (
                "like",
                "app.bsky.feed.like",
                "forum_reactions",
                "reaction",
                "'like'",
            ),
            ("repost", "app.bsky.feed.repost", "forum_reposts", "", ""),
        ] {
            // These identifiers are compile-time constants, never request values.
            let delete_native = format!(
                "DELETE FROM {table} WHERE account_id = ?1 AND post_id IN (SELECT e.post_id FROM atproto_native_engagement e JOIN json_each(?2) m ON e.rkey = json_extract(m.value, '$.rkey') WHERE e.account_id = ?1 AND e.kind = '{kind}' AND json_extract(m.value, '$.collection') = '{collection}' AND json_extract(m.value, '$.action') = 'delete')"
            );
            statements.push(
                db.prepare(&delete_native)
                    .bind_refs([&id, &D1Type::Text(projection)])?,
            );
            let delete_mapping = format!(
                "DELETE FROM atproto_native_engagement WHERE account_id = ?1 AND kind = '{kind}' AND rkey IN (SELECT json_extract(value, '$.rkey') FROM json_each(?2) WHERE json_extract(value, '$.collection') = '{collection}' AND json_extract(value, '$.action') = 'delete')"
            );
            statements.push(
                db.prepare(&delete_mapping)
                    .bind_refs([&id, &D1Type::Text(projection)])?,
            );
            let insert_mapping = format!(
                "INSERT INTO atproto_native_engagement (account_id, post_id, kind, rkey) SELECT ?1, p.post_id, '{kind}', json_extract(m.value, '$.rkey') FROM json_each(?2) m JOIN forum_accounts a JOIN atproto_native_posts p ON p.account_id = a.id JOIN atproto_repo_records r ON r.account_id = p.account_id AND r.collection = 'app.bsky.feed.post' AND r.rkey = p.rkey WHERE json_extract(m.value, '$.collection') = '{collection}' AND json_extract(m.value, '$.operation') = 'create' AND ('at://' || a.atproto_did || '/app.bsky.feed.post/' || p.rkey) = json_extract(m.value, '$.value.subject.uri') AND r.cid = json_extract(m.value, '$.value.subject.cid') AND EXISTS (SELECT 1 FROM forum_posts fp WHERE fp.id = p.post_id AND fp.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?1 AND b.target_account_id = fp.author_account_id) OR (b.actor_account_id = fp.author_account_id AND b.target_account_id = ?1)))"
            );
            statements.push(
                db.prepare(&insert_mapping)
                    .bind_refs([&id, &D1Type::Text(projection)])?,
            );
            let insert_native = if column.is_empty() {
                format!(
                    "INSERT OR IGNORE INTO {table} (account_id, post_id) SELECT e.account_id, e.post_id FROM atproto_native_engagement e JOIN json_each(?2) m ON e.rkey = json_extract(m.value, '$.rkey') WHERE e.account_id = ?1 AND e.kind = '{kind}' AND json_extract(m.value, '$.collection') = '{collection}' AND json_extract(m.value, '$.operation') = 'create'"
                )
            } else {
                format!(
                    "INSERT OR IGNORE INTO {table} (account_id, post_id, {column}) SELECT e.account_id, e.post_id, {value} FROM atproto_native_engagement e JOIN json_each(?2) m ON e.rkey = json_extract(m.value, '$.rkey') WHERE e.account_id = ?1 AND e.kind = '{kind}' AND json_extract(m.value, '$.collection') = '{collection}' AND json_extract(m.value, '$.operation') = 'create'"
                )
            };
            statements.push(
                db.prepare(&insert_native)
                    .bind_refs([&id, &D1Type::Text(projection)])?,
            );
        }
        statements.push(db.prepare("DELETE FROM forum_blocks WHERE actor_account_id = ?1 AND target_account_id IN (SELECT b.target_id FROM atproto_native_blocks b JOIN json_each(?2) m ON b.rkey = json_extract(m.value, '$.rkey') WHERE b.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.graph.block' AND json_extract(m.value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("DELETE FROM atproto_native_blocks WHERE account_id = ?1 AND rkey IN (SELECT json_extract(value, '$.rkey') FROM json_each(?2) WHERE json_extract(value, '$.collection') = 'app.bsky.graph.block' AND json_extract(value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT INTO atproto_native_blocks (account_id, target_id, rkey) SELECT ?1, a.id, json_extract(m.value, '$.rkey') FROM json_each(?2) m JOIN forum_accounts a ON a.atproto_did = json_extract(m.value, '$.value.subject') AND a.status = 'active' WHERE json_extract(m.value, '$.collection') = 'app.bsky.graph.block' AND json_extract(m.value, '$.operation') = 'create' AND a.id <> ?1")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT OR IGNORE INTO forum_blocks (actor_account_id, target_account_id) SELECT b.account_id, b.target_id FROM atproto_native_blocks b JOIN json_each(?2) m ON b.rkey = json_extract(m.value, '$.rkey') WHERE b.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.graph.block' AND json_extract(m.value, '$.operation') = 'create'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("DELETE FROM forum_follows WHERE follower_account_id = ?1 AND followed_account_id IN (SELECT l.target_id FROM atproto_native_follows l JOIN json_each(?2) m ON l.rkey = json_extract(m.value, '$.rkey') WHERE l.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.graph.follow' AND json_extract(m.value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("DELETE FROM atproto_native_follows WHERE account_id = ?1 AND rkey IN (SELECT json_extract(value, '$.rkey') FROM json_each(?2) WHERE json_extract(value, '$.collection') = 'app.bsky.graph.follow' AND json_extract(value, '$.action') = 'delete')")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT INTO atproto_native_follows (account_id, target_id, rkey) SELECT ?1, a.id, json_extract(m.value, '$.rkey') FROM json_each(?2) m JOIN forum_accounts a ON a.atproto_did = json_extract(m.value, '$.value.subject') AND a.status = 'active' WHERE json_extract(m.value, '$.collection') = 'app.bsky.graph.follow' AND json_extract(m.value, '$.operation') = 'create' AND a.id <> ?1")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT INTO forum_notifications (id, recipient_account_id, actor_account_id, kind) SELECT lower(hex(randomblob(16))), l.target_id, ?1, 'follow' FROM atproto_native_follows l JOIN json_each(?2) m ON l.rkey = json_extract(m.value, '$.rkey') WHERE l.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.graph.follow' AND json_extract(m.value, '$.operation') = 'create' AND NOT EXISTS (SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?1 AND f.followed_account_id = l.target_id) AND COALESCE((SELECT follows_enabled FROM forum_notification_preferences WHERE account_id = l.target_id), 1) = 1")
            .bind_refs([&id, &D1Type::Text(projection)])?);
        statements.push(db.prepare("INSERT OR IGNORE INTO forum_follows (follower_account_id, followed_account_id) SELECT l.account_id, l.target_id FROM atproto_native_follows l JOIN json_each(?2) m ON l.rkey = json_extract(m.value, '$.rkey') WHERE l.account_id = ?1 AND json_extract(m.value, '$.collection') = 'app.bsky.graph.follow' AND json_extract(m.value, '$.operation') = 'create'")
            .bind_refs([&id, &D1Type::Text(projection)])?);
    }
    statements.extend(extra);

    if db.batch(statements).await.is_err() {
        return error("InvalidSwap", 409);
    }
    let meta = json!({"cid": commit_cid, "rev": rev});
    if method == "applyWrites" {
        return response(&json!({"commit": meta, "results": results}), origin);
    }
    let result = &results[0];
    if method == "deleteRecord" {
        return response(&json!({"commit": meta}), origin);
    }
    response(
        &json!({"uri": result["uri"], "cid": result["cid"], "commit": meta}),
        origin,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gates_cannot_control_another_repository_or_post() {
        let did = "did:plc:abcdefghijklmnopqrstuvwx";
        let gate = json!({"post":format!("at://{did}/app.bsky.feed.post/key"),"createdAt":"2026-01-01T00:00:00Z"});
        assert!(valid_interaction_gate(
            "app.bsky.feed.threadgate",
            "key",
            did,
            &gate
        ));
        assert!(!valid_interaction_gate(
            "app.bsky.feed.threadgate",
            "other",
            did,
            &gate
        ));
        assert!(!valid_interaction_gate(
            "app.bsky.feed.postgate",
            "key",
            "did:plc:other",
            &gate
        ));
        let mut invalid = gate;
        invalid["hiddenReplies"] = json!(["not-an-at-uri"]);
        assert!(!valid_interaction_gate(
            "app.bsky.feed.threadgate",
            "key",
            did,
            &invalid
        ));
    }
    #[test]
    fn tids_advance_and_paths_are_validated() {
        let first = tid(1_700_000_000_000_000, "", 42).unwrap();
        let next = tid(1_700_000_000_000_000, &first, 1).unwrap();
        assert_ne!(first, next);
        assert!(tid(1, "invalid", 0).is_none());
        assert!(valid_path("app.bsky.feed.post", &first));
        assert!(!valid_path("app.bsky.feed.post", ".."));
    }
}

/// Restore a signed CAR into an empty repository owned by the authenticated account.
/// Writes use the same validation, projections, blob checks and event transaction as normal writes.
pub(super) async fn import_repo(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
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
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" {
        return error("Forbidden", 403);
    }
    if token.starts_with("bdbat_") {
        let hash = super::hash_token(&token);
        let grant = env.d1("DB")?.prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(super::unix_timestamp() as i32)])?
            .first::<super::atproto_oauth_worker::ResourceGrant>(None).await?;
        if !grant.is_some_and(|g| crate::atproto_oauth::permits_account(&g.scope, "repo", "manage"))
        {
            return error("InsufficientScope", 403);
        }
    } else if actor.privileged != 1 || actor.app_password_id.is_some() {
        return error("Forbidden", 403);
    }
    if request
        .headers()
        .get("Content-Type")?
        .as_deref()
        .and_then(|v| v.split(';').next())
        != Some("application/vnd.ipld.car")
    {
        return error("UnsupportedMediaType", 415);
    }
    let Some(length) = request
        .headers()
        .get("Content-Length")?
        .and_then(|v| v.parse::<usize>().ok())
    else {
        return error("LengthRequired", 411);
    };
    if length == 0 || length > 8 * 1024 * 1024 {
        return error("PayloadTooLarge", 413);
    }
    let car = request.bytes().await?;
    if car.len() != length {
        return error("InvalidRequest", 400);
    }
    let key = atproto_repository_signing_key(env, &actor.atproto_did)?;
    let public = key.verifying_key().to_encoded_point(true);
    let Ok(repo) =
        crate::atproto_repo::verify_repository_car(&car, &actor.atproto_did, public.as_bytes())
    else {
        return error("InvalidRepository", 400);
    };
    if repo.records.len() > 200 {
        return error("RepositoryTooLarge", 400);
    }
    let Some(account) = account(env, &actor.atproto_did).await? else {
        return error("RepoNotFound", 404);
    };
    let head = ensure_head(env, &account).await?;
    let count = env
        .d1("DB")?
        .prepare("SELECT COUNT(*) AS count FROM atproto_repo_records WHERE account_id=?1")
        .bind_refs([&D1Type::Text(&actor.account_id)])?
        .first::<Value>(None)
        .await?;
    if count.as_ref().and_then(|v| v["count"].as_i64()) != Some(0) {
        return error("RepositoryNotEmpty", 409);
    }
    if repo.records.is_empty() {
        return response(&json!({}), origin.as_deref());
    }
    let Ok((_, blocks)) = crate::atproto_repo::read_car(&car) else {
        return error("InvalidRepository", 400);
    };
    let mut writes = Vec::new();
    for (path, cid) in repo.records {
        let Some((collection, rkey)) = path.split_once('/') else {
            return error("InvalidRepository", 400);
        };
        let Some(bytes) = blocks.get(&cid) else {
            return error("InvalidRepository", 400);
        };
        let Ok(ipld) = serde_ipld_dagcbor::from_slice(bytes) else {
            return error("InvalidRepository", 400);
        };
        let Ok(value) = crate::atproto_data::ipld_to_json(ipld) else {
            return error("InvalidRepository", 400);
        };
        if crate::atproto_data::record_cid(&value, collection).ok() != Some(cid) {
            return error("InvalidRepository", 400);
        }
        writes.push(json!({"$type":"com.atproto.repo.applyWrites#create","collection":collection,"rkey":rkey,"value":value}));
    }
    let result = write_records(
        env,
        &actor.account_id,
        &actor.atproto_did,
        json!({"swapCommit":head.commit_cid}),
        writes,
        "applyWrites",
        origin.as_deref(),
        Vec::new(),
    )
    .await?;
    if result.status_code() >= 400 {
        return Ok(result);
    }
    response(&json!({}), origin.as_deref())
}

#[cfg(test)]
mod coverage_tests {
    use super::{tid, valid_interaction_gate};
    use serde_json::json;

    #[test]
    fn tids_reject_overflow_and_advance_past_previous() {
        assert!(tid(u64::MAX, "", 0).is_none());
        assert!(tid(1, "222222222222!", 0).is_none());
        assert!(tid(1, "zzzzzzzzzzzzz", 0).is_none());
        let a = tid(100, "", 0).unwrap();
        let b = tid(1, &a, 0).unwrap();
        assert!(b > a);
    }

    #[test]
    fn post_gates_validate_limits_and_post_references() {
        let did = "did:plc:abcdefghijklmnopqrstuvwx";
        let post = format!("at://{did}/app.bsky.feed.post/key");
        let gate = json!({"post":post,"createdAt":"2026-01-01T00:00:00Z"});
        assert!(valid_interaction_gate(
            "app.bsky.feed.post",
            "key",
            did,
            &json!({})
        ));
        assert!(valid_interaction_gate(
            "app.bsky.feed.postgate",
            "key",
            did,
            &gate
        ));
        let mut invalid = gate.clone();
        invalid["embeddingRules"] = json!(vec![json!({}); 6]);
        assert!(!valid_interaction_gate(
            "app.bsky.feed.postgate",
            "key",
            did,
            &invalid
        ));
        invalid = gate.clone();
        invalid["hiddenReplies"] =
            json!(["at://did:plc:abcdefghijklmnopqrstuvwx/app.bsky.feed.like/key"]);
        assert!(!valid_interaction_gate(
            "app.bsky.feed.threadgate",
            "key",
            did,
            &invalid
        ));
        invalid = gate;
        invalid["hiddenReplies"] = json!([format!("at://{did}/app.bsky.feed.post/reply")]);
        assert!(valid_interaction_gate(
            "app.bsky.feed.threadgate",
            "key",
            did,
            &invalid
        ));
    }
}

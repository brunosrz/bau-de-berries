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

fn tid(now_micros: u64, previous: &str, clock: u16) -> Option<String> {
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
        return error("RepoNotFound", 400);
    };
    if head.rev.is_empty() {
        let Some(rev) = tid(worker::Date::now().as_millis() * 1000, "", 0) else {
            return error("InternalServerError", 500);
        };
        let mst =
            build_mst(&BTreeMap::new()).map_err(|e| worker::Error::RustError(e.to_string()))?;
        let key = atproto_repository_signing_key(env, &account.atproto_did)?;
        let commit = sign_repository_commit(&key, &account.atproto_did, &rev, mst.root)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        let cid = commit.cid.to_string();
        let bytes = STANDARD.encode(commit.bytes);
        let result = db.prepare("INSERT INTO atproto_repo_events (account_id, previous_rev, rev, commit_cid, commit_bytes, operations_json) VALUES (?1, '', ?2, ?3, ?4, '[]')")
            .bind_refs([&id, &D1Type::Text(&rev), &D1Type::Text(&cid), &D1Type::Text(&bytes)])?.run().await;
        if result.is_err() {
            return error("RepoConflict", 409);
        }
        head = Head {
            rev,
            commit_cid: cid,
            commit_bytes: bytes,
        };
    }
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
        return error("RepoTooLarge", 400);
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
            return error("InternalServerError", 500);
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
    let car = crate::atproto_repo::export_car(commit_cid, &blocks)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut response = Response::from_bytes(car)?;
    response
        .headers_mut()
        .set("Content-Type", "application/vnd.ipld.car")?;
    super::api_cors_response(response, origin.as_deref())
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
            let row = db.prepare("SELECT collection, rkey, cid, value_json FROM atproto_repo_records WHERE account_id = ?1 AND collection = ?2 AND rkey = ?3")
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
            "SELECT collection, rkey, cid, value_json FROM atproto_repo_records WHERE account_id = ?1 AND collection = ?2 AND (?3 = '' OR rkey > ?3) ORDER BY rkey ASC LIMIT ?4"
        } else {
            "SELECT collection, rkey, cid, value_json FROM atproto_repo_records WHERE account_id = ?1 AND collection = ?2 AND (?3 = '' OR rkey < ?3) ORDER BY rkey DESC LIMIT ?4"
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
    let Some(collection) = input["collection"].as_str() else {
        return error("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    let id = D1Type::Text(&viewer.account_id);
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
    let clock = u16::from_be_bytes([
        uuid::Uuid::new_v4().as_bytes()[0],
        uuid::Uuid::new_v4().as_bytes()[1],
    ]);
    let Some(rev) = tid(worker::Date::now().as_millis() * 1000, &head.rev, clock) else {
        return error("InternalServerError", 500);
    };
    let rkey = if method == "createRecord" && input.get("rkey").is_none() {
        rev.clone()
    } else {
        input["rkey"].as_str().unwrap_or("").to_owned()
    };
    if !valid_path(collection, &rkey) {
        return error("InvalidRequest", 400);
    }
    let rows = db.prepare("SELECT collection, rkey, cid, value_json FROM atproto_repo_records WHERE account_id = ?1 ORDER BY collection, rkey LIMIT 100001")
        .bind_refs([&id])?.all().await?.results::<Record>()?;
    if rows.len() > 100000 {
        return error("RepoTooLarge", 400);
    }
    let path = format!("{collection}/{rkey}");
    let mut entries = BTreeMap::<String, Cid>::new();
    for row in &rows {
        let cid: Cid = row
            .cid
            .parse()
            .map_err(|_| worker::Error::RustError("Invalid stored CID".into()))?;
        entries.insert(format!("{}/{}", row.collection, row.rkey), cid);
    }
    let old = entries.get(&path).copied();
    if method == "createRecord" && old.is_some() {
        return error("RecordAlreadyExists", 400);
    }
    if method == "deleteRecord" && old.is_none() {
        return error("RecordNotFound", 400);
    }
    if let Some(swap) = input.get("swapRecord")
        && swap.as_str() != old.as_ref().map(ToString::to_string).as_deref()
    {
        return error("InvalidSwap", 400);
    }
    let new_cid = if method == "deleteRecord" {
        entries.remove(&path);
        None
    } else {
        let value = &input["record"];
        if encode_record(value, collection).is_err() {
            return error("InvalidRecord", 400);
        }
        let Ok(cid) = record_cid(value, collection) else {
            return error("InvalidRecord", 400);
        };
        entries.insert(path.clone(), cid);
        Some(cid)
    };
    let Ok(mst) = build_mst(&entries) else {
        return error("InvalidRecord", 400);
    };
    let key = atproto_repository_signing_key(env, &viewer.atproto_did)?;
    let commit = sign_repository_commit(&key, &viewer.atproto_did, &rev, mst.root)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let commit_cid = commit.cid.to_string();
    let commit_bytes = STANDARD.encode(commit.bytes);
    let action = if new_cid.is_none() {
        "delete"
    } else if old.is_some() {
        "update"
    } else {
        "create"
    };
    let operations =
        json!([{"action": action, "path": path, "cid": new_cid.map(|c| c.to_string())}])
            .to_string();
    let mut statements = vec![db.prepare("INSERT INTO atproto_repo_events (account_id, previous_rev, rev, commit_cid, commit_bytes, operations_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
        .bind_refs([&id, &D1Type::Text(&head.rev), &D1Type::Text(&rev), &D1Type::Text(&commit_cid), &D1Type::Text(&commit_bytes), &D1Type::Text(&operations)])?];
    let col = D1Type::Text(collection);
    let key = D1Type::Text(&rkey);
    if let Some(cid) = new_cid {
        let cid = cid.to_string();
        let value = input["record"].to_string();
        statements.push(db.prepare("INSERT INTO atproto_repo_records (account_id, collection, rkey, cid, value_json) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(account_id, collection, rkey) DO UPDATE SET cid=excluded.cid, value_json=excluded.value_json")
            .bind_refs([&id, &col, &key, &D1Type::Text(&cid), &D1Type::Text(&value)])?);
    } else {
        statements.push(db.prepare("DELETE FROM atproto_repo_records WHERE account_id = ?1 AND collection = ?2 AND rkey = ?3").bind_refs([&id, &col, &key])?);
    }
    if db.batch(statements).await.is_err() {
        return error("InvalidSwap", 409);
    }
    response(
        &json!({"uri": format!("at://{}/{}/{}", viewer.atproto_did, collection, rkey), "cid": new_cid.map(|c| c.to_string()), "commit": {"cid": commit_cid, "rev": rev}}),
        origin.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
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

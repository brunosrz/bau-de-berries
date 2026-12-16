//! STAR framing and space-authority migration archives.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

use crate::atproto_star::{read, write};

#[derive(Deserialize)]
struct Member { did: String, can_read: i32, can_write: i32 }
#[derive(Deserialize)]
struct Writer { repo_did: String, repo_rev: String, space_rev: String, remote_data: Option<String> }
#[derive(Deserialize)]
struct Entry { repo_did: String, collection: String, rkey: String, cid: String }

pub(super) async fn handle(mut req: Request, env: &Env, import: bool) -> Result<Response> {
    let fail = |e: &str, s| Ok(Response::from_json(&json!({"error":e}))?.with_status(s));
    if req.method() != if import { Method::Post } else { Method::Get } { return fail("MethodNotAllowed", 405); }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await { return fail("RateLimitExceeded", 429); }
    let Some(token) = super::bearer_token(&req)? else { return fail("AuthenticationRequired", 401); };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await? else { return fail("InvalidToken", 401); };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() { return fail("NotAuthorized", 403); }
    let db = env.d1("DB")?;
    if import {
        let bytes = req.bytes().await?;
        if bytes.len() > 16 * 1024 * 1024 { return fail("InvalidSpaceMeta", 413); }
        let Some((meta, pairs)) = read(&bytes) else { return fail("InvalidSpaceMeta", 400); };
        if meta["$type"] != "atproto-space-meta" || meta["ver"] != 1 { return fail("InvalidSpaceMeta", 400); }
        let Some(uri) = meta["space"].as_str() else { return fail("InvalidSpaceMeta", 400); };
        let Some((authority, kind, skey)) = super::atproto_spaces::parse_ref(uri) else { return fail("InvalidSpaceMeta", 400); };
        if authority != actor.atproto_did { return fail("NotAuthorized", 403); }
        let Some((first, rest)) = pairs.split_first() else { return fail("InvalidSpaceMeta", 400); };
        if first.0 != "policy" { return fail("InvalidSpaceMeta", 400); }
        let policy = &first.1;
        let Some(pt) = super::atproto_spaces::policy(policy) else { return fail("UnsupportedPolicy", 400); };
        let mut members = Vec::new();
        let mut writers = Vec::new();
        let mut previous = String::new();
        let mut writer_section = false;
        for (key, value) in rest {
            let is_writer = key.starts_with("writer/");
            if writer_section && !is_writer { return fail("InvalidSpaceMeta", 400); }
            if is_writer && !writer_section { previous.clear(); writer_section = true; }
            if key <= &previous { return fail("InvalidSpaceMeta", 400); }
            previous = key.clone();
            if is_writer {
                let did = &key[7..];
                let Some(repo_rev) = value["repoRev"].as_str().filter(|s| valid_tid(s)) else { return fail("InvalidSpaceMeta", 400); };
                let Some(space_rev) = value["spaceRev"].as_str().filter(|s| valid_tid(s)) else { return fail("InvalidSpaceMeta", 400); };
                let Some(data) = value["data"]["$bytes"].as_str().filter(|s| STANDARD.decode(s).is_ok_and(|b| b.len()==32)) else { return fail("InvalidSpaceMeta", 400); };
                if crate::atproto_data::document_url(did).is_none() { return fail("InvalidSpaceMeta", 400); }
                writers.push((did.to_owned(), repo_rev.to_owned(), space_rev.to_owned(), data.to_owned()));
            } else {
                let Some(did) = key.strip_prefix("com.atproto.memberspace.member/") else { return fail("InvalidSpaceMeta", 400); };
                if pt != "members" || crate::atproto_data::document_url(did).is_none() || value["$type"] != "com.atproto.memberspace.member" {
                    return fail("InvalidSpaceMeta", 400);
                }
                let (Some(read), Some(write)) = (value["read"].as_bool(), value["write"].as_bool()) else { return fail("InvalidSpaceMeta", 400); };
                members.push((did.to_owned(), read, write));
            }
        }
        let Some(rev) = writers.iter().map(|w| w.2.as_str()).max()
            .map(str::to_owned).or_else(|| super::atproto_records_worker::tid(worker::Date::now().as_millis()*1000,"",0)) else { return fail("InternalError", 500); };
        let exists = db.prepare("SELECT 1 AS found FROM atproto_spaces WHERE uri=?1").bind_refs([&D1Type::Text(uri)])?.first::<i32>(Some("found")).await?.is_some();
        if exists { return fail("SpaceAlreadyExists", 400); }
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
    let params: std::collections::BTreeMap<_,_> = req.url()?.query_pairs().into_owned().collect();
    let Some(uri) = params.get("space") else { return fail("InvalidSpaceUri", 400); };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else { return fail("InvalidSpaceUri", 400); };
    if authority != actor.atproto_did { return fail("NotAuthorized", 403); }
    let Some(row) = db.prepare("SELECT policy_json FROM atproto_spaces WHERE uri=?1 AND authority_id=?2")
        .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.account_id)])?.first::<Value>(None).await? else { return fail("SpaceNotFound", 400); };
    let policy: Value = serde_json::from_str(row["policy_json"].as_str().unwrap_or("null")).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut pairs = vec![("policy".to_owned(), policy)];
    let members = db.prepare("SELECT did,can_read,can_write FROM atproto_space_members WHERE space_uri=?1 ORDER BY did")
        .bind_refs([&D1Type::Text(uri)])?.all().await?.results::<Member>()?;
    for m in members {
        pairs.push((format!("com.atproto.memberspace.member/{}",m.did.replace("%3A",":")),json!({"$type":"com.atproto.memberspace.member","read":m.can_read!=0,"write":m.can_write!=0})));
    }
    pairs[1..].sort_by(|a,b| a.0.cmp(&b.0));
    let writers = db.prepare("SELECT repo_did,repo_rev,space_rev,remote_data FROM atproto_space_writers WHERE space_uri=?1 AND removed=0 ORDER BY repo_did")
        .bind_refs([&D1Type::Text(uri)])?.all().await?.results::<Writer>()?;
    let entries = db.prepare("SELECT repo_did,collection,rkey,cid FROM atproto_space_records WHERE space_uri=?1 LIMIT 100001")
        .bind_refs([&D1Type::Text(uri)])?.all().await?.results::<Entry>()?;
    if entries.len()>100000 { return fail("RepoTooLarge", 400); }
    let mut hashes = std::collections::HashMap::<String,crate::atproto_space_kem::LtHash>::new();
    for e in entries { hashes.entry(e.repo_did).or_default().update(&e.collection,&e.rkey,&e.cid,false); }
    for w in writers {
        let data = w.remote_data.unwrap_or_else(|| STANDARD.encode(hashes.remove(&w.repo_did).unwrap_or_default().digest()));
        pairs.push((format!("writer/{}",w.repo_did),json!({"repoRev":w.repo_rev,"spaceRev":w.space_rev,"data":{"$bytes":data}})));
    }
    let Some(bytes) = write(&json!({"$type":"atproto-space-meta","ver":1,"space":uri}), &pairs) else { return fail("InternalError", 500); };
    let mut response = Response::from_bytes(bytes)?;
    response.headers_mut().set("Content-Type","application/vnd.dasl.star")?;
    response.headers_mut().set("Cache-Control","private, no-store")?;
    Ok(response)
}
fn valid_tid(s: &str) -> bool {
    s.len()==13 && s.bytes().all(|b| b"234567abcdefghijklmnopqrstuvwxyz".contains(&b))
}


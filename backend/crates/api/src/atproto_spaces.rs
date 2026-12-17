//! Authority-owned space policy and membership management.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) fn policy(value: &Value) -> Option<&'static str> {
    let obj = value.as_object()?;
    let kind = match value["$type"].as_str()? {
        "com.atproto.personalspace.policy" => "personal",
        "com.atproto.memberspace.policy" => "members",
        "com.atproto.managedspace.policy" => "managed",
        _ => return None,
    };
    let allowed: &[&str] = match kind {
        "personal" => &["$type"],
        "members" => &[
            "$type",
            "publicRead",
            "publicWrite",
            "allowedApps",
            "publishPolicy",
            "publishMembers",
        ],
        _ => &["$type", "managingApp", "publishPolicy"],
    };
    if obj.keys().any(|k| !allowed.contains(&k.as_str())) {
        return None;
    }
    for k in [
        "publicRead",
        "publicWrite",
        "publishPolicy",
        "publishMembers",
    ] {
        if obj.get(k).is_some_and(|v| !v.is_boolean()) {
            return None;
        }
    }
    if obj.get("allowedApps").is_some_and(|v| {
        !v.as_array().is_some_and(|a| {
            a.len() <= 100
                && a.iter().all(|x| {
                    x.as_str()
                        .is_some_and(|s| s.len() <= 2048 && url::Url::parse(s).is_ok())
                })
        })
    }) {
        return None;
    }
    if kind == "managed"
        && !value["managingApp"].as_str().is_some_and(|s| {
            s.len() <= 2048
                && s.split_once('#').is_some_and(|(did, id)| {
                    crate::atproto_data::document_url(did).is_some() && !id.is_empty()
                })
        })
    {
        return None;
    }
    Some(kind)
}
pub(super) fn parse_ref(uri: &str) -> Option<(&str, &str, &str)> {
    let mut parts = uri.strip_prefix("at:space/")?.split('/');
    let (did, kind, key) = (parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none()
        && crate::atproto_data::document_url(did).is_some()
        && crate::atproto_data::valid_nsid(kind)
        && crate::atproto_data::valid_rkey(key)
        && key != "."
        && key != "..")
        .then_some((did, kind, key))
}
/// OAuth tokens have already passed the DPoP resource middleware. Restrict each
/// operation to a single matching grant, while retaining the account policy checks.
pub(super) async fn access(
    env: &Env,
    token: &str,
    actor: &super::AtprotoSessionRecord,
    uri: &str,
    action: &str,
    collection: Option<&str>,
    management: bool,
) -> Result<bool> {
    if !token.starts_with("bdbat_") {
        return Ok(actor.privileged == 1 && actor.app_password_id.is_none());
    }
    let Some((authority, kind, key)) = parse_ref(uri) else {
        return Ok(false);
    };
    let hash = super::hash_token(token);
    let grant = env.d1("DB")?.prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
        .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(super::unix_timestamp() as i32)])?
        .first::<super::atproto_oauth_worker::ResourceGrant>(None).await?;
    let Some(grant) = grant else {
        return Ok(false);
    };
    let mut declared = Vec::new();
    if collection.is_some_and(|c| c != "__all__")
        && !management
        && kind != "*"
        && grant.scope.split_whitespace().any(|s| {
            crate::atproto_oauth::space_permission(s)
                .is_some_and(|p| p.collections.is_empty() && p.space_type == kind)
        })
    {
        if let Some((_, _, schema)) = super::atproto_lexicons::resolve_schema(kind, env).await {
            if schema["defs"]["main"]["type"] == "space" {
                if let Some(values) = schema["defs"]["main"]["collections"].as_array() {
                    declared = values
                        .iter()
                        .filter_map(|v| v.as_str())
                        .filter(|v| crate::atproto_data::valid_nsid(v))
                        .map(str::to_owned)
                        .collect();
                }
            }
        }
    }
    Ok(crate::atproto_oauth::permits_space(
        &grant.scope,
        kind,
        authority,
        &actor.atproto_did,
        key,
        action,
        collection,
        &declared,
        management,
    ))
}

fn revision() -> Option<String> {
    super::atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", 0)
}
#[derive(Deserialize)]
struct Space {
    uri: String,
    policy_json: String,
    policy_type: String,
    revision: String,
}
#[derive(Deserialize)]
struct Member {
    did: String,
    can_read: i32,
    can_write: i32,
}

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |v: Value, s| {
        let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(s), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    let fail = |e: &str, s| reply(json!({"error":e}), s);
    if !super::request_origin_allowed(o, env) {
        return fail("OriginNotAllowed", 403);
    }
    let read = matches!(
        method,
        "getSpace" | "listSpaces" | "listMembers" | "getDelegationToken"
    );
    if req.method() == Method::Options {
        return super::api_preflight(
            o,
            if read {
                "GET, OPTIONS"
            } else {
                "POST, OPTIONS"
            },
        );
    }
    if req.method() != if read { Method::Get } else { Method::Post } {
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
    // Space policy management requires full account access. App passwords and
    // OAuth tokens require separate space grants and cannot inherit this access.
    if actor.status != "active"
        || (!token.starts_with("bdbat_")
            && (actor.privileged != 1 || actor.app_password_id.is_some()))
    {
        return fail("NotAuthorized", 403);
    }
    let db = env.d1("DB")?;
    let mut params = serde_json::Map::new();
    if read {
        for (k, v) in req.url()?.query_pairs() {
            params.insert(k.into_owned(), json!(v));
        }
    } else {
        let bytes = req.bytes().await?;
        if bytes.len() > 65536 {
            return fail("InvalidRequest", 413);
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return fail("InvalidRequest", 400);
        };
        let Some(m) = v.as_object() else {
            return fail("InvalidRequest", 400);
        };
        params = m.clone();
    }
    let p = Value::Object(params);
    if method == "createSpace" {
        let Some(kind) = p["spaceType"]
            .as_str()
            .filter(|s| crate::atproto_data::valid_nsid(s) && s.len() <= 253)
        else {
            return fail("InvalidRequest", 400);
        };
        let Some(pt) = policy(&p["policy"]) else {
            return fail("UnsupportedPolicy", 400);
        };
        let Some(rev) = revision() else {
            return fail("InternalError", 500);
        };
        let key = p.get("skey").and_then(Value::as_str).unwrap_or(&rev);
        if !crate::atproto_data::valid_rkey(key) || matches!(key, "." | "..") || key.len() > 256 {
            return fail("InvalidRequest", 400);
        }
        let uri = format!("at:space/{}/{kind}/{key}", actor.atproto_did);
        if !access(env, &token, &actor, &uri, "create", None, true).await? {
            return fail("NotAuthorized", 403);
        }
        let nonce = uuid::Uuid::new_v4().to_string();
        let insert=db.prepare("INSERT OR IGNORE INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision,write_nonce) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)")
          .bind_refs([&D1Type::Text(&uri),&D1Type::Text(&actor.account_id),&D1Type::Text(kind),&D1Type::Text(key),&D1Type::Text(&p["policy"].to_string()),&D1Type::Text(pt),&D1Type::Text(&rev),&D1Type::Text(&nonce)])?;
        let mut stmts = vec![insert];
        stmts.extend(publication(
            &db,
            &uri,
            &actor.atproto_did,
            &rev,
            &nonce,
            &p["policy"],
            &[],
        )?);
        let result = db.batch(stmts).await?;
        if result[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return fail("SpaceAlreadyExists", 400);
        }
        return reply(json!({"space":uri}), 200);
    }
    if method == "listSpaces" {
        if token.starts_with("bdbat_") {
            let hash = super::hash_token(&token);
            let grant = env.d1("DB")?.prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
                .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(super::unix_timestamp() as i32)])?
                .first::<super::atproto_oauth_worker::ResourceGrant>(None).await?;
            if !grant.is_some_and(|g| {
                crate::atproto_oauth::permits_space_listing(
                    &g.scope,
                    &actor.atproto_did,
                    p["spaceType"].as_str(),
                    p["spaceDid"].as_str(),
                )
            }) {
                return fail("NotAuthorized", 403);
            }
        }
        let Some(limit) = p
            .get("limit")
            .map_or(Some(50), |v| v.as_str()?.parse::<i32>().ok())
            .filter(|n| (1..=100).contains(n))
        else {
            return fail("InvalidRequest", 400);
        };
        let cursor = p["cursor"].as_str().unwrap_or("");
        if !cursor.is_empty() && parse_ref(cursor).is_none() {
            return fail("InvalidCursor", 400);
        }
        let did = p["spaceDid"].as_str().unwrap_or("");
        let kind = p["spaceType"].as_str().unwrap_or("");
        let rows=db.prepare("SELECT s.uri,w.repo_rev,w.space_rev,w.remote_data FROM atproto_spaces s JOIN atproto_space_writers w ON w.space_uri=s.uri AND w.repo_did=?1 WHERE s.uri>?2 AND (?3='' OR s.space_type=?3) AND (?4='' OR substr(s.uri,1,length('at:space/' || ?4 || '/'))='at:space/' || ?4 || '/') ORDER BY s.uri LIMIT ?5")
          .bind_refs([&D1Type::Text(&actor.atproto_did),&D1Type::Text(cursor),&D1Type::Text(kind),&D1Type::Text(did),&D1Type::Integer(limit)])?.all().await?.results::<Value>()?;
        #[derive(Deserialize)]
        struct Entry {
            space_uri: String,
            collection: String,
            rkey: String,
            cid: String,
        }
        let uris = json!(rows.iter().map(|r| &r["uri"]).collect::<Vec<_>>()).to_string();
        let entries = db.prepare("SELECT space_uri,collection,rkey,cid FROM atproto_space_records WHERE repo_did=?1 AND space_uri IN (SELECT value FROM json_each(?2)) LIMIT 100001")
            .bind_refs([&D1Type::Text(&actor.atproto_did), &D1Type::Text(&uris)])?.all().await?.results::<Entry>()?;
        if entries.len() > 100000 {
            return fail("RepoTooLarge", 400);
        }
        let mut hashes =
            std::collections::HashMap::<String, crate::atproto_space_kem::LtHash>::new();
        for entry in entries {
            hashes.entry(entry.space_uri).or_default().update(
                &entry.collection,
                &entry.rkey,
                &entry.cid,
                false,
            );
        }
        use base64::{Engine, engine::general_purpose::STANDARD};
        let spaces = rows.iter().map(|row| {
            let uri = row["uri"].as_str().unwrap_or("");
            let digest = hashes.remove(uri).unwrap_or_default().digest();
            json!({"space":uri,"repoRev":row["repo_rev"],"spaceRev":row["space_rev"],"data":{"$bytes":row["remote_data"].as_str().map(str::to_owned).unwrap_or_else(|| STANDARD.encode(digest))}})
        }).collect::<Vec<_>>();
        let mut out = json!({"spaces":spaces});
        if rows.len() == limit as usize {
            out["cursor"] = rows.last().unwrap()["uri"].clone();
        }
        return reply(out, 200);
    }
    let Some(uri) = p["space"].as_str() else {
        return fail("InvalidRequest", 400);
    };
    let Some((did, _, _)) = parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    let (action, management) = match method {
        "getDelegationToken" => ("read", false),
        "getSpace" | "listMembers" => ("read_self", false),
        "deleteSpace" => ("delete", true),
        "updateSpace" | "removeWriter" | "putMembers" | "removeMembers" => ("update", true),
        _ => return fail("MethodNotAllowed", 405),
    };
    if !access(env, &token, &actor, uri, action, None, management).await? {
        return fail("NotAuthorized", 403);
    }
    if method == "getDelegationToken" {
        let key = super::atproto_repository_signing_key(env, &actor.atproto_did)?;
        let Some(token) = crate::atproto_space_kem::delegation_token(
            &key,
            &actor.atproto_did,
            uri,
            did,
            super::unix_timestamp(),
            &uuid::Uuid::new_v4().to_string(),
        ) else {
            return fail("InternalError", 500);
        };
        return reply(json!({"token":token}), 200);
    }
    if did != actor.atproto_did {
        return fail("NotAuthorized", 403);
    }
    let row=db.prepare("SELECT uri,policy_json,policy_type,revision FROM atproto_spaces WHERE uri=?1 AND authority_id=?2")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.account_id)])?.first::<Space>(None).await?;
    let Some(row) = row else {
        return fail("SpaceNotFound", 400);
    };
    if method == "getSpace" {
        let value = serde_json::from_str::<Value>(&row.policy_json)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        return reply(json!({"space":row.uri,"policy":value}), 200);
    }
    if method == "deleteSpace" {
        db.prepare("DELETE FROM atproto_spaces WHERE uri=?1 AND authority_id=?2")
            .bind_refs([&D1Type::Text(uri), &D1Type::Text(&actor.account_id)])?
            .run()
            .await?;
        return reply(json!({}), 200);
    }
    if method == "removeWriter" {
        let Some(repo) = p["repo"]
            .as_str()
            .filter(|s| crate::atproto_data::document_url(s).is_some())
        else {
            return fail("InvalidRequest", 400);
        };
        let Some(rev) = super::atproto_records_worker::tid(
            worker::Date::now().as_millis() * 1000,
            &row.revision,
            0,
        ) else {
            return fail("InternalError", 500);
        };
        let nonce = uuid::Uuid::new_v4().to_string();
        let guard = db.prepare("UPDATE atproto_spaces SET revision=?1,write_nonce=?2 WHERE uri=?3 AND revision=?4 AND authority_id=?5 AND EXISTS(SELECT 1 FROM atproto_space_writers WHERE space_uri=?3 AND repo_did=?6 AND removed=0)")
            .bind_refs([&D1Type::Text(&rev),&D1Type::Text(&nonce),&D1Type::Text(uri),&D1Type::Text(&row.revision),&D1Type::Text(&actor.account_id),&D1Type::Text(repo)])?;
        let remove = db.prepare("UPDATE atproto_space_writers SET removed=1,space_rev=?1 WHERE space_uri=?2 AND repo_did=?3 AND removed=0 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?2 AND write_nonce=?4)")
            .bind_refs([&D1Type::Text(&rev),&D1Type::Text(uri),&D1Type::Text(repo),&D1Type::Text(&nonce)])?;
        db.batch(vec![guard, remove]).await?;
        return reply(json!({}), 200);
    }
    if method == "updateSpace" {
        let Some(pt) = policy(&p["policy"]) else {
            return fail("UnsupportedPolicy", 400);
        };
        let Some(rev) = super::atproto_records_worker::tid(
            worker::Date::now().as_millis() * 1000,
            &row.revision,
            0,
        ) else {
            return fail("InternalError", 500);
        };
        let nonce = uuid::Uuid::new_v4().to_string();
        let members = if row.policy_type == "members" && pt == "members" {
            db.prepare(
                "SELECT did,can_read,can_write FROM atproto_space_members WHERE space_uri=?1",
            )
            .bind_refs([&D1Type::Text(uri)])?
            .all()
            .await?
            .results::<Member>()?
        } else {
            vec![]
        };
        let updated=db.prepare("UPDATE atproto_spaces SET policy_json=?1,policy_type=?2,revision=?3,write_nonce=?7 WHERE uri=?4 AND authority_id=?5 AND revision=?6")
          .bind_refs([&D1Type::Text(&p["policy"].to_string()),&D1Type::Text(pt),&D1Type::Text(&rev),&D1Type::Text(uri),&D1Type::Text(&actor.account_id),&D1Type::Text(&row.revision),&D1Type::Text(&nonce)])?;
        let mut stmts = vec![updated];
        stmts.extend(publication(
            &db,
            uri,
            &actor.atproto_did,
            &rev,
            &nonce,
            &p["policy"],
            &members,
        )?);
        let results = db.batch(stmts).await?;
        if results[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return fail("ConcurrentWrite", 409);
        }
        return reply(json!({}), 200);
    }
    if row.policy_type != "members" {
        return fail("PolicyMismatch", 400);
    }
    if method == "listMembers" {
        let Some(limit) = p
            .get("limit")
            .map_or(Some(100), |v| v.as_str()?.parse::<i32>().ok())
            .filter(|n| (1..=1000).contains(n))
        else {
            return fail("InvalidRequest", 400);
        };
        let cursor = p["cursor"].as_str().unwrap_or("");
        if !cursor.is_empty() && crate::atproto_data::document_url(cursor).is_none() {
            return fail("InvalidCursor", 400);
        }
        let rows=db.prepare("SELECT did,can_read,can_write FROM atproto_space_members WHERE space_uri=?1 AND did>?2 ORDER BY did LIMIT ?3")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(cursor),&D1Type::Integer(limit)])?.all().await?.results::<Member>()?;
        let mut out = json!({"members":rows.iter().map(|m|json!({"did":m.did,"read":m.can_read!=0,"write":m.can_write!=0})).collect::<Vec<_>>()});
        if rows.len() == limit as usize {
            out["cursor"] = json!(rows.last().unwrap().did);
        }
        return reply(out, 200);
    }
    let Some(rev) = super::atproto_records_worker::tid(
        worker::Date::now().as_millis() * 1000,
        &row.revision,
        0,
    ) else {
        return fail("InternalError", 500);
    };
    let nonce = uuid::Uuid::new_v4().to_string();
    let guard=db.prepare("UPDATE atproto_spaces SET revision=?1,write_nonce=?5 WHERE uri=?2 AND authority_id=?3 AND revision=?4 AND policy_type='members'")
      .bind_refs([&D1Type::Text(&rev),&D1Type::Text(uri),&D1Type::Text(&actor.account_id),&D1Type::Text(&row.revision),&D1Type::Text(&nonce)])?;
    let policy_value: Value = serde_json::from_str(&row.policy_json)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let mut member_map: std::collections::BTreeMap<String, Member> = db
        .prepare("SELECT did,can_read,can_write FROM atproto_space_members WHERE space_uri=?1")
        .bind_refs([&D1Type::Text(uri)])?
        .all()
        .await?
        .results::<Member>()?
        .into_iter()
        .map(|m| (m.did.clone(), m))
        .collect();
    let mutation = if method == "putMembers" {
        let Some(members) = p["members"].as_array().filter(|a| a.len() <= 100) else {
            return fail("InvalidRequest", 400);
        };
        if members.iter().any(|m| {
            !m["did"]
                .as_str()
                .is_some_and(|s| crate::atproto_data::document_url(s).is_some())
                || !m["read"].is_boolean()
                || !m["write"].is_boolean()
        }) {
            return fail("InvalidRequest", 400);
        }
        for m in members {
            let did = m["did"].as_str().unwrap_or("").to_owned();
            member_map.insert(
                did.clone(),
                Member {
                    did,
                    can_read: i32::from(m["read"] == true),
                    can_write: i32::from(m["write"] == true),
                },
            );
        }
        db.prepare("INSERT INTO atproto_space_members(space_uri,did,can_read,can_write)
          SELECT ?1,json_extract(value,'$.did'),json_extract(value,'$.read'),json_extract(value,'$.write') FROM json_each(?2)
          WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?3)
          ON CONFLICT(space_uri,did) DO UPDATE SET can_read=excluded.can_read,can_write=excluded.can_write")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(&p["members"].to_string()),&D1Type::Text(&nonce)])?
    } else if method == "removeMembers" {
        let Some(dids) = p["dids"].as_array().filter(|a| a.len() <= 100) else {
            return fail("InvalidRequest", 400);
        };
        if dids.iter().any(|d| {
            !d.as_str()
                .is_some_and(|s| crate::atproto_data::document_url(s).is_some())
        }) {
            return fail("InvalidRequest", 400);
        }
        for did in dids {
            if let Some(did) = did.as_str() {
                member_map.remove(did);
            }
        }
        db.prepare("DELETE FROM atproto_space_members WHERE space_uri=?1 AND did IN (SELECT value FROM json_each(?2))
          AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?3)")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(&p["dids"].to_string()),&D1Type::Text(&nonce)])?
    } else {
        return fail("MethodNotAllowed", 405);
    };
    let mut stmts = vec![guard, mutation];
    let members: Vec<_> = member_map.into_values().collect();
    stmts.extend(publication(
        &db,
        uri,
        &actor.atproto_did,
        &rev,
        &nonce,
        &policy_value,
        &members,
    )?);
    let results = db.batch(stmts).await?;
    if results[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        return fail("ConcurrentWrite", 409);
    }
    reply(json!({}), 200)
}

/// Publish the authority's configuration records in the same transaction as
/// the policy change. A unique nonce prevents a failed CAS from publishing.
fn publication(
    db: &worker::D1Database,
    uri: &str,
    authority: &str,
    rev: &str,
    nonce: &str,
    policy: &Value,
    members: &[Member],
) -> Result<Vec<worker::D1PreparedStatement>> {
    let mut records = Vec::new();
    let mut add = |collection: &str, key: &str, value: Value| -> Result<()> {
        let cid = crate::atproto_data::record_cid(&value, collection)
            .map_err(|e| worker::Error::RustError(e.to_string()))?
            .to_string();
        records.push(json!({"collection":collection,"rkey":key,"cid":cid,"value":value}));
        Ok(())
    };
    if policy["publishPolicy"] == true {
        add(
            "com.atproto.space.policy",
            "self",
            json!({"$type":"com.atproto.space.policy","policy":policy}),
        )?;
    }
    if policy["$type"] == "com.atproto.memberspace.policy" && policy["publishMembers"] == true {
        for m in members {
            let key = m.did.replace("%3A", ":");
            add(
                "com.atproto.memberspace.member",
                &key,
                json!({"$type":"com.atproto.memberspace.member","read":m.can_read!=0,"write":m.can_write!=0}),
            )?;
        }
    }
    let data = json!(records).to_string();
    let log=db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,cid,prev)
      SELECT r.space_uri,r.repo_did,?3,r.collection,r.rkey,
        (SELECT json_extract(i.value,'$.cid') FROM json_each(?5) i WHERE json_extract(i.value,'$.collection')=r.collection AND json_extract(i.value,'$.rkey')=r.rkey),r.cid
      FROM atproto_space_records r WHERE r.space_uri=?1 AND r.repo_did=?2
      AND r.collection IN ('com.atproto.space.policy','com.atproto.memberspace.member')
      AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?4)
      AND NOT EXISTS(SELECT 1 FROM json_each(?5) i WHERE json_extract(i.value,'$.collection')=r.collection AND json_extract(i.value,'$.rkey')=r.rkey AND json_extract(i.value,'$.cid')=r.cid)")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(authority),&D1Type::Text(rev),&D1Type::Text(nonce),&D1Type::Text(&data)])?;
    let remove=db.prepare("DELETE FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2
      AND collection IN ('com.atproto.space.policy','com.atproto.memberspace.member')
      AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?3)
      AND NOT EXISTS(SELECT 1 FROM json_each(?4) i WHERE json_extract(i.value,'$.collection')=atproto_space_records.collection AND json_extract(i.value,'$.rkey')=atproto_space_records.rkey)")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(authority),&D1Type::Text(nonce),&D1Type::Text(&data)])?;
    let put=db.prepare("INSERT INTO atproto_space_records(space_uri,repo_did,collection,rkey,cid,value_json,revision)
      SELECT ?1,?2,json_extract(value,'$.collection'),json_extract(value,'$.rkey'),json_extract(value,'$.cid'),json_extract(value,'$.value'),?3
      FROM json_each(?5) WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?4)
      ON CONFLICT(space_uri,repo_did,collection,rkey) DO UPDATE SET cid=excluded.cid,value_json=excluded.value_json,revision=excluded.revision
      WHERE atproto_space_records.cid<>excluded.cid")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(authority),&D1Type::Text(rev),&D1Type::Text(nonce),&D1Type::Text(&data)])?;
    // Log new records separately, before the upsert.
    let additions=db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,cid,prev)
      SELECT ?1,?2,?3,json_extract(i.value,'$.collection'),json_extract(i.value,'$.rkey'),json_extract(i.value,'$.cid'),NULL
      FROM json_each(?5) i WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?4)
      AND NOT EXISTS(SELECT 1 FROM atproto_space_records r WHERE r.space_uri=?1 AND r.repo_did=?2 AND r.collection=json_extract(i.value,'$.collection') AND r.rkey=json_extract(i.value,'$.rkey'))")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(authority),&D1Type::Text(rev),&D1Type::Text(nonce),&D1Type::Text(&data)])?;
    Ok(vec![log, additions, remove, put])
}

#[cfg(test)]
mod tests {
    use super::{parse_ref, policy};
    use serde_json::json;

    #[test]
    fn policies_validate_fields_and_managing_app() {
        assert_eq!(
            policy(&json!({"$type":"com.atproto.personalspace.policy"})),
            Some("personal")
        );
        assert_eq!(
            policy(
                &json!({"$type":"com.atproto.memberspace.policy","publicRead":true,"allowedApps":["https://example.com"]})
            ),
            Some("members")
        );
        assert_eq!(
            policy(
                &json!({"$type":"com.atproto.managedspace.policy","managingApp":"did:web:example.com#app"})
            ),
            Some("managed")
        );
        for value in [
            json!(null),
            json!({"$type":"unknown"}),
            json!({"$type":"com.atproto.personalspace.policy","extra":true}),
            json!({"$type":"com.atproto.memberspace.policy","publicRead":"true"}),
            json!({"$type":"com.atproto.memberspace.policy","allowedApps":["invalid"]}),
            json!({"$type":"com.atproto.managedspace.policy","managingApp":"did:web:example.com"}),
        ] {
            assert!(policy(&value).is_none(), "{value}");
        }
    }

    #[test]
    fn space_references_reject_traversal_and_extra_segments() {
        assert!(parse_ref("at:space/did:web:example.com/app.bsky.feed.post/key").is_some());
        for uri in [
            "at://did:web:example.com/app.bsky.feed.post/key",
            "at:space/did:web:example.com/app.bsky.feed.post/..",
            "at:space/did:web:example.com/app.bsky.feed.post/key/extra",
            "at:space/not-a-did/app.bsky.feed.post/key",
            "at:space/did:web:example.com/invalid/key",
        ] {
            assert!(parse_ref(uri).is_none(), "{uri}");
        }
    }
}

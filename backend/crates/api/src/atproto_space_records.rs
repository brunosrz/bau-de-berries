//! Space records are stored separately from public repository records.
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
#[derive(Deserialize)]
struct Record {
    collection: String,
    rkey: String,
    cid: String,
    value_json: String,
}

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    if matches!(method, "getRecord" | "listRecords")
        && req
            .headers()
            .get("Authorization")?
            .is_some_and(|s| s.starts_with("Atproto-Space-Credential "))
    {
        return super::atproto_space_sync::read(req, env, method).await;
    }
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
    let read = matches!(method, "getRecord" | "listRecords");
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
    if actor.status != "active"
        || (!token.starts_with("bdbat_")
            && (actor.privileged != 1 || actor.app_password_id.is_some()))
    {
        return fail("NotAuthorized", 403);
    }
    let mut p = json!({});
    if read {
        for (k, v) in req.url()?.query_pairs() {
            p[k.as_ref()] = json!(v);
        }
    } else {
        let bytes = req.bytes().await?;
        if bytes.len() > 1_000_000 {
            return fail("InvalidRequest", 413);
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return fail("InvalidRequest", 400);
        };
        p = v;
    }
    let Some(uri) = p["space"].as_str() else {
        return fail("InvalidRequest", 400);
    };
    let Some((authority, _, _)) = super::atproto_spaces::parse_ref(uri) else {
        return fail("InvalidSpaceUri", 400);
    };
    if p["repo"].as_str() != Some(&actor.atproto_did) {
        return fail("NotAuthorized", 403);
    }
    let db = env.d1("DB")?;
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
    let owner = space.authority_id == actor.account_id && authority == actor.atproto_did;
    let membership = db
        .prepare(
            "SELECT can_read,can_write FROM atproto_space_members WHERE space_uri=?1 AND did=?2",
        )
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(&actor.atproto_did)])?
        .first::<Value>(None)
        .await?;
    let allowed = if owner {
        true
    } else if space.policy_type == "members" && policy.get("allowedApps").is_none() {
        if read {
            policy["publicRead"] == true || membership.as_ref().is_some_and(|m| m["can_read"] == 1)
        } else {
            membership
                .as_ref()
                .map_or(policy["publicWrite"] == true, |m| m["can_write"] == 1)
        }
    } else if space.policy_type == "managed" {
        let Some((can_read, can_write)) = super::atproto_space_sync::managed_access(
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
        if read { can_read } else { can_write }
    } else {
        false
    };
    if !allowed {
        return fail("NotAuthorized", 403);
    }
    if token.starts_with("bdbat_") && matches!(method, "applyWrites" | "clearRecords") {
        if method == "applyWrites" {
            let Some(writes) = p["writes"].as_array() else {
                return fail("InvalidRequest", 400);
            };
            for w in writes {
                let action = match w["$type"].as_str() {
                    Some("com.atproto.space.applyWrites#create") => "create",
                    Some("com.atproto.space.applyWrites#update") => "update",
                    Some("com.atproto.space.applyWrites#delete") => "delete",
                    _ => return fail("InvalidRequest", 400),
                };
                let Some(collection) = w["collection"].as_str() else {
                    return fail("InvalidRequest", 400);
                };
                if !super::atproto_spaces::access(
                    env,
                    &token,
                    &actor,
                    uri,
                    action,
                    Some(collection),
                    false,
                )
                .await?
                {
                    return fail("NotAuthorized", 403);
                }
            }
        } else {
            let rows = db.prepare("SELECT DISTINCT collection FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2")
                .bind_refs([&D1Type::Text(uri), &D1Type::Text(&actor.atproto_did)])?
                .all().await?.results::<Value>()?;
            // Even an empty repository requires a delete grant.
            if rows.is_empty() {
                if !super::atproto_spaces::access(env, &token, &actor, uri, "delete", None, false)
                    .await?
                {
                    return fail("NotAuthorized", 403);
                }
            }
            for row in rows {
                let Some(collection) = row["collection"].as_str() else {
                    return fail("InvalidRequest", 400);
                };
                if !super::atproto_spaces::access(
                    env,
                    &token,
                    &actor,
                    uri,
                    "delete",
                    Some(collection),
                    false,
                )
                .await?
                {
                    return fail("NotAuthorized", 403);
                }
            }
        }
    }
    if matches!(method, "applyWrites" | "clearRecords") {
        return batch(&db, uri, &actor.atproto_did, &space.revision, &p, method, o).await;
    }
    let collection = p["collection"].as_str().unwrap_or("");
    let rkey = p["rkey"].as_str().unwrap_or("");
    if (!collection.is_empty() && !crate::atproto_data::valid_nsid(collection))
        || (!rkey.is_empty()
            && (!crate::atproto_data::valid_rkey(rkey) || matches!(rkey, "." | "..")))
        || (method != "listRecords" && collection.is_empty())
        || (matches!(method, "getRecord" | "putRecord" | "deleteRecord") && rkey.is_empty())
    {
        return fail("InvalidRequest", 400);
    }
    if !read && protected(collection) {
        return fail("InvalidRequest", 400);
    }
    if read {
        if !super::atproto_spaces::access(env, &token, &actor, uri, "read_self", None, false)
            .await?
        {
            return fail("NotAuthorized", 403);
        }
        let rows = if method == "getRecord" {
            db.prepare("SELECT collection,rkey,cid,value_json FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?5)")
              .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(collection),&D1Type::Text(rkey),&D1Type::Text(&space.revision)])?.all().await?.results::<Record>()?
        } else {
            let Some(limit) = p
                .get("limit")
                .map_or(Some(50), |v| v.as_str()?.parse::<i32>().ok())
                .filter(|n| (1..=1000).contains(n))
            else {
                return fail("InvalidRequest", 400);
            };
            let cursor = p["cursor"].as_str().unwrap_or("");
            db.prepare("SELECT collection,rkey,cid,value_json FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND (?3='' OR collection=?3) AND (collection || '/' || rkey)>?4 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?5) ORDER BY collection,rkey LIMIT ?6")
              .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(collection),&D1Type::Text(cursor),&D1Type::Text(&space.revision),&D1Type::Integer(limit+1)])?.all().await?.results::<Record>()?
        };
        if method == "getRecord" {
            let Some(r) = rows.into_iter().next() else {
                return fail("RecordNotFound", 400);
            };
            let record_uri = format!("{uri}/{}/{}/{}", actor.atproto_did, r.collection, r.rkey);
            let mut response = reply(
                json!({"uri":record_uri,"cid":r.cid,"value":serde_json::from_str::<Value>(&r.value_json).unwrap_or(Value::Null)}),
                200,
            )?;
            response
                .headers_mut()
                .set("Vary", "Authorization, Accept-Signature, Origin")?;
            if let Some(accept) = req.headers().get("Accept-Signature")? {
                let kem = super::atproto_space_kem_key(env, &actor.atproto_did)?;
                let Some((covered, input, signature)) =
                    crate::atproto_space_kem::record_mac(&accept, &kem, &record_uri, &r.cid)
                else {
                    return fail("InvalidSpaceMac", 400);
                };
                response
                    .headers_mut()
                    .set("Atproto-Space-Record", &covered)?;
                response.headers_mut().set("Signature-Input", &input)?;
                response.headers_mut().set("Signature", &signature)?;
                response.headers_mut().set(
                    "Access-Control-Expose-Headers",
                    "Atproto-Space-Record, Signature-Input, Signature",
                )?;
            }
            return Ok(response);
        }
        let limit = p["limit"]
            .as_str()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(50);
        let mut out = json!({"records":rows.iter().take(limit).map(|r| {
          let mut v=json!({"collection":r.collection,"rkey":r.rkey,"cid":r.cid});
          if p["excludeValues"]!="true" { v["value"]=serde_json::from_str(&r.value_json).unwrap_or(Value::Null); } v
        }).collect::<Vec<_>>()});
        if rows.len() > limit && limit > 0 {
            let r = &rows[limit - 1];
            out["cursor"] = json!(format!("{}/{}", r.collection, r.rkey));
        }
        return reply(out, 200);
    }
    // The same revision guard protects writes against concurrent policy changes.
    let Some(rev) = super::atproto_records_worker::tid(
        worker::Date::now().as_millis() * 1000,
        &space.revision,
        0,
    ) else {
        return fail("InternalError", 500);
    };
    let key = if rkey.is_empty() { rev.as_str() } else { rkey };
    let old=db.prepare("SELECT cid FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(collection),&D1Type::Text(key)])?.first::<String>(Some("cid")).await?;
    let action = if method == "deleteRecord" {
        "delete"
    } else if old.is_some() {
        "update"
    } else {
        "create"
    };
    if !super::atproto_spaces::access(env, &token, &actor, uri, action, Some(collection), false)
        .await?
    {
        return fail("NotAuthorized", 403);
    }
    if method == "createRecord" && old.is_some() {
        return fail("RecordAlreadyExists", 400);
    }
    let (cid, value) = if method == "deleteRecord" {
        (String::new(), String::new())
    } else {
        let record = &p["record"];
        let Ok(cid) = crate::atproto_data::record_cid(record, collection) else {
            return fail("InvalidRecord", 400);
        };
        (cid.to_string(), record.to_string())
    };
    let guard = db
        .prepare("UPDATE atproto_spaces SET revision=?1 WHERE uri=?2 AND revision=?3")
        .bind_refs([
            &D1Type::Text(&rev),
            &D1Type::Text(uri),
            &D1Type::Text(&space.revision),
        ])?;
    let write = if method == "deleteRecord" {
        db.prepare("DELETE FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4 AND changes()>0 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?5)")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(collection),&D1Type::Text(key),&D1Type::Text(&rev)])?
    } else {
        db.prepare("INSERT INTO atproto_space_records(space_uri,repo_did,collection,rkey,cid,value_json,revision)
          SELECT ?1,?2,?3,?4,?5,?6,?7 WHERE changes()>0 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?7)
          ON CONFLICT(space_uri,repo_did,collection,rkey) DO UPDATE SET cid=excluded.cid,value_json=excluded.value_json,revision=excluded.revision")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(collection),&D1Type::Text(key),&D1Type::Text(&cid),&D1Type::Text(&value),&D1Type::Text(&rev)])?
    };
    let op=db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,cid,prev)
      SELECT ?1,?2,?3,?4,?5,NULLIF(?6,''),NULLIF(?7,'') WHERE changes()>0 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?3) AND (?6<>'' OR ?7<>'')")
      .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&rev),&D1Type::Text(collection),&D1Type::Text(key),&D1Type::Text(&cid),&D1Type::Text(old.as_deref().unwrap_or(""))])?;
    let result = db.batch(vec![guard, write, op]).await?;
    if result[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        return fail("ConcurrentWrite", 409);
    }
    if method == "deleteRecord" {
        return reply(json!({}), 200);
    }
    reply(
        json!({"uri":format!("{uri}/{}/{collection}/{key}",actor.atproto_did),"cid":cid,"validationStatus":"unknown"}),
        200,
    )
}

pub(super) fn protected(collection: &str) -> bool {
    matches!(
        collection,
        "com.atproto.space.policy" | "com.atproto.memberspace.member"
    )
}

async fn batch(
    db: &worker::D1Database,
    uri: &str,
    did: &str,
    previous: &str,
    p: &Value,
    method: &str,
    origin: Option<&str>,
) -> Result<Response> {
    let reply =
        |v: Value, s| super::api_cors_response(Response::from_json(&v)?.with_status(s), origin);
    let fail = |e: &str, s| reply(json!({"error":e}), s);
    let Some(rev) =
        super::atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, previous, 0)
    else {
        return fail("InternalError", 500);
    };
    let nonce = uuid::Uuid::new_v4().to_string();
    let guard = db
        .prepare(
            "UPDATE atproto_spaces SET revision=?1,write_nonce=?2 WHERE uri=?3 AND revision=?4",
        )
        .bind_refs([
            &D1Type::Text(&rev),
            &D1Type::Text(&nonce),
            &D1Type::Text(uri),
            &D1Type::Text(previous),
        ])?;
    if method == "clearRecords" {
        // Configuration records are retained when clearing an authority's repo.
        let log=db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,cid,prev)
          SELECT r.space_uri,r.repo_did,?1,r.collection,r.rkey,NULL,r.cid FROM atproto_space_records r
          WHERE r.space_uri=?2 AND r.repo_did=?3 AND r.collection NOT IN ('com.atproto.space.policy','com.atproto.memberspace.member')
          AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?2 AND write_nonce=?4)")
          .bind_refs([&D1Type::Text(&rev),&D1Type::Text(uri),&D1Type::Text(did),&D1Type::Text(&nonce)])?;
        let clear = db
            .prepare(
                "DELETE FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2
          AND collection NOT IN ('com.atproto.space.policy','com.atproto.memberspace.member')
          AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?3)",
            )
            .bind_refs([
                &D1Type::Text(uri),
                &D1Type::Text(did),
                &D1Type::Text(&nonce),
            ])?;
        let res = db.batch(vec![guard, log, clear]).await?;
        if res[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return fail("ConcurrentWrite", 409);
        }
        return reply(json!({}), 200);
    }
    let Some(writes) = p["writes"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 100)
    else {
        return fail("InvalidRequest", 400);
    };
    let mut seen = std::collections::HashSet::new();
    let mut prepared = Vec::new();
    for (index, w) in writes.iter().enumerate() {
        let kind = match w["$type"].as_str() {
            Some("com.atproto.space.applyWrites#create") => "create",
            Some("com.atproto.space.applyWrites#update") => "update",
            Some("com.atproto.space.applyWrites#delete") => "delete",
            _ => return fail("InvalidRequest", 400),
        };
        let Some(collection) = w["collection"]
            .as_str()
            .filter(|s| crate::atproto_data::valid_nsid(s) && !protected(s))
        else {
            return fail("InvalidRequest", 400);
        };
        let generated = super::atproto_records_worker::tid(
            worker::Date::now().as_millis() * 1000,
            &rev,
            index as u16,
        )
        .unwrap_or_default();
        let key = w["rkey"]
            .as_str()
            .unwrap_or(if kind == "create" { &generated } else { "" });
        if !crate::atproto_data::valid_rkey(key)
            || matches!(key, "." | "..")
            || !seen.insert((collection.to_owned(), key.to_owned()))
        {
            return fail("InvalidRequest", 400);
        }
        let old=db.prepare("SELECT cid FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(did),&D1Type::Text(collection),&D1Type::Text(key)])?.first::<String>(Some("cid")).await?;
        if kind == "create" && old.is_some() {
            return fail("RecordAlreadyExists", 400);
        }
        if kind == "update" && old.is_none() {
            return fail("RecordNotFound", 400);
        }
        let (cid, value) = if kind == "delete" {
            (String::new(), String::new())
        } else {
            let Ok(cid) = crate::atproto_data::record_cid(&w["value"], collection) else {
                return fail("InvalidRecord", 400);
            };
            (cid.to_string(), w["value"].to_string())
        };
        prepared.push((
            kind,
            collection.to_owned(),
            key.to_owned(),
            cid,
            value,
            old.unwrap_or_default(),
        ));
    }
    let mut statements = vec![guard];
    let mut results = Vec::new();
    for (kind, collection, key, cid, value, old) in &prepared {
        let base = [
            D1Type::Text(uri),
            D1Type::Text(did),
            D1Type::Text(collection),
            D1Type::Text(key),
        ];
        if *kind == "delete" {
            statements.push(db.prepare("DELETE FROM atproto_space_records WHERE space_uri=?1 AND repo_did=?2 AND collection=?3 AND rkey=?4
              AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?5)")
              .bind_refs([&base[0],&base[1],&base[2],&base[3],&D1Type::Text(&nonce)])?);
        } else {
            statements.push(db.prepare("INSERT INTO atproto_space_records(space_uri,repo_did,collection,rkey,cid,value_json,revision)
              SELECT ?1,?2,?3,?4,?5,?6,?7 WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?8)
              ON CONFLICT(space_uri,repo_did,collection,rkey) DO UPDATE SET cid=excluded.cid,value_json=excluded.value_json,revision=excluded.revision")
              .bind_refs([&base[0],&base[1],&base[2],&base[3],&D1Type::Text(cid),&D1Type::Text(value),&D1Type::Text(&rev),&D1Type::Text(&nonce)])?);
        }
        if *kind != "delete" || !old.is_empty() {
            statements.push(db.prepare("INSERT INTO atproto_space_record_ops(space_uri,repo_did,revision,collection,rkey,cid,prev)
              SELECT ?1,?2,?3,?4,?5,NULLIF(?6,''),NULLIF(?7,'') WHERE EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND write_nonce=?8)")
              .bind_refs([&D1Type::Text(uri),&D1Type::Text(did),&D1Type::Text(&rev),&D1Type::Text(collection),&D1Type::Text(key),&D1Type::Text(cid),&D1Type::Text(old),&D1Type::Text(&nonce)])?);
        }
        let tag = match *kind {
            "create" => "createResult",
            "update" => "updateResult",
            _ => "deleteResult",
        };
        let mut result = json!({"$type":format!("com.atproto.space.applyWrites#{tag}")});
        if *kind != "delete" {
            result["uri"] = json!(format!("{uri}/{did}/{collection}/{key}"));
            result["cid"] = json!(cid);
            result["validationStatus"] = json!("unknown");
        }
        results.push(result);
    }
    let res = db.batch(statements).await?;
    if res[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        return fail("ConcurrentWrite", 409);
    }
    reply(json!({"results":results}), 200)
}

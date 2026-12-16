//! Authority-owned space policy and membership management.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn policy(value: &Value) -> Option<&'static str> {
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
    let read = matches!(method, "getSpace" | "listSpaces" | "listMembers");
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
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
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
        let result=db.prepare("INSERT OR IGNORE INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision) VALUES(?1,?2,?3,?4,?5,?6,?7)")
          .bind_refs([&D1Type::Text(&uri),&D1Type::Text(&actor.account_id),&D1Type::Text(kind),&D1Type::Text(key),&D1Type::Text(&p["policy"].to_string()),&D1Type::Text(pt),&D1Type::Text(&rev)])?.run().await?;
        if result.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return fail("SpaceAlreadyExists", 400);
        }
        return reply(json!({"space":uri}), 200);
    }
    if method == "listSpaces" {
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
        let rows=db.prepare("SELECT s.uri,s.revision,s.authority_id FROM atproto_spaces s WHERE s.uri>?1 AND (?2='' OR s.space_type=?2) AND (?3='' OR s.uri LIKE 'at:space/' || ?3 || '/%') AND (s.authority_id=?4 OR EXISTS(SELECT 1 FROM atproto_space_members m WHERE m.space_uri=s.uri AND m.did=?5 AND m.can_write=1)) ORDER BY s.uri LIMIT ?6")
          .bind_refs([&D1Type::Text(cursor),&D1Type::Text(kind),&D1Type::Text(did),&D1Type::Text(&actor.account_id),&D1Type::Text(&actor.atproto_did),&D1Type::Integer(limit)])?.all().await?.results::<Value>()?;
        let mut out = json!({"spaces":rows.iter().map(|r| if r["authority_id"]==actor.account_id {json!({"space":r["uri"],"spaceRev":r["revision"]})} else {json!({"space":r["uri"]})}).collect::<Vec<_>>()});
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
        let updated=db.prepare("UPDATE atproto_spaces SET policy_json=?1,policy_type=?2,revision=?3 WHERE uri=?4 AND authority_id=?5 AND revision=?6")
          .bind_refs([&D1Type::Text(&p["policy"].to_string()),&D1Type::Text(pt),&D1Type::Text(&rev),&D1Type::Text(uri),&D1Type::Text(&actor.account_id),&D1Type::Text(&row.revision)])?.run().await?;
        if updated.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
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
    let guard=db.prepare("UPDATE atproto_spaces SET revision=?1 WHERE uri=?2 AND authority_id=?3 AND revision=?4 AND policy_type='members'")
      .bind_refs([&D1Type::Text(&rev),&D1Type::Text(uri),&D1Type::Text(&actor.account_id),&D1Type::Text(&row.revision)])?;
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
        db.prepare("INSERT INTO atproto_space_members(space_uri,did,can_read,can_write)
          SELECT ?1,json_extract(value,'$.did'),json_extract(value,'$.read'),json_extract(value,'$.write') FROM json_each(?2)
          WHERE changes()>0 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?3)
          ON CONFLICT(space_uri,did) DO UPDATE SET can_read=excluded.can_read,can_write=excluded.can_write")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(&p["members"].to_string()),&D1Type::Text(&rev)])?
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
        db.prepare("DELETE FROM atproto_space_members WHERE space_uri=?1 AND did IN (SELECT value FROM json_each(?2))
          AND changes()>0 AND EXISTS(SELECT 1 FROM atproto_spaces WHERE uri=?1 AND revision=?3)")
          .bind_refs([&D1Type::Text(uri),&D1Type::Text(&p["dids"].to_string()),&D1Type::Text(&rev)])?
    } else {
        return fail("MethodNotAllowed", 405);
    };
    let results = db.batch(vec![guard, mutation]).await?;
    if results[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
        return fail("ConcurrentWrite", 409);
    }
    reply(json!({}), 200)
}

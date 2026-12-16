//! Scoped settings for Ozone operators and their personal preferences.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

const SERVICE_DID: &str = "did:web:api.baudeberries.com";
fn role_token(role: &str) -> Option<&'static str> {
    match role {
        "admin" => Some("tools.ozone.team.defs#roleAdmin"),
        "moderator" => Some("tools.ozone.team.defs#roleModerator"),
        "triage" => Some("tools.ozone.team.defs#roleTriage"),
        "verifier" => Some("tools.ozone.team.defs#roleVerifier"),
        _ => None,
    }
}
fn parse_role(token: &str) -> Option<&'static str> {
    ["admin", "moderator", "triage", "verifier"]
        .into_iter()
        .find(|r| role_token(r) == Some(token))
}
#[derive(Deserialize)]
struct OptionRow {
    scope: String,
    owner_did: String,
    key: String,
    value_json: String,
    description: Option<String>,
    manager_role: Option<String>,
    created_by: String,
    updated_by: String,
    created_at: String,
    updated_at: String,
}
const SELECT: &str = "SELECT scope,owner_did,key,value_json,description,manager_role,created_by,updated_by,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) created_at,strftime('%Y-%m-%dT%H:%M:%fZ',updated_at) updated_at FROM ozone_settings";
fn view(row: OptionRow) -> Value {
    let mut v = json!({"scope":row.scope,"did":row.owner_did,"key":row.key,
        "value":serde_json::from_str::<Value>(&row.value_json).unwrap_or(Value::Null),
        "createdBy":row.created_by,"lastUpdatedBy":row.updated_by,
        "createdAt":row.created_at,"updatedAt":row.updated_at});
    if let Some(d) = row.description {
        v["description"] = json!(d);
    }
    if let Some(r) = row.manager_role.and_then(|r| role_token(&r)) {
        v["managerRole"] = json!(r);
    }
    v
}
pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let reply = |v: Value, status| {
        let mut r = super::api_cors_response(
            Response::from_json(&v)?.with_status(status),
            origin.as_deref(),
        )?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    let list = method == "listOptions";
    if req.method() != if list { Method::Get } else { Method::Post } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    let db = env.d1("DB")?;
    let Some(role) = super::ozone_team::role(&db, &actor.account_id).await? else {
        return reply(json!({"error":"Forbidden"}), 403);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let params: Vec<(String, String)> = if list {
        req.url()?.query_pairs().into_owned().collect()
    } else {
        Vec::new()
    };
    let input: Value = if list {
        Value::Null
    } else {
        let bytes = req.bytes().await?;
        if bytes.len() > 262144 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let Ok(v) = serde_json::from_slice(&bytes) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        v
    };
    let scope = if list {
        params
            .iter()
            .find(|(k, _)| k == "scope")
            .map(|(_, v)| v.as_str())
            .unwrap_or("instance")
    } else {
        input["scope"].as_str().unwrap_or("")
    };
    let owner = match scope {
        "personal" => actor.atproto_did.as_str(),
        "instance" => SERVICE_DID,
        _ => return reply(json!({"error":"InvalidRequest"}), 400),
    };
    // Instance settings default to admin management. Other managers must match exactly.
    if list {
        let one = |key: &str| {
            params
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
                .unwrap_or("")
        };
        let limit = if one("limit").is_empty() {
            Some(50)
        } else {
            one("limit").parse::<i32>().ok()
        };
        let Some(limit) = limit.filter(|n| (1..=100).contains(n)) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let keys: Vec<_> = params
            .iter()
            .filter(|(k, _)| k == "keys")
            .map(|(_, v)| v)
            .collect();
        if keys.len() > 100 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let keys = serde_json::to_string(&keys).unwrap_or_default();
        let cursor = one("cursor");
        let rows=db.prepare(&format!("{SELECT} WHERE scope=?1 AND owner_did=?2 AND key>?3 AND
          (CASE WHEN ?4<>'' THEN substr(key,1,length(?4))=?4 ELSE ?5='[]' OR key IN (SELECT value FROM json_each(?5)) END)
          ORDER BY key LIMIT ?6"))
          .bind_refs([&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(cursor),&D1Type::Text(one("prefix")),&D1Type::Text(&keys),&D1Type::Integer(limit+1)])?
          .all().await?.results::<OptionRow>()?;
        let more = rows.len() > limit as usize;
        let options: Vec<_> = rows.into_iter().take(limit as usize).map(view).collect();
        let mut out = json!({"options":options});
        if more {
            out["cursor"] = out["options"]
                .as_array()
                .and_then(|a| a.last())
                .map(|v| v["key"].clone())
                .unwrap_or(Value::Null);
        }
        return reply(out, 200);
    }
    if method == "upsertOption" {
        let Some(key) = input["key"]
            .as_str()
            .filter(|s| crate::atproto_data::valid_nsid(s))
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        if input.get("value").is_none()
            || input
                .get("description")
                .is_some_and(|v| v.as_str().is_none_or(|s| s.len() > 2000))
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let manager = match input.get("managerRole") {
            None => None,
            Some(v) => match v.as_str().and_then(parse_role) {
                Some(r) => Some(r),
                None => return reply(json!({"error":"InvalidRequest"}), 400),
            },
        };
        if scope == "personal" && manager.is_some() {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let existing=db.prepare("SELECT manager_role FROM ozone_settings WHERE scope=?1 AND owner_did=?2 AND key=?3")
          .bind_refs([&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(key)])?.first::<Value>(None).await?;
        let current = existing
            .as_ref()
            .and_then(|v| v["manager_role"].as_str())
            .unwrap_or("admin");
        if scope == "instance"
            && (role != "admin" && role != current || manager.is_some() && role != "admin")
        {
            return reply(json!({"error":"Forbidden"}), 403);
        }
        let manager = if scope == "instance" && role != "admin" {
            Some(current)
        } else {
            manager
        };
        let value = input["value"].to_string();
        let description = input["description"].as_str().unwrap_or("");
        let audit = uuid::Uuid::new_v4().to_string();
        let results = db.batch(vec![
          db.prepare("INSERT INTO ozone_settings(scope,owner_did,key,value_json,description,manager_role,created_by,updated_by)
            VALUES (?1,?2,?3,?4,nullif(?5,''),nullif(?6,''),?7,?7)
            ON CONFLICT(scope,owner_did,key) DO UPDATE SET value_json=excluded.value_json,description=excluded.description,
             manager_role=excluded.manager_role,updated_by=excluded.updated_by,updated_at=CURRENT_TIMESTAMP
            WHERE ?8='admin' OR scope='personal' OR coalesce(ozone_settings.manager_role,'admin')=?8 RETURNING key")
           .bind_refs([&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(key),&D1Type::Text(&value),&D1Type::Text(description),&D1Type::Text(manager.unwrap_or("")),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&role)])?,
          db.prepare("INSERT INTO ozone_setting_audit(id,scope,owner_did,key,actor_did,action)
           SELECT ?1,?2,?3,?4,?5,'upsert' WHERE EXISTS(SELECT 1 FROM ozone_settings WHERE scope=?2 AND owner_did=?3 AND key=?4 AND updated_by=?5 AND (?2='personal' OR ?6='admin' OR coalesce(manager_role,'admin')=?6))")
           .bind_refs([&D1Type::Text(&audit),&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(key),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&role)])?
        ]).await?;
        if results[0].results::<Value>()?.is_empty() {
            return reply(json!({"error":"Forbidden"}), 403);
        }
        let row = db
            .prepare(&format!(
                "{SELECT} WHERE scope=?1 AND owner_did=?2 AND key=?3"
            ))
            .bind_refs([
                &D1Type::Text(scope),
                &D1Type::Text(owner),
                &D1Type::Text(key),
            ])?
            .first::<OptionRow>(None)
            .await?;
        return match row {
            Some(r) => reply(json!({"option":view(r)}), 200),
            None => reply(json!({"error":"Forbidden"}), 403),
        };
    }
    let Some(keys) = input["keys"].as_array().filter(|a| {
        !a.is_empty()
            && a.len() <= 200
            && a.iter()
                .all(|v| v.as_str().is_some_and(crate::atproto_data::valid_nsid))
    }) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let keys = serde_json::to_string(keys).unwrap_or_default();
    let forbidden=db.prepare("SELECT 1 AS found FROM ozone_settings WHERE scope=?1 AND owner_did=?2 AND key IN (SELECT value FROM json_each(?3)) AND ?1='instance' AND ?4!='admin' AND coalesce(manager_role,'admin')!=?4 LIMIT 1")
      .bind_refs([&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(&keys),&D1Type::Text(&role)])?.first::<i32>(Some("found")).await?.is_some();
    if forbidden {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    db.batch(vec![
      db.prepare("INSERT INTO ozone_setting_audit(id,scope,owner_did,key,actor_did,action)
       SELECT lower(hex(randomblob(16))),scope,owner_did,key,?4,'remove' FROM ozone_settings
       WHERE scope=?1 AND owner_did=?2 AND key IN (SELECT value FROM json_each(?3))
       AND (?1='personal' OR ?5='admin' OR coalesce(manager_role,'admin')=?5)")
       .bind_refs([&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(&keys),&D1Type::Text(&actor.atproto_did),&D1Type::Text(&role)])?,
      db.prepare("DELETE FROM ozone_settings WHERE scope=?1 AND owner_did=?2 AND key IN (SELECT value FROM json_each(?3)) AND (?1='personal' OR ?4='admin' OR coalesce(manager_role,'admin')=?4)")
       .bind_refs([&D1Type::Text(scope),&D1Type::Text(owner),&D1Type::Text(&keys),&D1Type::Text(&role)])?
    ]).await?;
    reply(json!({}), 200)
}

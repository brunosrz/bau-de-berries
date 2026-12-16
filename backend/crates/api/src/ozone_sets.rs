//! Named moderation sets with durable, deduplicated values.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(o: Option<&str>, v: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}
#[derive(Deserialize)]
struct Set {
    name: String,
    description: Option<String>,
    set_size: i64,
    created_at: String,
    updated_at: String,
}
const SELECT: &str = "SELECT s.name,s.description,(SELECT count(*) FROM ozone_set_values v WHERE v.set_name=s.name) set_size,strftime('%Y-%m-%dT%H:%M:%fZ',s.created_at) created_at,strftime('%Y-%m-%dT%H:%M:%fZ',s.updated_at) updated_at FROM ozone_sets s";
fn view(s: Set) -> Value {
    let mut v = json!({"name":s.name,"setSize":s.set_size,"createdAt":s.created_at,"updatedAt":s.updated_at});
    if let Some(d) = s.description {
        v["description"] = json!(d);
    }
    v
}
fn valid_name(n: &str) -> bool {
    (3..=128).contains(&n.len()) && !n.chars().any(char::is_control)
}

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    let write = matches!(
        method,
        "upsertSet" | "deleteSet" | "addValues" | "deleteValues"
    );
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, POST, OPTIONS");
    }
    if req.method() != if write { Method::Post } else { Method::Get } {
        return reply(o, json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return reply(o, json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(o, json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(o, json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id,
        active: actor.status == "active",
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed
    {
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let input = if write {
        let bytes = req.bytes().await?;
        if bytes.len() > 262144 {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        v
    } else {
        json!(
            req.url()?
                .query_pairs()
                .into_owned()
                .collect::<std::collections::BTreeMap<_, _>>()
        )
    };
    if method == "querySets" {
        let limit = input["limit"]
            .as_str()
            .unwrap_or("50")
            .parse::<i32>()
            .unwrap_or(0);
        let cursor = input["cursor"]
            .as_str()
            .unwrap_or("0")
            .parse::<i32>()
            .unwrap_or(-1);
        let order = match input["sortBy"].as_str().unwrap_or("name") {
            "name" => "s.name",
            "createdAt" => "s.created_at",
            "updatedAt" => "s.updated_at",
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        };
        let dir = match input["sortDirection"].as_str().unwrap_or("asc") {
            "asc" => "ASC",
            "desc" => "DESC",
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        };
        if !(1..=100).contains(&limit) || cursor < 0 {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let rows=db.prepare(&format!("{SELECT} WHERE substr(s.name,1,length(?1))=?1 ORDER BY {order} {dir},s.name {dir} LIMIT ?2 OFFSET ?3"))
     .bind_refs([&D1Type::Text(input["namePrefix"].as_str().unwrap_or("")),&D1Type::Integer(limit+1),&D1Type::Integer(cursor)])?.all().await?.results::<Set>()?;
        let more = rows.len() > limit as usize;
        let mut v =
            json!({"sets":rows.into_iter().take(limit as usize).map(view).collect::<Vec<_>>()});
        if more {
            v["cursor"] = json!((cursor + limit).to_string());
        }
        return reply(o, v, 200);
    }
    let Some(name) = input["name"].as_str().filter(|n| valid_name(n)) else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if method == "upsertSet" {
        if input
            .get("description")
            .is_some_and(|v| v.as_str().is_none_or(|s| s.len() > 10240))
        {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        db.prepare("INSERT INTO ozone_sets(name,description) VALUES (?1,?2) ON CONFLICT(name) DO UPDATE SET description=excluded.description,updated_at=CURRENT_TIMESTAMP")
    .bind_refs([&D1Type::Text(name),&D1Type::Text(input["description"].as_str().unwrap_or(""))])?.run().await?;
    } else {
        let exists = db
            .prepare("SELECT 1 AS found FROM ozone_sets WHERE name=?1")
            .bind_refs([&D1Type::Text(name)])?
            .first::<Value>(None)
            .await?
            .is_some();
        if !exists {
            return reply(o, json!({"error":"SetNotFound"}), 400);
        }
    }
    if method == "deleteSet" {
        db.prepare("DELETE FROM ozone_sets WHERE name=?1")
            .bind_refs([&D1Type::Text(name)])?
            .run()
            .await?;
        return reply(o, json!({}), 200);
    }
    if matches!(method, "addValues" | "deleteValues") {
        let Some(values) =
            super::ozone_events::strings(input.get("values"), 1000).filter(|v| !v.is_empty())
        else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let values = json!(values).to_string();
        let sql = if method == "addValues" {
            "INSERT OR IGNORE INTO ozone_set_values(set_name,value) SELECT ?1,value FROM json_each(?2)"
        } else {
            "DELETE FROM ozone_set_values WHERE set_name=?1 AND value IN (SELECT value FROM json_each(?2))"
        };
        db.batch(vec![
            db.prepare(sql)
                .bind_refs([&D1Type::Text(name), &D1Type::Text(&values)])?,
            db.prepare("UPDATE ozone_sets SET updated_at=CURRENT_TIMESTAMP WHERE name=?1")
                .bind_refs([&D1Type::Text(name)])?,
        ])
        .await?;
        return reply(o, json!({}), 200);
    }
    let set = db
        .prepare(&format!("{SELECT} WHERE s.name=?1"))
        .bind_refs([&D1Type::Text(name)])?
        .first::<Set>(None)
        .await?;
    let Some(set) = set else {
        return reply(o, json!({"error":"SetNotFound"}), 400);
    };
    if method == "upsertSet" {
        return reply(o, view(set), 200);
    }
    let limit = input["limit"]
        .as_str()
        .unwrap_or("100")
        .parse::<i32>()
        .unwrap_or(0);
    if !(1..=1000).contains(&limit) {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    }
    let cursor = input["cursor"].as_str().unwrap_or("");
    let rows=db.prepare("SELECT value FROM ozone_set_values WHERE set_name=?1 AND value>?2 ORDER BY value LIMIT ?3")
  .bind_refs([&D1Type::Text(name),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
    let more = rows.len() > limit as usize;
    let next = rows
        .get((limit - 1) as usize)
        .and_then(|v| v["value"].as_str())
        .map(str::to_owned);
    let mut v = json!({"set":view(set),"values":rows.into_iter().take(limit as usize).filter_map(|v|v["value"].as_str().map(str::to_owned)).collect::<Vec<_>>()});
    if more {
        v["cursor"] = json!(next);
    }
    reply(o, v, 200)
}

//! URL safety rules and immutable moderation decision history.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn normalize(value: &str, pattern: &str) -> Option<String> {
    if value.len() > 2048 || value.chars().any(char::is_control) {
        return None;
    }
    match pattern {
        "domain" => {
            let url = crate::atproto_oauth::public_https_url(&format!("https://{value}"))?;
            (url.host_str()? == value.to_ascii_lowercase()
                && url.path() == "/"
                && url.query().is_none())
            .then(|| value.to_ascii_lowercase())
        }
        "url" => {
            let url = url::Url::parse(value).ok()?;
            (matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none())
            .then(|| url.to_string())
        }
        _ => None,
    }
}

/// Extract HTTP links from text and rich-text facet targets.
fn links(text: &str) -> Vec<url::Url> {
    let lowercase = text.to_ascii_lowercase();
    lowercase
        .match_indices("http")
        .filter_map(|(start, _)| {
            let tail = &text[start..];
            let prefix = &lowercase[start..];
            if !prefix.starts_with("https://") && !prefix.starts_with("http://") {
                return None;
            }
            let end = tail
                .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`'))
                .unwrap_or(tail.len());
            let candidate = tail[..end].trim_end_matches([')', ']', '}', ',', '.', '!', ';']);
            url::Url::parse(candidate).ok().filter(|u| {
                u.host_str().is_some() && u.username().is_empty() && u.password().is_none()
            })
        })
        .take(100)
        .collect()
}

pub(super) async fn blocked(db: &worker::D1Database, text: &str) -> Result<bool> {
    let urls = links(text);
    if urls.is_empty() {
        return Ok(false);
    }
    let exact: Vec<_> = urls.iter().map(url::Url::to_string).collect();
    let mut domains = Vec::new();
    for url in &urls {
        if let Some(host) = url.host_str() {
            let mut parts = host;
            while parts.contains('.') {
                domains.push(parts.to_owned());
                let Some((_, rest)) = parts.split_once('.') else {
                    break;
                };
                parts = rest;
            }
        }
    }
    let exact =
        serde_json::to_string(&exact).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let domains =
        serde_json::to_string(&domains).map_err(|e| worker::Error::RustError(e.to_string()))?;
    #[derive(Deserialize)]
    struct Match {
        url: String,
        pattern: String,
        action: String,
    }
    let rules = db
        .prepare(
            "SELECT url,pattern,action FROM ozone_safelink_rules WHERE
        (pattern='url' AND url IN (SELECT value FROM json_each(?1))) OR
        (pattern='domain' AND url IN (SELECT value FROM json_each(?2)))",
        )
        .bind_refs([&D1Type::Text(&exact), &D1Type::Text(&domains)])?
        .all()
        .await?
        .results::<Match>()?;
    Ok(urls.iter().any(|url| {
        let host = url.host_str().unwrap_or("");
        let best = rules
            .iter()
            .filter(|r| {
                if r.pattern == "url" {
                    r.url == url.as_str()
                } else {
                    host == r.url || host.ends_with(&format!(".{}", r.url))
                }
            })
            .max_by_key(|r| (r.pattern == "url", r.url.len()));
        best.is_some_and(|r| r.action == "block")
    }))
}

#[derive(Deserialize)]
struct Rule {
    url: String,
    pattern: String,
    action: String,
    reason: String,
    source: String,
    comment: Option<String>,
    created_by: String,
    created_at: String,
    updated_at: String,
}
fn rule_view(r: Rule) -> Value {
    let mut v = json!({"url":r.url,"pattern":r.pattern,"action":r.action,"reason":r.reason,
        "source":r.source,"createdBy":r.created_by,"createdAt":r.created_at,"updatedAt":r.updated_at});
    if let Some(c) = r.comment {
        v["comment"] = json!(c);
    }
    v
}
#[derive(Deserialize)]
struct Event {
    id: i64,
    event_type: String,
    url: String,
    pattern: String,
    action: String,
    reason: String,
    source: String,
    comment: Option<String>,
    created_by: String,
    created_at: String,
}
fn event_view(e: Event) -> Value {
    let mut v = json!({"id":e.id,"eventType":e.event_type,"url":e.url,"pattern":e.pattern,
        "action":e.action,"reason":e.reason,"source":e.source,"createdBy":e.created_by,"createdAt":e.created_at});
    if let Some(c) = e.comment {
        v["comment"] = json!(c);
    }
    v
}

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |body, status| {
        let mut r = super::api_cors_response(Response::from_json(&body)?.with_status(status), o)?;
        r.headers_mut().set("Cache-Control", "private, no-store")?;
        Ok(r)
    };
    if !super::request_origin_allowed(o, env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "POST, OPTIONS");
    }
    if req.method() != Method::Post {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::ozone_team::permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id,
        active: actor.status == "active",
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ManageReports,
        None,
        None,
    )
    .allowed
    {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 65536 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    if method == "syncSource" {
        let Some(source) = input["source"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 128)
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let Some(rules) = input["rules"].as_array().filter(|r| r.len() <= 1000) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let mut seen = std::collections::HashSet::new();
        let mut normalized = Vec::new();
        for rule in rules {
            let Some(pattern) = rule["pattern"].as_str() else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            let Some(url) = rule["url"].as_str().and_then(|v| normalize(v, pattern)) else {
                return reply(json!({"error":"InvalidUrl"}), 400);
            };
            let Some(action) = rule["action"]
                .as_str()
                .filter(|v| matches!(*v, "block" | "warn" | "whitelist"))
            else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            let Some(reason) = rule["reason"]
                .as_str()
                .filter(|v| matches!(*v, "csam" | "spam" | "phishing" | "none"))
            else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            if !seen.insert((url.clone(), pattern.to_string())) {
                return reply(json!({"error":"DuplicateRule"}), 400);
            }
            normalized.push(json!({"url":url,"pattern":pattern,"action":action,"reason":reason}));
        }
        let data = json!(normalized).to_string();
        let actor = &actor.atproto_did;
        let counts = db.prepare("WITH incoming AS (SELECT json_extract(value,'$.url') url,json_extract(value,'$.pattern') pattern,json_extract(value,'$.action') action,json_extract(value,'$.reason') reason FROM json_each(?1))
          SELECT (SELECT count(*) FROM incoming i WHERE NOT EXISTS(SELECT 1 FROM ozone_safelink_rules r WHERE r.url=i.url AND r.pattern=i.pattern)) added,
          (SELECT count(*) FROM incoming i JOIN ozone_safelink_rules r ON r.url=i.url AND r.pattern=i.pattern WHERE r.source=?2 AND (r.action<>i.action OR r.reason<>i.reason)) updated,
          (SELECT count(*) FROM ozone_safelink_rules r WHERE r.source=?2 AND NOT EXISTS(SELECT 1 FROM incoming i WHERE i.url=r.url AND i.pattern=r.pattern)) removed")
          .bind_refs([&D1Type::Text(&data),&D1Type::Text(source)])?;
        let audit = db.prepare("INSERT INTO ozone_safelink_events(event_type,url,pattern,action,reason,source,created_by)
          SELECT 'removeRule',r.url,r.pattern,r.action,r.reason,r.source,?3 FROM ozone_safelink_rules r WHERE r.source=?2
          AND NOT EXISTS(SELECT 1 FROM json_each(?1) i WHERE json_extract(i.value,'$.url')=r.url AND json_extract(i.value,'$.pattern')=r.pattern)")
          .bind_refs([&D1Type::Text(&data),&D1Type::Text(source),&D1Type::Text(actor)])?;
        let remove = db.prepare("DELETE FROM ozone_safelink_rules WHERE source=?2 AND NOT EXISTS
          (SELECT 1 FROM json_each(?1) i WHERE json_extract(i.value,'$.url')=ozone_safelink_rules.url AND json_extract(i.value,'$.pattern')=ozone_safelink_rules.pattern)")
          .bind_refs([&D1Type::Text(&data),&D1Type::Text(source)])?;
        let upsert = db.prepare("INSERT INTO ozone_safelink_rules(url,pattern,action,reason,source,created_by,updated_by)
          SELECT json_extract(value,'$.url'),json_extract(value,'$.pattern'),json_extract(value,'$.action'),json_extract(value,'$.reason'),?2,?3,?3 FROM json_each(?1) WHERE true
          ON CONFLICT(url,pattern) DO UPDATE SET action=excluded.action,reason=excluded.reason,updated_by=excluded.updated_by,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
          WHERE ozone_safelink_rules.source=excluded.source AND (ozone_safelink_rules.action<>excluded.action OR ozone_safelink_rules.reason<>excluded.reason)")
          .bind_refs([&D1Type::Text(&data),&D1Type::Text(source),&D1Type::Text(actor)])?;
        let results = db.batch(vec![counts, audit, remove, upsert]).await?;
        let c = results[0]
            .results::<Value>()?
            .into_iter()
            .next()
            .unwrap_or_else(|| json!({}));
        let events = ["added", "updated", "removed"]
            .iter()
            .map(|k| c[*k].as_i64().unwrap_or(0))
            .sum::<i64>();
        return reply(
            json!({"added":c["added"],"updated":c["updated"],"removed":c["removed"],"events":events}),
            200,
        );
    }
    if method == "queryEvents" {
        let limit = input.get("limit").map_or(Some(50), Value::as_i64);
        let cursor = input
            .get("cursor")
            .map_or(Some(0), |v| v.as_str()?.parse::<i64>().ok());
        let (Some(limit), Some(cursor)) = (limit, cursor) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        if !(1..=100).contains(&limit) || !(0..=i32::MAX as i64).contains(&cursor) {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let urls = match input.get("urls") {
            None => json!([]),
            Some(v)
                if v.as_array().is_some_and(|a| {
                    a.len() <= 100
                        && a.iter()
                            .all(|u| u.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 2048))
                }) =>
            {
                v.clone()
            }
            _ => return reply(json!({"error":"InvalidRequest"}), 400),
        };
        let pattern = input["patternType"].as_str().unwrap_or("");
        if !matches!(pattern, "" | "domain" | "url") {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let order = match input["sortDirection"].as_str().unwrap_or("desc") {
            "asc" => "ASC",
            "desc" => "DESC",
            _ => return reply(json!({"error":"InvalidRequest"}), 400),
        };
        let rows = db
            .prepare(&format!(
                "SELECT * FROM ozone_safelink_events
            WHERE (json_array_length(?1)=0 OR url IN (SELECT value FROM json_each(?1)))
            AND (?2='' OR pattern=?2) ORDER BY id {order} LIMIT ?3 OFFSET ?4"
            ))
            .bind_refs([
                &D1Type::Text(&urls.to_string()),
                &D1Type::Text(pattern),
                &D1Type::Integer((limit + 1) as i32),
                &D1Type::Integer(cursor as i32),
            ])?
            .all()
            .await?
            .results::<Event>()?;
        let more = rows.len() > limit as usize;
        let mut out = json!({"events":rows.into_iter().take(limit as usize).map(event_view).collect::<Vec<_>>()});
        if more {
            out["cursor"] = json!((cursor + limit).to_string());
        }
        return reply(out, 200);
    }
    if method == "queryRules" {
        let limit = input["limit"].as_i64().unwrap_or(50);
        let offset = input["cursor"]
            .as_str()
            .unwrap_or("0")
            .parse::<i64>()
            .unwrap_or(-1);
        if !(1..=100).contains(&limit) || !(0..=1000000).contains(&offset) {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let order = match input["sortDirection"].as_str().unwrap_or("desc") {
            "asc" => "ASC",
            "desc" => "DESC",
            _ => return reply(json!({"error":"InvalidRequest"}), 400),
        };
        let sql=format!("SELECT * FROM ozone_safelink_rules WHERE
          (NULLIF(?1,'') IS NULL OR url IN (SELECT value FROM json_each(?1))) AND
          (NULLIF(?2,'') IS NULL OR pattern=?2) AND (NULLIF(?3,'') IS NULL OR action IN (SELECT value FROM json_each(?3))) AND
          (NULLIF(?4,'') IS NULL OR reason=?4) AND (NULLIF(?5,'') IS NULL OR source=?5) AND (NULLIF(?6,'') IS NULL OR created_by=?6)
          ORDER BY created_at {order},url {order},pattern {order} LIMIT ?7 OFFSET ?8");
        let urls = input.get("urls").map(Value::to_string);
        let actions = input.get("actions").map(Value::to_string);
        let rows = db
            .prepare(&sql)
            .bind_refs([
                &D1Type::Text(urls.as_deref().unwrap_or("")),
                &D1Type::Text(input["patternType"].as_str().unwrap_or("")),
                &D1Type::Text(actions.as_deref().unwrap_or("")),
                &D1Type::Text(input["reason"].as_str().unwrap_or("")),
                &D1Type::Text(input["source"].as_str().unwrap_or("")),
                &D1Type::Text(input["createdBy"].as_str().unwrap_or("")),
                &D1Type::Integer((limit + 1) as i32),
                &D1Type::Integer(offset as i32),
            ])?
            .all()
            .await?
            .results::<Rule>()?;
        let more = rows.len() > limit as usize;
        let mut result = json!({"rules":rows.into_iter().take(limit as usize).map(rule_view).collect::<Vec<_>>()});
        if more {
            result["cursor"] = json!((offset + limit).to_string());
        }
        return reply(result, 200);
    }
    let Some(pattern) = input["pattern"].as_str() else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let Some(url) = input["url"].as_str().and_then(|u| normalize(u, pattern)) else {
        return reply(json!({"error":"InvalidUrl"}), 400);
    };
    let source = input["source"].as_str().unwrap_or("ozone/default");
    if source.is_empty()
        || source.len() > 128
        || input
            .get("comment")
            .is_some_and(|v| v.as_str().is_none_or(|s| s.len() > 4096))
    {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let existing = db
        .prepare("SELECT * FROM ozone_safelink_rules WHERE url=?1 AND pattern=?2")
        .bind_refs([&D1Type::Text(&url), &D1Type::Text(pattern)])?
        .first::<Rule>(None)
        .await?;
    if method == "addRule" && existing.is_some() {
        return reply(json!({"error":"RuleAlreadyExists"}), 400);
    }
    if method != "addRule" {
        let Some(rule) = existing else {
            return reply(json!({"error":"RuleNotFound"}), 400);
        };
        if rule.source != source {
            return reply(json!({"error":"RuleSourceConflict"}), 400);
        }
    }
    let actor_did = &actor.atproto_did;
    let comment = input["comment"].as_str().unwrap_or("");
    let mut statements = Vec::new();
    if method == "removeRule" {
        statements.push(db.prepare("INSERT INTO ozone_safelink_events(event_type,url,pattern,action,reason,source,comment,created_by)
            SELECT 'removeRule',url,pattern,action,reason,source,NULLIF(?4,''),?3 FROM ozone_safelink_rules WHERE url=?1 AND pattern=?2 AND source=?5 RETURNING url")
            .bind_refs([&D1Type::Text(&url),&D1Type::Text(pattern),&D1Type::Text(actor_did),&D1Type::Text(comment),&D1Type::Text(source)])?);
        statements.push(
            db.prepare(
                "DELETE FROM ozone_safelink_rules WHERE url=?1 AND pattern=?2 AND source=?3",
            )
            .bind_refs([
                &D1Type::Text(&url),
                &D1Type::Text(pattern),
                &D1Type::Text(source),
            ])?,
        );
    } else {
        let Some(action) = input["action"]
            .as_str()
            .filter(|s| matches!(*s, "block" | "warn" | "whitelist"))
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let Some(reason) = input["reason"]
            .as_str()
            .filter(|s| matches!(*s, "csam" | "spam" | "phishing" | "none"))
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let sql = if method == "addRule" {
            "INSERT OR IGNORE INTO ozone_safelink_rules(url,pattern,action,reason,source,comment,created_by,updated_by) VALUES(?1,?2,?3,?4,?5,NULLIF(?6,''),?7,?7) RETURNING url"
        } else {
            "UPDATE ozone_safelink_rules SET action=?3,reason=?4,comment=NULLIF(?6,''),updated_by=?7,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE url=?1 AND pattern=?2 AND source=?5 RETURNING url"
        };
        statements.push(db.prepare(sql).bind_refs([
            &D1Type::Text(&url),
            &D1Type::Text(pattern),
            &D1Type::Text(action),
            &D1Type::Text(reason),
            &D1Type::Text(source),
            &D1Type::Text(comment),
            &D1Type::Text(actor_did),
        ])?);
    }
    statements.push(db.prepare("SELECT * FROM ozone_safelink_events WHERE url=?1 AND pattern=?2 ORDER BY id DESC LIMIT 1")
        .bind_refs([&D1Type::Text(&url),&D1Type::Text(pattern)])?);
    let results = db.batch(statements).await?;
    if results[0].results::<Value>()?.is_empty() {
        return reply(
            json!({"error":if method=="addRule" {"RuleAlreadyExists"} else {"RuleNotFound"}}),
            400,
        );
    }
    let events = results
        .last()
        .ok_or_else(|| worker::Error::RustError("Missing event".into()))?
        .results::<Event>()?;
    match events.into_iter().next() {
        Some(event) => reply(event_view(event), 200),
        None => reply(json!({"error":"RuleNotFound"}), 400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_domains_and_urls() {
        assert_eq!(
            normalize("Example.COM", "domain").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            normalize("https://example.com/a", "url").as_deref(),
            Some("https://example.com/a")
        );
        for s in [
            "example.com/path",
            "user@example.com",
            "127.0.0.1",
            "localhost",
        ] {
            assert!(normalize(s, "domain").is_none());
        }
    }
}

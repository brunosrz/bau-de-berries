//! Signed labels issued by the platform's labeler identity.
use super::{authenticated_user, authorize_user, csrf_is_valid};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

const SOURCE: &str = "did:web:api.baudeberries.com";

pub(super) fn key(env: &Env) -> Result<k256::ecdsa::SigningKey> {
    super::atproto_repository_signing_key(env, "did:web:api.baudeberries.com#atproto_label")
}

pub(super) fn signed_label(
    env: &Env,
    uri: &str,
    val: &str,
    neg: bool,
    timestamp: &str,
) -> Result<Value> {
    let mut label = json!({"ver":1,"src":SOURCE,"uri":uri,"val":val,"cts":timestamp});
    if neg {
        label["neg"] = json!(true);
    }
    let ipld = crate::atproto_data::json_to_ipld(&label)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let bytes =
        serde_ipld_dagcbor::to_vec(&ipld).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let signature = crate::atproto_crypto::sign_commit(&key(env)?, &bytes);
    label["sig"] = json!({"$bytes":STANDARD.encode(signature)});
    Ok(label)
}

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

pub(super) fn valid_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && (matches!(
            value,
            "!warn" | "!hide" | "!takedown" | "!suspend" | "!no-unauthenticated"
        ) || (!value.starts_with('-')
            && !value.ends_with('-')
            && value.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')))
}

pub(super) async fn issue(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return error("AuthenticationRequired", 401);
    };
    if !authorize_user(
        &user,
        crate::authorization::Action::ManageReports,
        None,
        None,
    ) || !csrf_is_valid(&request, &user)?
    {
        return error("Forbidden", 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return error("PayloadTooLarge", 413);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let (Some(uri), Some(val)) = (
        input["uri"].as_str(),
        input["val"].as_str().filter(|v| valid_value(v)),
    ) else {
        return error("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    let exists: Option<i64> = if uri.starts_with("did:") {
        db.prepare("SELECT 1 AS found FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
            .bind_refs([&D1Type::Text(uri)])?
            .first(Some("found"))
            .await?
    } else {
        let Ok(parsed) = crate::atproto_data::parse_at_uri(uri) else {
            return error("InvalidRequest", 400);
        };
        db.prepare("SELECT 1 AS found FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE a.status='active' AND a.atproto_did=?1 AND r.collection=?2 AND r.rkey=?3")
            .bind_refs([&D1Type::Text(&parsed.authority),&D1Type::Text(&parsed.collection),&D1Type::Text(&parsed.rkey)])?.first(Some("found")).await?
    };
    if exists.is_none() {
        return error("SubjectNotFound", 400);
    }
    let neg = input["neg"].as_bool().unwrap_or(false);
    let timestamp: String = db
        .prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now') AS ts")
        .first::<String>(Some("ts"))
        .await?
        .ok_or_else(|| worker::Error::RustError("Missing timestamp".into()))?;
    let label = signed_label(env, uri, val, neg, &timestamp)?;
    let encoded =
        serde_json::to_string(&label).map_err(|e| worker::Error::RustError(e.to_string()))?;
    db.prepare(
        "INSERT INTO atproto_label_events(uri,val,label_json,created_at) VALUES (?1,?2,?3,?4)",
    )
    .bind_refs([
        &D1Type::Text(uri),
        &D1Type::Text(val),
        &D1Type::Text(&encoded),
        &D1Type::Text(&timestamp),
    ])?
    .run()
    .await?;
    super::api_cors_response(Response::from_json(&label)?, origin.as_deref())
}

#[derive(Deserialize)]
struct Row {
    seq: i64,
    label_json: String,
}

pub(super) async fn query(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let pairs: Vec<_> = request.url()?.query_pairs().into_owned().collect();
    let params: BTreeMap<_, _> = pairs.iter().cloned().collect();
    let patterns: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "uriPatterns")
        .map(|(_, v)| v)
        .collect();
    let sources: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "sources")
        .map(|(_, v)| v)
        .collect();
    if patterns.is_empty()
        || patterns.len() > 100
        || sources.len() > 100
        || patterns.iter().any(|v| v.len() > 2048)
    {
        return error("InvalidRequest", 400);
    }
    let Some(limit) = params
        .get("limit")
        .map_or(Some(50), |v| v.parse::<i32>().ok())
        .filter(|n| (1..=250).contains(n))
    else {
        return error("InvalidRequest", 400);
    };
    let cursor = match params.get("cursor") {
        Some(v) => match v.parse::<i64>() {
            Ok(n) if n >= 0 => n,
            _ => return error("InvalidRequest", 400),
        },
        None => 0,
    };
    let patterns =
        serde_json::to_string(&patterns).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let sources =
        serde_json::to_string(&sources).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let rows=env.d1("DB")?.prepare("SELECT e.seq,e.label_json FROM atproto_label_events e
      WHERE e.seq>CAST(?1 AS INTEGER) AND NOT EXISTS (SELECT 1 FROM atproto_label_events n WHERE n.uri=e.uri AND n.val=e.val AND n.seq>e.seq)
      AND (json_array_length(?3)=0 OR ?4 IN (SELECT value FROM json_each(?3)))
      AND EXISTS (SELECT 1 FROM json_each(?2) p WHERE e.uri=p.value OR (substr(p.value,-1)='*' AND substr(e.uri,1,length(p.value)-1)=substr(p.value,1,length(p.value)-1)))
      ORDER BY e.seq LIMIT ?5")
      .bind_refs([&D1Type::Text(&cursor.to_string()),&D1Type::Text(&patterns),&D1Type::Text(&sources),&D1Type::Text(SOURCE),&D1Type::Integer(limit+1)])?
      .all().await?.results::<Row>()?;
    let more = rows.len() > limit as usize;
    let next = if more {
        Some(rows[limit as usize - 1].seq.to_string())
    } else {
        None
    };
    let labels: Vec<_> = rows
        .into_iter()
        .take(limit as usize)
        .map(|r| serde_json::from_str::<Value>(&r.label_json))
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    super::api_cors_response(
        Response::from_json(&json!({"labels":labels,"cursor":next}))?,
        origin.as_deref(),
    )
}

/// Attach active labels to AppView post and profile views in a single database query.
pub(super) async fn hydrate(env: &Env, output: &mut Value, accepted: Option<&str>) -> Result<()> {
    if accepted.is_some_and(|header| {
        !header
            .split(',')
            .any(|part| part.trim().split(';').next() == Some(SOURCE))
    }) {
        return Ok(());
    }
    fn subjects(value: &Value, ids: &mut std::collections::BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                if map.contains_key("record") && map.contains_key("author") {
                    if let Some(uri) = map.get("uri").and_then(Value::as_str) {
                        ids.insert(uri.into());
                    }
                }
                if map.contains_key("handle") {
                    if let Some(did) = map.get("did").and_then(Value::as_str) {
                        ids.insert(did.into());
                    }
                }
                for (key, child) in map {
                    if key != "record" {
                        subjects(child, ids);
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    subjects(item, ids);
                }
            }
            _ => (),
        }
    }
    fn attach(value: &mut Value, labels: &BTreeMap<String, Vec<Value>>) {
        match value {
            Value::Object(map) => {
                let subject = if map.contains_key("record") && map.contains_key("author") {
                    map.get("uri").and_then(Value::as_str)
                } else if map.contains_key("handle") {
                    map.get("did").and_then(Value::as_str)
                } else {
                    None
                };
                let found = subject.and_then(|id| labels.get(id)).cloned();
                for (key, child) in map.iter_mut() {
                    if key != "record" && key != "labels" {
                        attach(child, labels);
                    }
                }
                if let Some(found) = found {
                    map.insert("labels".into(), json!(found));
                }
            }
            Value::Array(items) => {
                for item in items {
                    attach(item, labels);
                }
            }
            _ => (),
        }
    }
    let mut ids = std::collections::BTreeSet::new();
    subjects(output, &mut ids);
    if ids.is_empty() {
        return Ok(());
    }
    let ids = serde_json::to_string(&ids).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let rows=env.d1("DB")?.prepare("SELECT e.uri,e.label_json FROM atproto_label_events e WHERE e.uri IN (SELECT value FROM json_each(?1)) AND NOT EXISTS (SELECT 1 FROM atproto_label_events n WHERE n.uri=e.uri AND n.val=e.val AND n.seq>e.seq) AND COALESCE(json_extract(e.label_json,'$.neg'),0)=0 ORDER BY e.seq")
        .bind_refs([&D1Type::Text(&ids)])?.all().await?;
    #[derive(Deserialize)]
    struct Label {
        uri: String,
        label_json: String,
    }
    let mut labels: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for row in rows.results::<Label>()? {
        let mut value: Value = serde_json::from_str(&row.label_json)
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        if let Some(map) = value.as_object_mut() {
            map.remove("sig");
            map.remove("ver");
        }
        labels.entry(row.uri).or_default().push(value);
    }
    attach(output, &labels);
    Ok(())
}

/// Historical labeler feed, ordered by the durable label sequence.
pub(super) async fn fetch_labels(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let p: BTreeMap<_, _> = request.url()?.query_pairs().into_owned().collect();
    let Some(limit) = p
        .get("limit")
        .map_or(Some(50), |v| v.parse::<i32>().ok())
        .filter(|v| (1..=250).contains(v))
    else {
        return error("InvalidRequest", 400);
    };
    let Some(since) = p
        .get("since")
        .map_or(Some(0), |v| v.parse::<i64>().ok())
        .filter(|v| *v >= 0)
    else {
        return error("InvalidRequest", 400);
    };
    let rows = env.d1("DB")?.prepare("SELECT seq,label_json FROM atproto_label_events WHERE seq>CAST(?1 AS INTEGER) ORDER BY seq LIMIT ?2")
        .bind_refs([&D1Type::Text(&since.to_string()),&D1Type::Integer(limit)])?.all().await?.results::<Row>()?;
    let labels = rows
        .into_iter()
        .map(|r| serde_json::from_str::<Value>(&r.label_json))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    super::api_cors_response(
        Response::from_json(&json!({"labels":labels}))?,
        origin.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::valid_value;

    #[test]
    fn label_values_enforce_reserved_and_custom_formats() {
        for value in [
            "!warn",
            "!hide",
            "!takedown",
            "!suspend",
            "!no-unauthenticated",
            "adult-content",
        ] {
            assert!(valid_value(value), "{value}");
        }
        for value in [
            "",
            "!unknown",
            "Uppercase",
            "-prefix",
            "suffix-",
            "with space",
            "á",
        ] {
            assert!(!valid_value(value), "{value}");
        }
        assert!(!valid_value(&"a".repeat(129)));
        assert!(valid_value(&"a".repeat(128)));
    }
}

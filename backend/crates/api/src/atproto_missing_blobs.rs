//! Inventory of missing repository blobs for an authenticated migration.
use super::{atproto_session_from_token, bearer_token};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::json;
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

#[derive(Deserialize)]
struct Missing {
    collection: String,
    rkey: String,
    cid: String,
}

pub(super) async fn handle(request: Request, env: &Env) -> Result<Response> {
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
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" {
        return error("AccountTakedown", 403);
    }
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    let Some(limit) = params
        .get("limit")
        .map_or(Some(500), |v| v.parse::<i32>().ok())
        .filter(|n| (1..=1000).contains(n))
    else {
        return error("InvalidRequest", 400);
    };
    let cursor = params.get("cursor").map_or("", String::as_str);
    let decoded: Option<(String, String, String)> = if cursor.is_empty() {
        Some((String::new(), String::new(), String::new()))
    } else if cursor.len() <= 2048 {
        URL_SAFE_NO_PAD
            .decode(cursor)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    } else {
        None
    };
    let Some((collection, rkey, cid)) = decoded else {
        return error("InvalidRequest", 400);
    };
    // Read actual record references, including references from partially imported repositories.
    let rows = env.d1("DB")?.prepare(r#"SELECT DISTINCT r.collection,r.rkey,json_extract(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$.ref."$link"') AS cid
      FROM atproto_repo_records r, json_tree(r.value_json) j
      WHERE r.account_id=?1 AND j.type='object' AND json_extract(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$."$type"')='blob'
      AND json_type(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$.ref."$link"')='text'
      AND NOT EXISTS (SELECT 1 FROM atproto_blobs b WHERE b.account_id=r.account_id AND b.cid=json_extract(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$.ref."$link"'))
      AND (?2='' OR (r.collection,r.rkey,json_extract(CASE WHEN j.type='object' THEN j.value ELSE '{}' END,'$.ref."$link"'))>(?2,?3,?4))
      ORDER BY r.collection,r.rkey,cid LIMIT ?5"#)
      .bind_refs([&D1Type::Text(&actor.account_id),&D1Type::Text(&collection),&D1Type::Text(&rkey),&D1Type::Text(&cid),&D1Type::Integer(limit+1)])?
      .all().await?.results::<Missing>()?;
    let next = if rows.len() > limit as usize {
        let row = &rows[limit as usize - 1];
        Some(
            URL_SAFE_NO_PAD.encode(
                serde_json::to_vec(&(&row.collection, &row.rkey, &row.cid))
                    .map_err(|e| worker::Error::RustError(e.to_string()))?,
            ),
        )
    } else {
        None
    };
    let blobs: Vec<_> = rows.into_iter().take(limit as usize).map(|r| json!({
        "cid":r.cid,"recordUri":format!("at://{}/{}/{}",actor.atproto_did,r.collection,r.rkey)
    })).collect();
    super::api_cors_response(
        Response::from_json(&json!({"blobs":blobs,"cursor":next}))?,
        origin.as_deref(),
    )
}

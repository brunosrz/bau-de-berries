//! Content-addressed repository blobs backed by the shared object bucket.
use super::{atproto_session_from_token, bearer_token};
use cid::{Cid, multihash::Multihash};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use worker::{D1Type, Env, Method, Request, Response, Result};

const MAX_BLOB: usize = 50 * 1024 * 1024;

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

fn mime_matches(bytes: &[u8], mime: &str) -> bool {
    if let Some(format) = crate::social_media::detect_image_format(bytes) {
        return format.content_type == mime;
    }
    bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && matches!(mime, "video/mp4" | "audio/mp4")
}

fn blob_cid(bytes: &[u8]) -> Option<Cid> {
    Some(Cid::new_v1(
        0x55,
        Multihash::<64>::wrap(0x12, &Sha256::digest(bytes)).ok()?,
    ))
}

pub(super) fn references(value: &Value) -> Option<Vec<(String, String, i32)>> {
    fn walk(value: &Value, out: &mut Vec<(String, String, i32)>, depth: usize) -> Option<()> {
        if depth > 64 {
            return None;
        }
        if value["$type"] == "blob" {
            let cid = value["ref"]["$link"].as_str()?.parse::<Cid>().ok()?;
            let mime = value["mimeType"].as_str()?;
            let size = i32::try_from(value["size"].as_u64()?).ok()?;
            if cid.codec() != 0x55 || size <= 0 || size as usize > MAX_BLOB || mime.len() > 100 {
                return None;
            }
            out.push((cid.to_string(), mime.to_owned(), size));
        } else if let Some(map) = value.as_object() {
            for v in map.values() {
                walk(v, out, depth + 1)?;
            }
        } else if let Some(array) = value.as_array() {
            for v in array {
                walk(v, out, depth + 1)?;
            }
        }
        Some(())
    }
    let mut out = Vec::new();
    walk(value, &mut out, 0)?;
    out.sort();
    out.dedup();
    Some(out)
}

pub(super) async fn upload(request: Request, env: &Env) -> Result<Response> {
    if request.method() != Method::Post {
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
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    if request
        .headers()
        .get("Content-Length")?
        .and_then(|v| v.parse::<usize>().ok())
        .is_some_and(|n| n > MAX_BLOB)
    {
        return error("PayloadTooLarge", 413);
    }
    let mime = request
        .headers()
        .get("Content-Type")?
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if token.starts_with("bdbat_") {
        let hash = super::hash_token(&token);
        let grant = env.d1("DB")?.prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(super::unix_timestamp() as i32)])?
            .first::<super::atproto_oauth_worker::ResourceGrant>(None).await?;
        if !grant.is_some_and(|g| crate::atproto_oauth::permits_blob(&g.scope, &mime)) {
            return error("InsufficientScope", 403);
        }
    }
    upload_for_account(request, env, &actor.account_id, &mime).await
}

/// Binary transport shared by authenticated site uploads and repository uploads.
pub(super) async fn upload_for_account(
    mut request: Request,
    env: &Env,
    account_id: &str,
    mime: &str,
) -> Result<Response> {
    let bytes = request.bytes().await?;
    if bytes.is_empty() || bytes.len() > MAX_BLOB || !mime_matches(&bytes, mime) {
        return error("InvalidBlob", 400);
    }
    let blob = store(env, account_id, bytes, mime).await?;
    Response::from_json(&json!({"blob":blob}))
}

pub(super) async fn store(env: &Env, account: &str, bytes: Vec<u8>, mime: &str) -> Result<Value> {
    let Some(cid) = blob_cid(&bytes) else {
        return Err(worker::Error::RustError("Invalid blob CID".into()));
    };
    let cid = cid.to_string();
    let size = bytes.len() as i32;
    let key = format!("atproto-blobs/{}/{}", account, cid);
    let digest = Sha256::digest(&bytes).to_vec();
    env.bucket("OBJECTS")?
        .put(&key, bytes)
        .http_metadata(worker::HttpMetadata {
            content_type: Some(mime.to_owned()),
            cache_control: Some("private, no-store".into()),
            ..Default::default()
        })
        .sha256(digest)
        .execute()
        .await?;
    env.d1("DB")?.prepare("INSERT INTO atproto_blobs (account_id,cid,mime_type,size,object_key) VALUES (?1,?2,?3,?4,?5) ON CONFLICT(account_id,cid) DO NOTHING")
        .bind_refs([&D1Type::Text(account),&D1Type::Text(&cid),&D1Type::Text(mime),&D1Type::Integer(size),&D1Type::Text(&key)])?.run().await?;
    Ok(json!({"$type":"blob","ref":{"$link":cid},"mimeType":mime,"size":size}))
}

pub(super) async fn get(request: Request, env: &Env, list: bool) -> Result<Response> {
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    let Some(did) = params
        .get("did")
        .filter(|v| v.starts_with("did:") && v.len() <= 2048)
    else {
        return error("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    if list {
        let Some(limit) = params
            .get("limit")
            .map_or(Some(500), |v| v.parse::<i32>().ok())
            .filter(|v| (1..=1000).contains(v))
        else {
            return error("InvalidRequest", 400);
        };
        let cursor = params.get("cursor").map_or("", String::as_str);
        let since = params.get("since").map_or("", String::as_str);
        if !since.is_empty() && !crate::atproto_repo::valid_tid(since) {
            return error("InvalidRequest", 400);
        }
        #[derive(Deserialize)]
        struct Row {
            cid: String,
        }
        let rows = db.prepare("SELECT DISTINCT b.cid FROM atproto_blobs b JOIN forum_accounts a ON a.id=b.account_id JOIN atproto_record_blobs r ON r.account_id=b.account_id AND r.cid=b.cid WHERE a.atproto_did=?1 AND a.status='active' AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE s.subject_key=a.atproto_did || '#' || b.cid AND s.takedown=1) AND b.cid>?2 AND (?3='' OR r.rev>?3) ORDER BY b.cid LIMIT ?4")
            .bind_refs([&D1Type::Text(did),&D1Type::Text(cursor),&D1Type::Text(since),&D1Type::Integer(limit+1)])?.all().await?.results::<Row>()?;
        let more = rows.len() > limit as usize;
        let cids: Vec<_> = rows
            .into_iter()
            .take(limit as usize)
            .map(|r| r.cid)
            .collect();
        let next = if more { cids.last().cloned() } else { None };
        return Response::from_json(&json!({"cids":cids,"cursor":next}));
    }
    let Some(cid) = params
        .get("cid")
        .and_then(|v| v.parse::<Cid>().ok())
        .filter(|c| c.codec() == 0x55)
    else {
        return error("InvalidRequest", 400);
    };
    #[derive(Deserialize)]
    struct Blob {
        object_key: String,
        mime_type: String,
    }
    let row = db.prepare("SELECT b.object_key,b.mime_type FROM atproto_blobs b JOIN forum_accounts a ON a.id=b.account_id WHERE a.atproto_did=?1 AND a.status='active' AND b.cid=?2 AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE s.subject_key=a.atproto_did || '#' || b.cid AND s.takedown=1) AND EXISTS(SELECT 1 FROM atproto_record_blobs r WHERE r.account_id=b.account_id AND r.cid=b.cid)")
        .bind_refs([&D1Type::Text(did),&D1Type::Text(&cid.to_string())])?.first::<Blob>(None).await?;
    let Some(row) = row else {
        return error("BlobNotFound", 404);
    };
    let Some(object) = env
        .bucket("OBJECTS")?
        .get(&row.object_key)
        .execute()
        .await?
    else {
        return error("BlobNotFound", 404);
    };
    let Some(body) = object.body() else {
        return error("BlobNotFound", 404);
    };
    let mut response = Response::from_body(body.response_body()?)?;
    response.headers_mut().set("Content-Type", &row.mime_type)?;
    response
        .headers_mut()
        .set("X-Content-Type-Options", "nosniff")?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

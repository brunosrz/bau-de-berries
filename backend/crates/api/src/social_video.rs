//! Video jobs use Cloudflare Stream for encoding and the shared R2 bucket for
//! content-addressed AT Protocol blobs. Provider credentials stay on the Worker.
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

const MAX_INPUT: usize = 20 * 1024 * 1024;
const MAX_OUTPUT: usize = 50 * 1024 * 1024;
const DAILY_BYTES: i64 = 200 * 1024 * 1024;
const DAILY_JOBS: i64 = 10;
const AUDIENCE: &str = "did:web:api.baudeberries.com#video";
#[path = "social_video_uploads.rs"]
mod uploads;
pub(super) use uploads::handle as multipart;

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

struct StreamConfig {
    account: String,
    token: String,
}
impl StreamConfig {
    fn load(env: &Env) -> Option<Self> {
        let account = env.secret("ATPROTO_STREAM_ACCOUNT_ID").ok()?.to_string();
        let token = env.secret("ATPROTO_STREAM_API_TOKEN").ok()?.to_string();
        if account.len() != 32
            || !account.bytes().all(|b| b.is_ascii_hexdigit())
            || token.trim().is_empty()
        {
            return None;
        }
        Some(Self { account, token })
    }
    async fn call(&self, path: &str, method: Method, body: Option<Value>) -> Option<Value> {
        let headers = worker::Headers::new();
        headers
            .set("Authorization", &format!("Bearer {}", self.token))
            .ok()?;
        headers.set("Content-Type", "application/json").ok()?;
        let mut init = worker::RequestInit::new();
        init.with_method(method)
            .with_headers(headers)
            .with_redirect(worker::RequestRedirect::Manual);
        if let Some(body) = body {
            init.with_body(Some(wasm_bindgen::JsValue::from_str(&body.to_string())));
        }
        let url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{}/stream/{path}",
            self.account
        );
        let req = Request::new_with_init(&url, &init).ok()?;
        let mut res = worker::Fetch::Request(req).send().await.ok()?;
        if res.status_code() != 200 && res.status_code() != 201 {
            return None;
        }
        let bytes = read_response(&mut res, 64 * 1024).await?;
        let value: Value = serde_json::from_slice(&bytes).ok()?;
        (value["success"] == true).then(|| value["result"].clone())
    }
}

async fn read_response(res: &mut Response, max: usize) -> Option<Vec<u8>> {
    if res
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<usize>().ok())
        .is_some_and(|n| n > max)
    {
        return None;
    }
    let mut stream = res.stream().ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.ok()?;
        if chunk.len() > max.saturating_sub(bytes.len()) {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

fn uid(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn upload_url(value: &str) -> bool {
    let Ok(url) = url::Url::parse(value) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str() == Some("upload.videodelivery.net")
}

fn download_url(value: &str, id: &str, token: &str) -> Option<String> {
    let mut url = url::Url::parse(value).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https"
        || !host.starts_with("customer-")
        || !host.ends_with(".cloudflarestream.com")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.path() != format!("/{id}/downloads/default.mp4")
        || url.query().is_some()
        || token.is_empty()
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        return None;
    }
    url.set_path(&format!("/{token}/downloads/default.mp4"));
    Some(url.to_string())
}

async fn authenticate(
    request: &Request,
    env: &Env,
    method: &str,
) -> Result<Option<(String, String)>> {
    let Some(token) = super::bearer_token(request)? else {
        return Ok(None);
    };
    let Some(issuer) = crate::atproto_service_auth::untrusted_issuer(&token) else {
        return Ok(None);
    };
    // Check local ownership before deriving a key for an untrusted issuer.
    #[derive(Deserialize)]
    struct Account {
        id: String,
    }
    let account = env
        .d1("DB")?
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1 AND status='active'")
        .bind_refs([&D1Type::Text(&issuer)])?
        .first::<Account>(None)
        .await?;
    let Some(account) = account else {
        return Ok(None);
    };
    let key = super::atproto_repository_signing_key(env, &issuer)?;
    if crate::atproto_service_auth::verify(
        &token,
        AUDIENCE,
        &format!("app.bsky.video.{method}"),
        super::unix_timestamp(),
        key.verifying_key().to_encoded_point(true).as_bytes(),
    )
    .is_none()
    {
        return Ok(None);
    }
    Ok(Some((account.id, issuer)))
}

#[derive(Deserialize)]
struct Usage {
    bytes: i64,
    jobs: i64,
}

async fn usage(env: &Env, account: &str) -> Result<Usage> {
    env.d1("DB")?.prepare("SELECT COALESCE(SUM(input_size),0) AS bytes, COUNT(*) AS jobs FROM atproto_video_jobs WHERE account_id=?1 AND created_at>=datetime('now','start of day')")
        .bind_refs([&D1Type::Text(account)])?.first::<Usage>(None).await?
        .ok_or_else(|| worker::Error::RustError("Missing video usage".into()))
}

fn job(id: &str, did: &str, state: &str, blob: Option<Value>) -> Value {
    let mut result = json!({"jobId":id,"did":did,"state":state});
    if let Some(blob) = blob {
        result["blob"] = blob;
    }
    if state == "JOB_STATE_FAILED" {
        result["error"] = json!("VideoProcessingFailed");
    }
    result
}

async fn upload(
    mut request: Request,
    env: &Env,
    account: &str,
    did: &str,
    config: &StreamConfig,
) -> Result<Response> {
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    if params.get("did").is_some_and(|v| v != did) {
        return error("InvalidRequest", 400);
    }
    if request
        .headers()
        .get("Content-Type")?
        .unwrap_or_default()
        .split(';')
        .next()
        != Some("video/mp4")
    {
        return error("InvalidRequest", 400);
    }
    if request
        .headers()
        .get("Content-Length")?
        .and_then(|v| v.parse::<usize>().ok())
        .is_some_and(|n| n > MAX_INPUT)
    {
        return error("PayloadTooLarge", 413);
    }
    let mut bytes = Vec::new();
    let mut stream = request.stream()?;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        if chunk.len() > MAX_INPUT.saturating_sub(bytes.len()) {
            return error("PayloadTooLarge", 413);
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.len() < 12 || &bytes[4..8] != b"ftyp" {
        return error("InvalidRequest", 400);
    }
    upload_bytes(env, account, did, config, bytes, None).await
}

async fn upload_bytes(
    env: &Env,
    account: &str,
    did: &str,
    config: &StreamConfig,
    mut bytes: Vec<u8>,
    reservation: Option<&str>,
) -> Result<Response> {
    let id = reservation
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let size = bytes.len() as i64;
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Inserted {
        id: String,
    }
    // One statement reserves quota even when multiple uploads arrive concurrently.
    let inserted = if reservation.is_some() {
        db.prepare("SELECT id FROM atproto_video_jobs WHERE id=?1 AND account_id=?2 AND did=?3 AND input_size=?4 AND state='created'")
            .bind_refs([&D1Type::Text(&id), &D1Type::Text(account), &D1Type::Text(did), &D1Type::Integer(size as i32)])?
            .first::<Inserted>(None).await?
    } else {
        db.prepare("INSERT INTO atproto_video_jobs(id,account_id,did,state,input_size) SELECT ?1,?2,?3,'created',?4 WHERE (SELECT COUNT(*) FROM atproto_video_jobs WHERE account_id=?2 AND created_at>=datetime('now','start of day'))<?5 AND (SELECT COALESCE(SUM(input_size),0) FROM atproto_video_jobs WHERE account_id=?2 AND created_at>=datetime('now','start of day'))+?4<=?6 RETURNING id")
        .bind_refs([&D1Type::Text(&id),&D1Type::Text(account),&D1Type::Text(did),&D1Type::Integer(size as i32),&D1Type::Integer(DAILY_JOBS as i32),&D1Type::Integer(DAILY_BYTES as i32)])?
        .first::<Inserted>(None).await?
    };
    let Some(inserted) = inserted else {
        return error("RateLimitExceeded", 429);
    };
    let created = config
        .call(
            "direct_upload",
            Method::Post,
            Some(json!({"maxDurationSeconds":180,"requireSignedURLs":true})),
        )
        .await;
    let Some(created) = created else {
        fail(env, &id).await?;
        return error("VideoServiceUnavailable", 503);
    };
    let provider_id = created["uid"].as_str().unwrap_or("");
    let url = created["uploadURL"].as_str().unwrap_or("");
    if !uid(provider_id) || !upload_url(url) {
        fail(env, &id).await?;
        return error("VideoServiceUnavailable", 503);
    }
    db.prepare("UPDATE atproto_video_jobs SET provider_uid=?2 WHERE id=?1")
        .bind_refs([&D1Type::Text(&id), &D1Type::Text(provider_id)])?
        .run()
        .await?;
    let boundary = format!("bau-{}", uuid::Uuid::new_v4());
    let mut multipart = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"video.mp4\"\r\nContent-Type: video/mp4\r\n\r\n").into_bytes();
    multipart.append(&mut bytes);
    multipart.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let headers = worker::Headers::new();
    headers.set(
        "Content-Type",
        &format!("multipart/form-data; boundary={boundary}"),
    )?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(worker::RequestRedirect::Manual)
        .with_body(Some(js_sys::Uint8Array::from(multipart.as_slice()).into()));
    let req = Request::new_with_init(url, &init)?;
    let sent = worker::Fetch::Request(req)
        .send()
        .await
        .ok()
        .is_some_and(|r| (200..300).contains(&r.status_code()));
    if !sent {
        fail(env, &id).await?;
        return error("VideoServiceUnavailable", 503);
    }
    db.prepare(
        "UPDATE atproto_video_jobs SET state='processing',updated_at=CURRENT_TIMESTAMP WHERE id=?1",
    )
    .bind_refs([&D1Type::Text(&id)])?
    .run()
    .await?;
    Response::from_json(&json!({"jobStatus":job(&inserted.id,did,"JOB_STATE_ENCODING",None)}))
}

async fn fail(env: &Env, id: &str) -> Result<()> {
    env.d1("DB")?.prepare("UPDATE atproto_video_jobs SET state='failed',lease_until=0,updated_at=CURRENT_TIMESTAMP WHERE id=?1")
        .bind_refs([&D1Type::Text(id)])?.run().await?;
    Ok(())
}

/// Recover abandoned jobs and remove temporary provider assets even if the
/// client stops polling. Process one job per scheduled invocation.
pub(super) async fn maintain(env: &Env) -> Result<()> {
    uploads::maintain(env).await?;
    let Some(config) = StreamConfig::load(env) else {
        return Ok(());
    };
    let db = env.d1("DB")?;
    db.prepare("UPDATE atproto_video_jobs SET state='failed',lease_until=0 WHERE state IN ('created','processing') AND created_at<datetime('now','-24 hours') AND lease_until<unixepoch()")
        .run().await?;
    let row = db.prepare("SELECT id,did,account_id,provider_uid,state,blob_json FROM atproto_video_jobs WHERE provider_uid IS NOT NULL AND state IN ('processing','completed','failed') AND lease_until<unixepoch() ORDER BY updated_at,id LIMIT 1")
        .first::<JobRow>(None).await?;
    if let Some(row) = row {
        advance(env, &config, &row).await?;
        db.prepare("UPDATE atproto_video_jobs SET updated_at=CURRENT_TIMESTAMP WHERE id=?1")
            .bind_refs([&D1Type::Text(&row.id)])?
            .run()
            .await?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct JobRow {
    id: String,
    did: String,
    account_id: String,
    provider_uid: Option<String>,
    state: String,
    blob_json: Option<String>,
}

async fn cleanup(env: &Env, config: &StreamConfig, id: &str, provider: &str) -> Result<()> {
    if uid(provider) && config.call(provider, Method::Delete, None).await.is_some() {
        env.d1("DB")?
            .prepare(
                "UPDATE atproto_video_jobs SET provider_uid=NULL WHERE id=?1 AND provider_uid=?2",
            )
            .bind_refs([&D1Type::Text(id), &D1Type::Text(provider)])?
            .run()
            .await?;
    }
    Ok(())
}

async fn advance(env: &Env, config: &StreamConfig, row: &JobRow) -> Result<()> {
    let Some(provider) = row.provider_uid.as_deref().filter(|v| uid(v)) else {
        return Ok(());
    };
    if row.state == "completed" || row.state == "failed" {
        return cleanup(env, config, &row.id, provider).await;
    }
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Lease {
        id: String,
    }
    let lease = db.prepare("UPDATE atproto_video_jobs SET lease_until=unixepoch()+120 WHERE id=?1 AND state='processing' AND lease_until<unixepoch() RETURNING id")
        .bind_refs([&D1Type::Text(&row.id)])?.first::<Lease>(None).await?;
    if lease.is_none_or(|l| l.id != row.id) {
        return Ok(());
    }
    let result = process(env, config, row, provider).await;
    db.prepare("UPDATE atproto_video_jobs SET lease_until=0 WHERE id=?1")
        .bind_refs([&D1Type::Text(&row.id)])?
        .run()
        .await?;
    result
}

async fn process(env: &Env, config: &StreamConfig, row: &JobRow, provider: &str) -> Result<()> {
    let Some(info) = config.call(provider, Method::Get, None).await else {
        return Ok(());
    };
    if info["status"]["state"] == "error" {
        fail(env, &row.id).await?;
        return cleanup(env, config, &row.id, provider).await;
    }
    if info["readyToStream"] != true {
        return Ok(());
    }
    let Some(mut downloads) = config
        .call(&format!("{provider}/downloads"), Method::Get, None)
        .await
    else {
        return Ok(());
    };
    if downloads["default"].is_null() {
        let Some(created) = config
            .call(&format!("{provider}/downloads/default"), Method::Post, None)
            .await
        else {
            return Ok(());
        };
        downloads = created;
    }
    if downloads["default"]["status"] == "error" {
        fail(env, &row.id).await?;
        return cleanup(env, config, &row.id, provider).await;
    }
    if downloads["default"]["status"] != "ready" {
        return Ok(());
    }
    let Some(token) = config
        .call(
            &format!("{provider}/token"),
            Method::Post,
            Some(json!({"downloadable":true})),
        )
        .await
    else {
        return Ok(());
    };
    let Some(url) = download_url(
        downloads["default"]["url"].as_str().unwrap_or(""),
        provider,
        token["token"].as_str().unwrap_or(""),
    ) else {
        return Ok(());
    };
    let mut init = worker::RequestInit::new();
    init.with_redirect(worker::RequestRedirect::Manual);
    let req = Request::new_with_init(&url, &init)?;
    let Ok(mut response) = worker::Fetch::Request(req).send().await else {
        return Ok(());
    };
    if response.status_code() != 200 {
        return Ok(());
    }
    let Some(bytes) = read_response(&mut response, MAX_OUTPUT).await else {
        fail(env, &row.id).await?;
        return cleanup(env, config, &row.id, provider).await;
    };
    if bytes.len() < 12 || &bytes[4..8] != b"ftyp" {
        fail(env, &row.id).await?;
        return cleanup(env, config, &row.id, provider).await;
    }
    let blob = super::atproto_blobs::store(env, &row.account_id, bytes, "video/mp4")
        .await?
        .to_string();
    env.d1("DB")?.prepare("UPDATE atproto_video_jobs SET state='completed',blob_json=?2,updated_at=CURRENT_TIMESTAMP WHERE id=?1")
        .bind_refs([&D1Type::Text(&row.id),&D1Type::Text(&blob)])?.run().await?;
    cleanup(env, config, &row.id, provider).await
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    let expected = if method == "uploadVideo" {
        Method::Post
    } else {
        Method::Get
    };
    if request.method() != expected {
        return error("MethodNotAllowed", 405);
    }
    let response = if method == "getJobStatus" {
        let id = request
            .url()?
            .query_pairs()
            .find(|(k, _)| k == "jobId")
            .map(|(_, v)| v.into_owned());
        let Some(id) = id.filter(|v| uuid::Uuid::parse_str(v).is_ok()) else {
            return error("InvalidRequest", 400);
        };
        let row = env.d1("DB")?.prepare("SELECT id,did,account_id,provider_uid,state,blob_json FROM atproto_video_jobs WHERE id=?1")
            .bind_refs([&D1Type::Text(&id)])?.first::<JobRow>(None).await?;
        let Some(mut row) = row else {
            return error("JobNotFound", 404);
        };
        if let Some(config) = StreamConfig::load(env) {
            advance(env, &config, &row).await?;
            if let Some(updated) = env.d1("DB")?.prepare("SELECT id,did,account_id,provider_uid,state,blob_json FROM atproto_video_jobs WHERE id=?1")
                .bind_refs([&D1Type::Text(&id)])?.first::<JobRow>(None).await? { row = updated; }
        }
        let state = match row.state.as_str() {
            "completed" => "JOB_STATE_COMPLETED",
            "failed" => "JOB_STATE_FAILED",
            "created" => "JOB_STATE_CREATED",
            _ => "JOB_STATE_ENCODING",
        };
        let blob = row
            .blob_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok());
        Response::from_json(&json!({"jobStatus":job(&row.id,&row.did,state,blob)}))?
    } else {
        let Some((account, did)) = authenticate(&request, env, method).await? else {
            return error("InvalidToken", 401);
        };
        if method == "getUploadLimits" {
            let usage = usage(env, &account).await?;
            let enabled = StreamConfig::load(env).is_some();
            Response::from_json(
                &json!({"canUpload":enabled && usage.jobs<DAILY_JOBS && usage.bytes<DAILY_BYTES,
                "remainingDailyBytes":(DAILY_BYTES-usage.bytes).max(0),"remainingDailyVideos":(DAILY_JOBS-usage.jobs).max(0)}),
            )?
        } else {
            let Some(config) = StreamConfig::load(env) else {
                return error("VideoServiceUnavailable", 503);
            };
            if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
                return error("RateLimitExceeded", 429);
            }
            upload(request, env, &account, &did, &config).await?
        }
    };
    super::api_cors_response(response, origin.as_deref())
}

#[cfg(test)]
mod tests {
    use super::{download_url, job, uid, upload_url};
    use serde_json::json;

    #[test]
    fn provider_identifiers_and_upload_destinations_are_restricted() {
        assert!(uid("0123456789abcdef0123456789ABCDEF"));
        for value in ["", "0123456789abcdef0123456789abcdeg", "123"] {
            assert!(!uid(value));
        }
        assert!(upload_url("https://upload.videodelivery.net/upload/abc"));
        for value in [
            "not a url",
            "http://upload.videodelivery.net/upload",
            "https://user@upload.videodelivery.net/upload",
            "https://upload.videodelivery.net:8443/upload",
            "https://upload.videodelivery.net.example.org/upload",
        ] {
            assert!(!upload_url(value), "{value}");
        }
    }

    #[test]
    fn signed_downloads_reject_untrusted_destinations_and_tokens() {
        let url = "https://customer-abc.cloudflarestream.com/abc/downloads/default.mp4";
        assert_eq!(
            download_url(url, "abc", "a.b_c-1").as_deref(),
            Some("https://customer-abc.cloudflarestream.com/a.b_c-1/downloads/default.mp4")
        );
        for (url, token) in [
            ("invalid", "token"),
            (
                "http://customer-abc.cloudflarestream.com/abc/downloads/default.mp4",
                "token",
            ),
            (
                "https://user@customer-abc.cloudflarestream.com/abc/downloads/default.mp4",
                "token",
            ),
            (
                "https://customer-abc.cloudflarestream.com:8443/abc/downloads/default.mp4",
                "token",
            ),
            (
                "https://customer-abc.cloudflarestream.com/other/downloads/default.mp4",
                "token",
            ),
            (
                "https://customer-abc.cloudflarestream.com/abc/downloads/default.mp4?q=x",
                "token",
            ),
            ("https://evil.example/abc/downloads/default.mp4", "token"),
            (url, ""),
            (url, "../bad?token"),
        ] {
            assert!(download_url(url, "abc", token).is_none(), "{url}");
        }
    }

    #[test]
    fn job_status_contains_only_applicable_fields() {
        assert_eq!(
            job("id", "did", "JOB_STATE_CREATED", None),
            json!({"jobId":"id","did":"did","state":"JOB_STATE_CREATED"})
        );
        assert_eq!(
            job(
                "id",
                "did",
                "JOB_STATE_COMPLETED",
                Some(json!({"ref":"cid"}))
            )["blob"],
            json!({"ref":"cid"})
        );
        assert_eq!(
            job("id", "did", "JOB_STATE_FAILED", None)["error"],
            "VideoProcessingFailed"
        );
    }
}

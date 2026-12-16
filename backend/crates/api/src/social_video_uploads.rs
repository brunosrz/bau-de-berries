//! Resumable uploads with immutable R2 parts and a D1 finalization claim.
use super::{
    DAILY_BYTES, DAILY_JOBS, MAX_INPUT, StreamConfig, authenticate, error, job, upload_bytes,
};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

const PART_SIZE: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Session {
    id: String,
    did: String,
    size: i64,
    part_size: i64,
    part_count: i64,
    state: String,
    expires_at: String,
}

async fn session(env: &Env, id: &str, account: &str) -> Result<Option<Session>> {
    env.d1("DB")?.prepare("SELECT id,did,size,part_size,part_count,state,expires_at FROM atproto_video_uploads WHERE id=?1 AND account_id=?2")
        .bind_refs([&D1Type::Text(id), &D1Type::Text(account)])?.first(None).await
}

async fn job_status(env: &Env, s: &Session) -> Result<Value> {
    let row = env
        .d1("DB")?
        .prepare("SELECT state,blob_json FROM atproto_video_jobs WHERE id=?1")
        .bind_refs([&D1Type::Text(&s.id)])?
        .first::<Value>(None)
        .await?;
    let state = row
        .as_ref()
        .and_then(|r| r["state"].as_str())
        .unwrap_or("failed");
    let state = match state {
        "created" => "JOB_STATE_CREATED",
        "processing" => "JOB_STATE_ENCODING",
        "completed" => "JOB_STATE_COMPLETED",
        _ => "JOB_STATE_FAILED",
    };
    let blob = row.and_then(|r| {
        r["blob_json"]
            .as_str()
            .and_then(|v| serde_json::from_str(v).ok())
    });
    Ok(job(&s.id, &s.did, state, blob))
}

pub(crate) async fn handle(mut request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    let read = method == "getUploadStatus";
    if request.method() != if read { Method::Get } else { Method::Post } {
        return error("MethodNotAllowed", 405);
    }
    let Some((account, did)) = authenticate(&request, env, method).await? else {
        return error("InvalidToken", 401);
    };
    if !read
        && !super::super::is_local(env)
        && !super::super::rate_limit_allowed(&request, env).await
    {
        return error("RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    if method == "startUpload" {
        if StreamConfig::load(env).is_none() {
            return error("ServiceOverloaded", 503);
        }
        let bytes = request.bytes().await?;
        if bytes.len() > 4096 {
            return error("InvalidRequest", 400);
        }
        let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
            return error("InvalidRequest", 400);
        };
        let Some(size) = input["sizeBytes"].as_i64().filter(|n| *n > 0) else {
            return error("InvalidRequest", 400);
        };
        if size > MAX_INPUT as i64 {
            return error("VideoTooLarge", 400);
        }
        if input["mimeType"] != "video/mp4" {
            return error("UnsupportedContentType", 400);
        }
        if input["durationMs"].as_i64().is_some_and(|n| n > 180000) {
            return error("VideoTooLong", 400);
        }
        db.batch(vec![
          db.prepare("UPDATE atproto_video_uploads SET state='expired' WHERE account_id=?1 AND state='created' AND expires_at<=strftime('%Y-%m-%dT%H:%M:%fZ','now')").bind_refs([&D1Type::Text(&account)])?,
          db.prepare("DELETE FROM atproto_video_jobs WHERE account_id=?1 AND state='created' AND id IN (SELECT id FROM atproto_video_uploads WHERE state='expired')").bind_refs([&D1Type::Text(&account)])?,
          db.prepare("DELETE FROM atproto_video_parts WHERE upload_id IN (SELECT id FROM atproto_video_uploads WHERE account_id=?1 AND state='expired')").bind_refs([&D1Type::Text(&account)])?,
        ]).await?;
        let id = uuid::Uuid::new_v4().to_string();
        let count = (size + PART_SIZE as i64 - 1) / PART_SIZE as i64;
        let results = db.batch(vec![
          db.prepare("INSERT INTO atproto_video_jobs(id,account_id,did,state,input_size) SELECT ?1,?2,?3,'created',?4 WHERE (SELECT COUNT(*) FROM atproto_video_jobs WHERE account_id=?2 AND created_at>=datetime('now','start of day'))<?5 AND (SELECT COALESCE(SUM(input_size),0) FROM atproto_video_jobs WHERE account_id=?2 AND created_at>=datetime('now','start of day'))+?4<=?6 AND (SELECT COUNT(*) FROM atproto_video_uploads WHERE account_id=?2 AND state IN ('created','finishing'))<3")
            .bind_refs([&D1Type::Text(&id),&D1Type::Text(&account),&D1Type::Text(&did),&D1Type::Integer(size as i32),&D1Type::Integer(DAILY_JOBS as i32),&D1Type::Integer(DAILY_BYTES as i32)])?,
          db.prepare("INSERT INTO atproto_video_uploads(id,account_id,did,size,part_size,part_count,state,expires_at) SELECT id,account_id,did,input_size,?2,?3,'created',strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 hour') FROM atproto_video_jobs WHERE id=?1")
            .bind_refs([&D1Type::Text(&id),&D1Type::Integer(PART_SIZE as i32),&D1Type::Integer(count as i32)])?,
        ]).await?;
        if results[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return error("DailyLimitExceeded", 429);
        }
        let s = session(env, &id, &account)
            .await?
            .ok_or_else(|| worker::Error::RustError("Missing upload".into()))?;
        return super::super::api_cors_response(
            Response::from_json(
                &json!({"jobId":id,"partSizeBytes":PART_SIZE,"partCount":count,"expiresAt":s.expires_at}),
            )?,
            origin.as_deref(),
        );
    }
    let input = if read || method == "uploadPart" {
        json!(params)
    } else {
        let bytes = request.bytes().await?;
        if bytes.len() > 4096 {
            return error("InvalidRequest", 400);
        }
        let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
            return error("InvalidRequest", 400);
        };
        v
    };
    let Some(id) = input["jobId"]
        .as_str()
        .filter(|s| uuid::Uuid::parse_str(s).is_ok())
    else {
        return error("UploadNotFound", 404);
    };
    let Some(mut s) = session(env, id, &account).await? else {
        return error("UploadNotFound", 404);
    };
    if s.state == "created" {
        db.batch(vec![
          db.prepare("UPDATE atproto_video_uploads SET state='expired' WHERE id=?1 AND state='created' AND expires_at<=strftime('%Y-%m-%dT%H:%M:%fZ','now')").bind_refs([&D1Type::Text(id)])?,
          db.prepare("DELETE FROM atproto_video_jobs WHERE id=?1 AND state='created' AND EXISTS(SELECT 1 FROM atproto_video_uploads WHERE id=?1 AND state='expired')").bind_refs([&D1Type::Text(id)])?,
          db.prepare("DELETE FROM atproto_video_parts WHERE upload_id=?1 AND EXISTS(SELECT 1 FROM atproto_video_uploads WHERE id=?1 AND state='expired')").bind_refs([&D1Type::Text(id)])?,
        ]).await?;
        s = session(env, id, &account)
            .await?
            .ok_or_else(|| worker::Error::RustError("Missing upload".into()))?;
    }
    if read {
        #[derive(Deserialize)]
        struct Part {
            part_number: i64,
        }
        let parts = db.prepare("SELECT part_number FROM atproto_video_parts WHERE upload_id=?1 ORDER BY part_number")
            .bind_refs([&D1Type::Text(id)])?.all().await?.results::<Part>()?;
        let received: Vec<i64> = if s.state == "completed" {
            (1..=s.part_count).collect()
        } else {
            parts.iter().map(|p| p.part_number).collect()
        };
        let mut out = json!({"jobId":id,"partSizeBytes":s.part_size,"partCount":s.part_count,"receivedParts":received,"expiresAt":s.expires_at,"state":s.state});
        if s.state == "completed" {
            out["completedJobId"] = json!(id);
            out["jobStatus"] = job_status(env, &s).await?;
        }
        if s.state == "failed" {
            out["failureReason"] = json!("VideoProcessingFailed");
        }
        return super::super::api_cors_response(Response::from_json(&out)?, origin.as_deref());
    }
    if method == "abortUpload" {
        if s.state == "finishing" {
            return error("UploadNotReady", 409);
        }
        if s.state == "created" {
            db.batch(vec![
              db.prepare("UPDATE atproto_video_uploads SET state='aborted' WHERE id=?1 AND state='created'").bind_refs([&D1Type::Text(id)])?,
              db.prepare("DELETE FROM atproto_video_jobs WHERE id=?1 AND state='created' AND EXISTS(SELECT 1 FROM atproto_video_uploads WHERE id=?1 AND state='aborted')").bind_refs([&D1Type::Text(id)])?,
              db.prepare("DELETE FROM atproto_video_parts WHERE upload_id=?1 AND EXISTS(SELECT 1 FROM atproto_video_uploads WHERE id=?1 AND state='aborted')").bind_refs([&D1Type::Text(id)])?,
            ]).await?;
            s = session(env, id, &account)
                .await?
                .ok_or_else(|| worker::Error::RustError("Missing upload".into()))?;
        }
        let mut out = json!({"state":s.state});
        if s.state == "completed" {
            out["completedJobId"] = json!(id);
        }
        if s.state == "failed" {
            out["failureReason"] = json!("VideoProcessingFailed");
        }
        return super::super::api_cors_response(Response::from_json(&out)?, origin.as_deref());
    }
    if s.state != "created" {
        if method == "finishUpload" && s.state == "completed" {
            return super::super::api_cors_response(
                Response::from_json(
                    &json!({"completedJobId":id,"jobStatus":job_status(env,&s).await?}),
                )?,
                origin.as_deref(),
            );
        }
        return error(
            match s.state.as_str() {
                "expired" => "UploadExpired",
                "aborted" => "UploadAborted",
                "failed" => "UploadFailed",
                "completed" => "UploadAlreadyCompleted",
                _ => "UploadNotReady",
            },
            409,
        );
    }
    if method == "uploadPart" {
        if request
            .headers()
            .get("Content-Type")?
            .and_then(|s| s.split(';').next().map(str::trim).map(str::to_owned))
            .as_deref()
            != Some("application/octet-stream")
        {
            return error("UnsupportedContentType", 400);
        }
        let Some(number) = input["partNumber"]
            .as_str()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|n| *n >= 1 && *n <= s.part_count)
        else {
            return error("InvalidPartNumber", 400);
        };
        let expected = (s.size - (number - 1) * s.part_size).min(s.part_size) as usize;
        if request
            .headers()
            .get("Content-Length")?
            .and_then(|v| v.parse::<usize>().ok())
            != Some(expected)
        {
            return error("PartSizeMismatch", 400);
        }
        let mut bytes = Vec::new();
        let mut stream = request.stream()?;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if chunk.len() > expected.saturating_sub(bytes.len()) {
                return error("PartSizeMismatch", 400);
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.len() != expected {
            return error("PartSizeMismatch", 400);
        }
        let key = format!("video-parts/{id}/{}", uuid::Uuid::new_v4());
        db.prepare("INSERT INTO atproto_video_garbage(object_key) VALUES (?1)")
            .bind_refs([&D1Type::Text(&key)])?
            .run()
            .await?;
        env.bucket("OBJECTS")?.put(&key, bytes).execute().await?;
        let results = db.batch(vec![
          db.prepare("INSERT INTO atproto_video_parts(upload_id,part_number,object_key,size) SELECT id,?2,?3,?4 FROM atproto_video_uploads WHERE id=?1 AND state='created' AND expires_at>strftime('%Y-%m-%dT%H:%M:%fZ','now') ON CONFLICT(upload_id,part_number) DO UPDATE SET object_key=excluded.object_key,size=excluded.size")
            .bind_refs([&D1Type::Text(id),&D1Type::Integer(number as i32),&D1Type::Text(&key),&D1Type::Integer(expected as i32)])?,
          db.prepare("DELETE FROM atproto_video_garbage WHERE object_key=?1 AND EXISTS(SELECT 1 FROM atproto_video_parts WHERE object_key=?1)").bind_refs([&D1Type::Text(&key)])?,
        ]).await?;
        if results[0].meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return error("UploadNotReady", 409);
        }
        return super::super::api_cors_response(
            Response::from_json(&json!({"partNumber":number,"sizeBytes":expected}))?,
            origin.as_deref(),
        );
    }
    let Some(config) = StreamConfig::load(env) else {
        return error("ServiceOverloaded", 503);
    };
    let claimed = db.prepare("UPDATE atproto_video_uploads SET state='finishing',finish_started_at=unixepoch() WHERE id=?1 AND state='created' AND expires_at>strftime('%Y-%m-%dT%H:%M:%fZ','now') AND (SELECT COUNT(*) FROM atproto_video_parts WHERE upload_id=?1)=part_count RETURNING id")
      .bind_refs([&D1Type::Text(id)])?.first::<Value>(None).await?;
    if claimed.is_none() {
        return error("MissingParts", 409);
    }
    #[derive(Deserialize)]
    struct Part {
        object_key: String,
        size: i64,
    }
    let parts = db.prepare("SELECT object_key,size FROM atproto_video_parts WHERE upload_id=?1 ORDER BY part_number")
      .bind_refs([&D1Type::Text(id)])?.all().await?.results::<Part>()?;
    let mut bytes = Vec::with_capacity(s.size as usize);
    for part in parts {
        let Some(object) = env
            .bucket("OBJECTS")?
            .get(&part.object_key)
            .execute()
            .await?
        else {
            db.prepare("UPDATE atproto_video_uploads SET state='created' WHERE id=?1 AND state='finishing'").bind_refs([&D1Type::Text(id)])?.run().await?;
            return error("ServiceOverloaded", 503);
        };
        let Some(body) = object.body() else {
            db.prepare("UPDATE atproto_video_uploads SET state='created' WHERE id=?1 AND state='finishing'").bind_refs([&D1Type::Text(id)])?.run().await?;
            return error("ServiceOverloaded", 503);
        };
        let data = body.bytes().await?;
        if data.len() as i64 != part.size
            || data.len() > (s.size as usize).saturating_sub(bytes.len())
        {
            return error("UploadFailed", 500);
        }
        bytes.extend(data);
    }
    let valid = bytes.len() == s.size as usize && bytes.len() >= 12 && &bytes[4..8] == b"ftyp";
    let result = if valid {
        upload_bytes(env, &account, &did, &config, bytes, Some(id)).await?
    } else {
        error("UnsupportedContentType", 400)?
    };
    let success = result.status_code() < 300;
    db.batch(vec![
        db.prepare("UPDATE atproto_video_uploads SET state=?2 WHERE id=?1 AND state='finishing'")
            .bind_refs([
                &D1Type::Text(id),
                &D1Type::Text(if success { "completed" } else { "failed" }),
            ])?,
        db.prepare("DELETE FROM atproto_video_parts WHERE upload_id=?1")
            .bind_refs([&D1Type::Text(id)])?,
    ])
    .await?;
    if !success {
        return Ok(result);
    }
    super::super::api_cors_response(
        Response::from_json(&json!({"completedJobId":id,"jobStatus":job_status(env,&s).await?}))?,
        origin.as_deref(),
    )
}

pub(super) async fn maintain(env: &Env) -> Result<()> {
    let db = env.d1("DB")?;
    db.batch(vec![
        db.prepare("UPDATE atproto_video_uploads SET state=CASE
          WHEN EXISTS(SELECT 1 FROM atproto_video_jobs j WHERE j.id=atproto_video_uploads.id AND j.state IN ('processing','completed')) THEN 'completed'
          WHEN EXISTS(SELECT 1 FROM atproto_video_jobs j WHERE j.id=atproto_video_uploads.id AND j.provider_uid IS NOT NULL) THEN 'failed'
          ELSE 'created' END,finish_started_at=NULL WHERE state='finishing' AND finish_started_at<unixepoch()-600"),
        db.prepare("UPDATE atproto_video_jobs SET state='failed',updated_at=CURRENT_TIMESTAMP WHERE state='created' AND id IN (SELECT id FROM atproto_video_uploads WHERE state='failed')"),
        db.prepare("UPDATE atproto_video_uploads SET state='expired' WHERE state='created' AND expires_at<=strftime('%Y-%m-%dT%H:%M:%fZ','now')"),
        db.prepare("UPDATE atproto_video_uploads SET state=CASE WHEN EXISTS(SELECT 1 FROM atproto_video_jobs j WHERE j.id=atproto_video_uploads.id AND j.state IN ('processing','completed')) THEN 'completed' ELSE 'failed' END WHERE state='finishing' AND expires_at<=strftime('%Y-%m-%dT%H:%M:%fZ','now')"),
        db.prepare("DELETE FROM atproto_video_jobs WHERE state='created' AND id IN (SELECT id FROM atproto_video_uploads WHERE state='expired')"),
        db.prepare("DELETE FROM atproto_video_parts WHERE upload_id IN (SELECT id FROM atproto_video_uploads WHERE state IN ('expired','failed','aborted','completed'))"),
    ]).await?;
    #[derive(Deserialize)]
    struct Garbage {
        object_key: String,
    }
    let garbage = db.prepare("SELECT object_key FROM atproto_video_garbage WHERE delete_after<=CURRENT_TIMESTAMP ORDER BY delete_after LIMIT 50")
        .all().await?.results::<Garbage>()?;
    for item in garbage {
        env.bucket("OBJECTS")?.delete(&item.object_key).await?;
        db.prepare("DELETE FROM atproto_video_garbage WHERE object_key=?1")
            .bind_refs([&D1Type::Text(&item.object_key)])?
            .run()
            .await?;
    }
    Ok(())
}

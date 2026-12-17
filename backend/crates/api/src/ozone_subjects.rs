//! Administrative views over the shared account, report and moderation stores.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn reply(o: Option<&str>, v: Value, status: u16) -> Result<Response> {
    let mut r = super::api_cors_response(Response::from_json(&v)?.with_status(status), o)?;
    r.headers_mut().set("Cache-Control", "private, no-store")?;
    Ok(r)
}

#[derive(Deserialize)]
struct Status {
    id: i64,
    subject_json: String,
    created_at: String,
    updated_at: String,
    review_state: Option<String>,
    priority_score: Option<i32>,
    sticky_comment: Option<String>,
    muted_until: Option<String>,
    reporter_muted_until: Option<String>,
    takedown: Option<i32>,
    last_reported_at: Option<String>,
    escalated: i32,
    open: i32,
    tags: String,
    total_strikes: i64,
    active_strikes: i64,
    first_strike_at: Option<String>,
    last_strike_at: Option<String>,
    last_reviewer: Option<String>,
    last_reviewed_at: Option<String>,
}
const STATUS:&str="SELECT i.id,i.subject_json,strftime('%Y-%m-%dT%H:%M:%fZ',i.created_at) created_at,
 strftime('%Y-%m-%dT%H:%M:%fZ',i.updated_at) updated_at,s.review_state,s.priority_score,s.sticky_comment,
 CASE WHEN s.muted_until>CURRENT_TIMESTAMP THEN strftime('%Y-%m-%dT%H:%M:%fZ',s.muted_until) END muted_until,
 CASE WHEN s.reporter_muted_until>CURRENT_TIMESTAMP THEN strftime('%Y-%m-%dT%H:%M:%fZ',s.reporter_muted_until) END reporter_muted_until,
 coalesce(t.takedown,0) takedown,
 (SELECT strftime('%Y-%m-%dT%H:%M:%fZ',max(r.created_at)) FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key) last_reported_at,
 EXISTS(SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.status='open' AND r.is_escalated=1) escalated,
 EXISTS(SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.status IN ('open','reviewing')) open,
 (SELECT json_group_array(tag) FROM ozone_subject_tags WHERE subject_key=i.subject_key AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP)) tags
 ,coalesce((SELECT sum(json_extract(e.event_json,'$.strikeCount')) FROM ozone_moderation_events e WHERE e.state='applied' AND (e.subject_key=i.subject_key OR substr(e.subject_key,1,length(i.subject_key)+6)='at://' || i.subject_key || '/') AND json_extract(e.event_json,'$.strikeCount')>0),0) total_strikes
 ,coalesce((SELECT sum(json_extract(e.event_json,'$.strikeCount')) FROM ozone_moderation_events e WHERE e.state='applied' AND (e.subject_key=i.subject_key OR substr(e.subject_key,1,length(i.subject_key)+6)='at://' || i.subject_key || '/') AND json_extract(e.event_json,'$.strikeCount')>0 AND (json_extract(e.event_json,'$.strikeExpiresAt') IS NULL OR julianday(json_extract(e.event_json,'$.strikeExpiresAt'))>julianday('now'))),0) active_strikes
 ,(SELECT strftime('%Y-%m-%dT%H:%M:%fZ',min(e.created_at)) FROM ozone_moderation_events e WHERE e.state='applied' AND (e.subject_key=i.subject_key OR substr(e.subject_key,1,length(i.subject_key)+6)='at://' || i.subject_key || '/') AND json_extract(e.event_json,'$.strikeCount')>0) first_strike_at
 ,(SELECT strftime('%Y-%m-%dT%H:%M:%fZ',max(e.created_at)) FROM ozone_moderation_events e WHERE e.state='applied' AND (e.subject_key=i.subject_key OR substr(e.subject_key,1,length(i.subject_key)+6)='at://' || i.subject_key || '/') AND json_extract(e.event_json,'$.strikeCount')>0) last_strike_at
 ,(SELECT e.created_by FROM ozone_moderation_events e WHERE e.subject_key=i.subject_key AND e.state='applied' AND e.event_type IN ('modEventAcknowledge','modEventEscalate','modEventTakedown','modEventResolveAppeal') ORDER BY e.id DESC LIMIT 1) last_reviewer
 ,(SELECT strftime('%Y-%m-%dT%H:%M:%fZ',e.created_at) FROM ozone_moderation_events e WHERE e.subject_key=i.subject_key AND e.state='applied' AND e.event_type IN ('modEventAcknowledge','modEventEscalate','modEventTakedown','modEventResolveAppeal') ORDER BY e.id DESC LIMIT 1) last_reviewed_at
 FROM ozone_subject_index i LEFT JOIN ozone_subject_state s ON s.subject_key=i.subject_key LEFT JOIN atproto_subject_status t ON t.subject_key=i.subject_key";

fn status_view(s: Status) -> Option<Value> {
    let state = if s.escalated != 0 || s.review_state.as_deref() == Some("escalated") {
        "reviewEscalated"
    } else if s.open != 0 {
        "reviewOpen"
    } else if s.review_state.is_some() || s.last_reported_at.is_some() {
        "reviewClosed"
    } else {
        "reviewNone"
    };
    let mut v = json!({"id":s.id,"subject":serde_json::from_str::<Value>(&s.subject_json).ok()?,
      "createdAt":s.created_at,"updatedAt":s.updated_at,"reviewState":format!("tools.ozone.moderation.defs#{state}"),
      "takendown":s.takedown.unwrap_or(0)!=0,"tags":serde_json::from_str::<Value>(&s.tags).ok()?});
    if s.total_strikes > 0 && v["subject"].get("did").is_some() {
        v["accountStrike"] = json!({"totalStrikeCount":s.total_strikes,"activeStrikeCount":s.active_strikes,
          "firstStrikeAt":s.first_strike_at,"lastStrikeAt":s.last_strike_at});
    }
    if let Some(x) = s.last_reviewer {
        v["lastReviewedBy"] = json!(x);
    }
    if let Some(x) = s.last_reviewed_at {
        v["lastReviewedAt"] = json!(x);
    }
    if let Some(x) = s.priority_score {
        v["priorityScore"] = json!(x);
    }
    if let Some(x) = s.sticky_comment {
        v["comment"] = json!(x);
    }
    if let Some(x) = s.muted_until {
        v["muteUntil"] = json!(x);
    }
    if let Some(x) = s.reporter_muted_until {
        v["muteReportingUntil"] = json!(x);
    }
    if let Some(x) = s.last_reported_at {
        v["lastReportedAt"] = json!(x);
    }
    Some(v)
}

#[derive(Deserialize)]
struct Repo {
    atproto_did: String,
    handle: String,
    email: Option<String>,
    email_confirmed_at: Option<String>,
    indexed_at: String,
}
const REPO: &str = "SELECT atproto_did,handle,email,strftime('%Y-%m-%dT%H:%M:%fZ',email_verified_at) email_confirmed_at,strftime('%Y-%m-%dT%H:%M:%fZ',created_at) indexed_at FROM forum_accounts";
async fn repo_view(db: &worker::D1Database, r: Repo, detail: bool) -> Result<Value> {
    let status = db
        .prepare(&format!("{STATUS} WHERE i.subject_key=?1"))
        .bind_refs([&D1Type::Text(&r.atproto_did)])?
        .first::<Status>(None)
        .await?
        .and_then(status_view);
    let mut v = json!({"did":r.atproto_did,"handle":format!("{}.social.baudeberries.com",r.handle),"indexedAt":r.indexed_at,"relatedRecords":[],"moderation":{}});
    if let Some(s) = status {
        v["moderation"]["subjectStatus"] = s;
    }
    if detail {
        if let Some(e) = r.email {
            v["email"] = json!(e);
        }
        if let Some(t) = r.email_confirmed_at {
            v["emailConfirmedAt"] = json!(t);
        }
    }
    Ok(v)
}

#[derive(Deserialize)]
struct Record {
    cid: String,
    value_json: String,
    indexed_at: String,
}
#[derive(Deserialize)]
struct Blob {
    cid: String,
    mime_type: String,
    size: i64,
    created_at: String,
}

async fn subject_view(db: &worker::D1Database, key: &str, detail: bool) -> Result<Option<Value>> {
    let (did, record) = if key.starts_with("did:") {
        (key.to_owned(), None)
    } else {
        let Ok(p) = crate::atproto_data::parse_at_uri(key) else {
            return Ok(None);
        };
        (p.authority, Some((p.collection, p.rkey)))
    };
    let Some(repo) = db
        .prepare(&format!("{REPO} WHERE atproto_did=?1"))
        .bind_refs([&D1Type::Text(&did)])?
        .first::<Repo>(None)
        .await?
    else {
        return Ok(None);
    };
    let status = db
        .prepare(&format!("{STATUS} WHERE i.subject_key=?1"))
        .bind_refs([&D1Type::Text(key)])?
        .first::<Status>(None)
        .await?
        .and_then(status_view);
    let mut result = json!({"type":if record.is_some(){"record"}else{"account"},"subject":key});
    if let Some(s) = status.clone() {
        result["status"] = s;
    }
    let repo = repo_view(db, repo, detail).await?;
    if let Some((collection, rkey)) = record {
        let path = format!("{collection}/{rkey}");
        let row=db.prepare("SELECT r.cid,r.value_json,coalesce((SELECT strftime('%Y-%m-%dT%H:%M:%fZ',e.created_at) FROM atproto_repo_events e WHERE e.account_id=r.account_id AND EXISTS(SELECT 1 FROM json_each(e.operations_json) op WHERE json_extract(op.value,'$.path')=?4) ORDER BY e.seq DESC LIMIT 1),strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at)) indexed_at FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE a.atproto_did=?1 AND r.collection=?2 AND r.rkey=?3")
        .bind_refs([&D1Type::Text(&did),&D1Type::Text(&collection),&D1Type::Text(&rkey),&D1Type::Text(&path)])?.first::<Record>(None).await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let blobs=db.prepare("SELECT b.cid,b.mime_type,b.size,strftime('%Y-%m-%dT%H:%M:%fZ',b.created_at) created_at FROM atproto_blobs b JOIN atproto_record_blobs rb ON rb.account_id=b.account_id AND rb.cid=b.cid JOIN forum_accounts a ON a.id=b.account_id WHERE a.atproto_did=?1 AND rb.collection=?2 AND rb.rkey=?3")
        .bind_refs([&D1Type::Text(&did),&D1Type::Text(&collection),&D1Type::Text(&rkey)])?.all().await?.results::<Blob>()?;
        let blobs:Vec<_>=blobs.into_iter().map(|b|json!({"cid":b.cid,"mimeType":b.mime_type,"size":b.size,"createdAt":b.created_at})).collect();
        let mut record = json!({"uri":key,"cid":row.cid,"value":serde_json::from_str::<Value>(&row.value_json).unwrap_or(Value::Null),
        "indexedAt":row.indexed_at,"blobs":blobs,"moderation":{},"repo":repo});
        if let Some(s) = status {
            record["moderation"]["subjectStatus"] = s;
        }
        result["record"] = record;
    } else {
        result["repo"] = repo;
    }
    Ok(Some(result))
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !super::request_origin_allowed(o, env) {
        return reply(o, json!({"error":"OriginNotAllowed"}), 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(o, "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return reply(o, json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return reply(o, json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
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
        return reply(o, json!({"error":"Forbidden"}), 403);
    }
    let can_read_accounts = crate::authorization::authorize(
        &principal,
        crate::authorization::Action::ReadAccounts,
        None,
        None,
    )
    .allowed;
    let pairs: Vec<_> = request.url()?.query_pairs().into_owned().collect();
    let one = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let many = |k: &str| {
        pairs
            .iter()
            .filter(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
    };
    if method == "getRecord" {
        let Some(uri) = one("uri").filter(|uri| crate::atproto_data::parse_at_uri(uri).is_ok())
        else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let record = subject_view(&db, uri, can_read_accounts)
            .await?
            .and_then(|subject| subject.get("record").cloned());
        return match record {
            Some(record) if one("cid").is_none_or(|cid| record["cid"] == cid) => {
                reply(o, record, 200)
            }
            _ => reply(o, json!({"error":"RecordNotFound"}), 400),
        };
    }
    if method == "getRecords" {
        let uris = many("uris");
        if uris.is_empty()
            || uris.len() > 100
            || uris
                .iter()
                .any(|uri| crate::atproto_data::parse_at_uri(uri).is_err())
        {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let mut records = Vec::with_capacity(uris.len());
        for uri in uris {
            let record = subject_view(&db, uri, can_read_accounts)
                .await?
                .and_then(|v| v.get("record").cloned());
            let mut record = record.unwrap_or_else(|| json!({"uri":uri}));
            record["$type"] = json!(if record.get("cid").is_some() {
                "tools.ozone.moderation.defs#recordViewDetail"
            } else {
                "tools.ozone.moderation.defs#recordViewNotFound"
            });
            records.push(record);
        }
        return reply(o, json!({"records":records}), 200);
    }
    if method == "getSubjects" {
        let subjects = many("subjects");
        if subjects.is_empty() || subjects.len() > 100 {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let mut out = Vec::new();
        for key in subjects {
            if let Some(s) = subject_view(&db, key, can_read_accounts).await? {
                out.push(s);
            }
        }
        return reply(o, json!({"subjects":out}), 200);
    }
    if method == "getRepo" {
        let Some(did) = one("did").filter(|s| s.starts_with("did:") && s.len() <= 2048) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let row = db
            .prepare(&format!("{REPO} WHERE atproto_did=?1"))
            .bind_refs([&D1Type::Text(did)])?
            .first::<Repo>(None)
            .await?;
        return match row {
            Some(r) => reply(o, repo_view(&db, r, can_read_accounts).await?, 200),
            None => reply(o, json!({"error":"NotFound"}), 400),
        };
    }
    if method == "getRepos" {
        let dids = many("dids");
        if dids.is_empty() || dids.len() > 100 {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let mut out = Vec::new();
        for did in dids {
            let row = db
                .prepare(&format!("{REPO} WHERE atproto_did=?1"))
                .bind_refs([&D1Type::Text(did)])?
                .first::<Repo>(None)
                .await?;
            out.push(match row {
                Some(r) => repo_view(&db, r, can_read_accounts).await?,
                None => json!({"did":did}),
            });
        }
        return reply(o, json!({"repos":out}), 200);
    }
    let Some(limit) = one("limit")
        .map_or(Some(50), |s| s.parse::<i32>().ok())
        .filter(|n| (1..=100).contains(n))
    else {
        return reply(o, json!({"error":"InvalidRequest"}), 400);
    };
    if method == "searchRepos" {
        let q = one("q").or(one("term")).unwrap_or("");
        let cursor = one("cursor").unwrap_or("");
        let rows=db.prepare(&format!("{REPO} WHERE atproto_did>?1 AND (?2='' OR instr(lower(handle),lower(?2))>0 OR instr(lower(atproto_did),lower(?2))>0 OR (?4=1 AND instr(lower(coalesce(email,'')),lower(?2))>0)) ORDER BY atproto_did LIMIT ?3"))
        .bind_refs([&D1Type::Text(cursor),&D1Type::Text(q),&D1Type::Integer(limit+1),&D1Type::Integer(i32::from(can_read_accounts))])?.all().await?.results::<Repo>()?;
        let more = rows.len() > limit as usize;
        let mut out = Vec::new();
        let mut next = String::new();
        for r in rows.into_iter().take(limit as usize) {
            next = r.atproto_did.clone();
            out.push(repo_view(&db, r, false).await?);
        }
        let mut v = json!({"repos":out});
        if more {
            v["cursor"] = json!(next);
        }
        return reply(o, v, 200);
    }
    if method == "queryStatuses" {
        let cursor = one("cursor").map_or(Some(0), |s| s.parse::<i32>().ok());
        let Some(cursor) = cursor.filter(|n| *n >= 0) else {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        };
        let subject = one("subject").unwrap_or("");
        let all = one("includeAllUserRecords") == Some("true");
        let muted = one("onlyMuted") == Some("true");
        let include = one("includeMuted") == Some("true");
        let typ = one("subjectType").unwrap_or("");
        let review = one("reviewState").unwrap_or("");
        let direction = match one("sortDirection").unwrap_or("desc") {
            "asc" => "ASC",
            "desc" => "DESC",
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        };
        let order = match one("sortField").unwrap_or("lastReportedAt") {
            "lastReportedAt" | "reportedRecordsCount" | "takendownRecordsCount" => {
                "last_reported_at"
            }
            "lastReviewedAt" => "i.updated_at",
            "priorityScore" => "coalesce(s.priority_score,0)",
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        };
        let tags = json!(
            many("tags")
                .iter()
                .map(|t| t.split("&&").collect::<Vec<_>>())
                .collect::<Vec<_>>()
        )
        .to_string();
        let exclude_tags = json!(many("excludeTags")).to_string();
        let collections = json!(many("collections")).to_string();
        let queue_count = one("queueCount").map_or(0, |v| v.parse::<i32>().unwrap_or(-1));
        let queue_index = one("queueIndex").map_or(0, |v| v.parse::<i32>().unwrap_or(-1));
        if queue_count < 0
            || queue_count > 1000
            || queue_index < 0
            || (queue_count > 0 && queue_index >= queue_count)
        {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let seed = one("queueSeed")
            .unwrap_or("")
            .bytes()
            .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32))
            % 1000;
        let dates =
            json!({"reportedAfter":one("reportedAfter"),"reportedBefore":one("reportedBefore"),
          "reviewedAfter":one("reviewedAfter"),"reviewedBefore":one("reviewedBefore"),
          "lastReviewedBy":one("lastReviewedBy"),"comment":one("comment"),"appealed":one("appealed"),
          "minStrikeCount":one("minStrikeCount")})
            .to_string();
        let sql=format!("{STATUS} WHERE (?1='' OR i.subject_key=?1 OR (?2=1 AND substr(i.subject_key,1,length(?1)+6)='at://' || ?1 || '/'))
        AND (?3='' OR ?1<>'' OR (?3='account' AND json_extract(i.subject_json,'$.did') IS NOT NULL) OR (?3='record' AND json_extract(i.subject_json,'$.uri') IS NOT NULL))
        AND (?4=1 OR (?5=1 AND (s.muted_until>CURRENT_TIMESTAMP OR s.reporter_muted_until>CURRENT_TIMESTAMP)) OR (?5=0 AND (s.muted_until IS NULL OR s.muted_until<=CURRENT_TIMESTAMP) AND (s.reporter_muted_until IS NULL OR s.reporter_muted_until<=CURRENT_TIMESTAMP)))
        AND (?6='' OR (?6='tools.ozone.moderation.defs#reviewEscalated' AND (s.review_state='escalated' OR EXISTS(SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.is_escalated=1 AND r.status='open')))
          OR (?6='tools.ozone.moderation.defs#reviewOpen' AND EXISTS(SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.status IN ('open','reviewing') AND r.is_escalated=0))
          OR (?6='tools.ozone.moderation.defs#reviewClosed' AND (s.review_state='acknowledged' OR EXISTS(SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.status IN ('resolved','dismissed'))))
          OR (?6='tools.ozone.moderation.defs#reviewNone' AND s.review_state IS NULL AND NOT EXISTS(SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key)))
        AND (?7 IS NULL OR coalesce(t.takedown,0)=?7) AND (?8=0 OR coalesce(s.priority_score,0)>?8)
        AND i.subject_key NOT IN (SELECT value FROM json_each(?9))
        AND (json_array_length(?12)=0 OR EXISTS(SELECT 1 FROM json_each(?12) g WHERE NOT EXISTS(
          SELECT 1 FROM json_each(g.value) f WHERE NOT EXISTS(SELECT 1 FROM ozone_subject_tags t WHERE t.subject_key=i.subject_key AND t.tag=f.value AND (t.expires_at IS NULL OR t.expires_at>CURRENT_TIMESTAMP)))))
        AND NOT EXISTS(SELECT 1 FROM ozone_subject_tags t WHERE t.subject_key=i.subject_key AND (t.expires_at IS NULL OR t.expires_at>CURRENT_TIMESTAMP) AND t.tag IN (SELECT value FROM json_each(?13)))
        AND (json_array_length(?14)=0 OR ?3='account' OR json_extract(i.subject_json,'$.uri') IS NULL OR EXISTS(SELECT 1 FROM json_each(?14) c WHERE instr(i.subject_key,'/' || c.value || '/')>0))
        AND (?15=0 OR (i.id+?17)%max(1,?15)=?16)
        AND (json_extract(?18,'$.reportedAfter') IS NULL OR julianday(last_reported_at)>julianday(json_extract(?18,'$.reportedAfter')))
        AND (json_extract(?18,'$.reportedBefore') IS NULL OR julianday(last_reported_at)<julianday(json_extract(?18,'$.reportedBefore')))
        AND (json_extract(?18,'$.reviewedAfter') IS NULL OR julianday(last_reviewed_at)>julianday(json_extract(?18,'$.reviewedAfter')))
        AND (json_extract(?18,'$.reviewedBefore') IS NULL OR julianday(last_reviewed_at)<julianday(json_extract(?18,'$.reviewedBefore')))
        AND (json_extract(?18,'$.lastReviewedBy') IS NULL OR last_reviewer=json_extract(?18,'$.lastReviewedBy'))
        AND (json_extract(?18,'$.comment') IS NULL OR instr(lower(coalesce(s.sticky_comment,'')),lower(json_extract(?18,'$.comment')))>0)
        AND (json_extract(?18,'$.minStrikeCount') IS NULL OR active_strikes>=cast(json_extract(?18,'$.minStrikeCount') AS INTEGER))
        AND (json_extract(?18,'$.appealed') IS NULL OR (json_extract(?18,'$.appealed')='true')=EXISTS(
          SELECT 1 FROM forum_reports r WHERE coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did'))=i.subject_key AND r.reason_type='com.atproto.moderation.defs#reasonAppeal' AND r.status IN ('open','reviewing')))
        ORDER BY {order} {direction},i.id {direction} LIMIT ?10 OFFSET ?11");
        let td = match one("takendown") {
            None => None,
            Some("true") => Some(1),
            Some("false") => Some(0),
            _ => return reply(o, json!({"error":"InvalidRequest"}), 400),
        };
        // A sentinel keeps the optional takedown predicate independent of D1 null bindings.
        let sql = sql.replace(
            "(?7 IS NULL OR coalesce(t.takedown,0)=?7)",
            "(?7=-1 OR coalesce(t.takedown,0)=?7)",
        );
        let min = one("minPriorityScore")
            .unwrap_or("0")
            .parse::<i32>()
            .unwrap_or(-1);
        if !(0..=100).contains(&min) {
            return reply(o, json!({"error":"InvalidRequest"}), 400);
        }
        let excluded = json!(many("ignoreSubjects")).to_string();
        let rows = db
            .prepare(&sql)
            .bind_refs([
                &D1Type::Text(subject),
                &D1Type::Integer(i32::from(all)),
                &D1Type::Text(typ),
                &D1Type::Integer(i32::from(include && !muted)),
                &D1Type::Integer(i32::from(muted)),
                &D1Type::Text(review),
                &D1Type::Integer(td.unwrap_or(-1)),
                &D1Type::Integer(min),
                &D1Type::Text(&excluded),
                &D1Type::Integer(limit + 1),
                &D1Type::Integer(cursor),
                &D1Type::Text(&tags),
                &D1Type::Text(&exclude_tags),
                &D1Type::Text(&collections),
                &D1Type::Integer(queue_count),
                &D1Type::Integer(queue_index),
                &D1Type::Integer(seed as i32),
                &D1Type::Text(&dates),
            ])?
            .all()
            .await?
            .results::<Status>()?;
        let more = rows.len() > limit as usize;
        let mut v = json!({"subjectStatuses":rows.into_iter().take(limit as usize).filter_map(status_view).collect::<Vec<_>>()});
        if more {
            v["cursor"] = json!((cursor + limit).to_string());
        }
        return reply(o, v, 200);
    }
    reply(o, json!({"error":"InvalidRequest"}), 400)
}

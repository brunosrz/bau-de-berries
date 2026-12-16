//! Verifications are signed records in the issuing administrator's repository.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Verification {
    uri: String,
    issuer: String,
    subject: String,
    handle: String,
    display_name: String,
    created_at: String,
    revoked_at: Option<String>,
    revoked_by: Option<String>,
    revoke_reason: Option<String>,
}
fn view(v: Verification) -> Value {
    let mut out = json!({"uri":v.uri,"issuer":v.issuer,"subject":v.subject,"handle":v.handle,
        "displayName":v.display_name,"createdAt":v.created_at});
    if let Some(x) = v.revoked_at {
        out["revokedAt"] = json!(x);
    }
    if let Some(x) = v.revoked_by {
        out["revokedBy"] = json!(x);
    }
    if let Some(x) = v.revoke_reason {
        out["revokeReason"] = json!(x);
    }
    out
}

/// Only current site administrators are trusted issuers. A changed subject
/// handle or display name invalidates the corresponding verification.
pub(super) async fn attach(env: &Env, profile: &mut Value) -> Result<()> {
    let Some(did) = profile["did"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    let handle = profile["handle"].as_str().unwrap_or("").to_owned();
    let name = profile["displayName"].as_str().unwrap_or("").to_owned();
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Badge {
        uri: String,
        issuer: String,
        handle: String,
        display_name: String,
        created_at: String,
        issuer_handle: String,
        issuer_name: String,
    }
    let rows=db.prepare("SELECT v.uri,v.issuer,v.handle,v.display_name,v.created_at,a.handle issuer_handle,a.display_name issuer_name
      FROM ozone_verifications v JOIN forum_accounts a ON a.atproto_did=v.issuer AND a.status='active'
      JOIN site_account_roles role ON role.account_id=a.id AND role.role_key='site_admin'
      JOIN atproto_visible_repo_records r ON r.account_id=a.id AND r.collection='app.bsky.graph.verification'
        AND v.uri='at://' || a.atproto_did || '/app.bsky.graph.verification/' || r.rkey
        AND json_extract(r.value_json,'$.subject')=v.subject AND json_extract(r.value_json,'$.handle')=v.handle
        AND json_extract(r.value_json,'$.displayName')=v.display_name
      WHERE v.subject=?1 AND v.revoked_at IS NULL AND (role.expires_at IS NULL OR role.expires_at>CURRENT_TIMESTAMP)
      ORDER BY v.created_at DESC")
        .bind_refs([&D1Type::Text(&did)])?.all().await?.results::<Badge>()?;
    let trusted=db.prepare("SELECT 1 AS found FROM forum_accounts a JOIN site_account_roles r ON r.account_id=a.id
      WHERE a.atproto_did=?1 AND a.status='active' AND r.role_key='site_admin' AND (r.expires_at IS NULL OR r.expires_at>CURRENT_TIMESTAMP)")
      .bind_refs([&D1Type::Text(&did)])?.first::<i32>(Some("found")).await?.is_some();
    let mut valid = false;
    let mut badges = Vec::new();
    for row in rows {
        let matches = row.handle == handle && row.display_name == name;
        valid |= matches;
        badges.push(json!({"uri":row.uri,"issuer":row.issuer,"isValid":matches,"createdAt":row.created_at,
            "issuerHandle":format!("{}.social.baudeberries.com",row.issuer_handle),"issuerDisplayName":row.issuer_name}));
    }
    let status = if valid {
        "valid"
    } else if badges.is_empty() {
        "none"
    } else {
        "invalid"
    };
    profile["verification"] = json!({"verifications":badges,
        "verifiedStatus":status,
        "trustedVerifierStatus":if trusted {"valid"} else {"none"}});
    Ok(())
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
        return super::api_preflight(o, "GET, POST, OPTIONS");
    }
    let list = method == "listVerifications";
    if req.method() != if list { Method::Get } else { Method::Post } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&req, env).await {
        return reply(json!({"error":"RateLimitExceeded"}), 429);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.privileged != 1 || actor.app_password_id.is_some() || actor.status != "active" {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let db = env.d1("DB")?;
    let (roles, _) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    if !roles.contains(&crate::authorization::SiteRole::SiteAdmin) {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    if list {
        let params: Vec<_> = req.url()?.query_pairs().into_owned().collect();
        let one = |key: &str| {
            params
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
                .unwrap_or("")
        };
        let limit = one("limit").parse::<i32>().unwrap_or(50);
        let offset = if one("cursor").is_empty() {
            0
        } else {
            one("cursor").parse::<i32>().unwrap_or(-1)
        };
        if !(1..=100).contains(&limit)
            || !(0..=1000000).contains(&offset)
            || !matches!(one("sortDirection"), "" | "asc" | "desc")
            || !matches!(one("isRevoked"), "" | "true" | "false")
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let order = if one("sortDirection") == "asc" {
            "ASC"
        } else {
            "DESC"
        };
        let issuers: Vec<_> = params
            .iter()
            .filter(|(k, _)| k == "issuers")
            .map(|(_, v)| v)
            .collect();
        let subjects: Vec<_> = params
            .iter()
            .filter(|(k, _)| k == "subjects")
            .map(|(_, v)| v)
            .collect();
        if issuers.len() > 100 || subjects.len() > 100 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let issuers = serde_json::to_string(&issuers).unwrap_or_default();
        let subjects = serde_json::to_string(&subjects).unwrap_or_default();
        let sql = format!(
            "SELECT * FROM ozone_verifications WHERE
          (?1='' OR created_at>=?1) AND (?2='' OR created_at<?2) AND
          (?3='[]' OR issuer IN (SELECT value FROM json_each(?3))) AND
          (?4='[]' OR subject IN (SELECT value FROM json_each(?4))) AND
          (?5='' OR (?5='true' AND revoked_at IS NOT NULL) OR (?5='false' AND revoked_at IS NULL))
          ORDER BY created_at {order},uri {order} LIMIT ?6 OFFSET ?7"
        );
        let rows = db
            .prepare(&sql)
            .bind_refs([
                &D1Type::Text(one("createdAfter")),
                &D1Type::Text(one("createdBefore")),
                &D1Type::Text(&issuers),
                &D1Type::Text(&subjects),
                &D1Type::Text(one("isRevoked")),
                &D1Type::Integer(limit + 1),
                &D1Type::Integer(offset),
            ])?
            .all()
            .await?
            .results::<Verification>()?;
        let more = rows.len() > limit as usize;
        let mut out = json!({"verifications":rows.into_iter().take(limit as usize).map(view).collect::<Vec<_>>()});
        if more {
            out["cursor"] = json!((offset + limit).to_string());
        }
        return reply(out, 200);
    }
    let bytes = req.bytes().await?;
    if bytes.len() > 262144 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let now = worker::Date::now().as_millis();
    let timestamp = chrono::DateTime::from_timestamp_millis(now as i64)
        .ok_or_else(|| worker::Error::RustError("Invalid clock".into()))?
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut writes = Vec::new();
    let mut extra = Vec::new();
    let mut output = json!({});
    if method == "grantVerifications" {
        let Some(items) = input["verifications"].as_array().filter(|a| a.len() <= 100) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let mut granted = Vec::new();
        let mut failed = Vec::new();
        let mut previous = String::new();
        let mut seen = std::collections::BTreeSet::new();
        for item in items {
            let subject = item["subject"].as_str().unwrap_or("");
            let failure = |message: &str| json!({"subject":subject,"error":message});
            if crate::atproto_data::document_url(subject).is_none()
                || !seen.insert(subject.to_owned())
            {
                failed.push(failure("Invalid or duplicate subject"));
                continue;
            }
            let profile = if let Some(p) = super::load_atproto_profile(env, subject).await? {
                Some(super::atproto_profile_view(&p))
            } else {
                super::atproto_federation::profile_view(env, subject).await?
            };
            let Some(profile) = profile else {
                failed.push(failure("Subject not found"));
                continue;
            };
            if profile["handle"] != item["handle"]
                || profile["displayName"] != item["displayName"]
                || item.get("createdAt").is_some_and(|v| {
                    v.as_str()
                        .is_none_or(|s| chrono::DateTime::parse_from_rfc3339(s).is_err())
                })
            {
                failed.push(failure("Profile or timestamp mismatch"));
                continue;
            }
            let exists=db.prepare("SELECT uri FROM ozone_verifications WHERE issuer=?1 AND subject=?2 AND revoked_at IS NULL")
                .bind_refs([&D1Type::Text(&actor.atproto_did),&D1Type::Text(subject)])?.first::<String>(Some("uri")).await?;
            if exists.is_some() {
                failed.push(failure("Already verified"));
                continue;
            }
            let Some(rkey) = super::atproto_records_worker::tid(now * 1000, &previous, 0) else {
                return reply(json!({"error":"InternalServerError"}), 500);
            };
            previous = rkey.clone();
            let created = item["createdAt"].as_str().unwrap_or(&timestamp);
            let uri = format!(
                "at://{}/app.bsky.graph.verification/{rkey}",
                actor.atproto_did
            );
            let record = json!({"$type":"app.bsky.graph.verification","subject":subject,
                "handle":item["handle"],"displayName":item["displayName"],"createdAt":created});
            writes.push(json!({"$type":"com.atproto.repo.applyWrites#create","collection":"app.bsky.graph.verification","rkey":rkey,"value":record}));
            granted.push(json!({"uri":uri,"issuer":actor.atproto_did,"subject":subject,"handle":item["handle"],
                "displayName":item["displayName"],"createdAt":created}));
        }
        let encoded = serde_json::to_string(&granted).unwrap_or_default();
        extra.push(db.prepare("INSERT INTO ozone_verifications(uri,issuer,subject,handle,display_name,created_at)
          SELECT json_extract(value,'$.uri'),json_extract(value,'$.issuer'),json_extract(value,'$.subject'),
          json_extract(value,'$.handle'),json_extract(value,'$.displayName'),json_extract(value,'$.createdAt') FROM json_each(?1)")
          .bind_refs([&D1Type::Text(&encoded)])?);
        output = json!({"verifications":granted,"failedVerifications":failed});
    } else {
        let Some(uris) = input["uris"].as_array().filter(|a| a.len() <= 100) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let reason = input["revokeReason"].as_str().unwrap_or("");
        if reason.len() > 1000 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let mut revoked = Vec::new();
        let mut failed = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for uri in uris {
            let Some(uri) = uri.as_str() else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            let Some(path) = uri
                .strip_prefix(&format!(
                    "at://{}/app.bsky.graph.verification/",
                    actor.atproto_did
                ))
                .filter(|p| crate::atproto_data::valid_rkey(p))
            else {
                failed.push(json!({"uri":uri,"error":"Not issued by this account"}));
                continue;
            };
            if !seen.insert(uri.to_owned()) {
                failed.push(json!({"uri":uri,"error":"Duplicate"}));
                continue;
            }
            let exists=db.prepare("SELECT uri FROM ozone_verifications WHERE uri=?1 AND issuer=?2 AND revoked_at IS NULL")
                .bind_refs([&D1Type::Text(uri),&D1Type::Text(&actor.atproto_did)])?.first::<String>(Some("uri")).await?;
            if exists.is_none() {
                failed.push(json!({"uri":uri,"error":"Verification not found"}));
                continue;
            }
            writes.push(json!({"$type":"com.atproto.repo.applyWrites#delete","collection":"app.bsky.graph.verification","rkey":path}));
            revoked.push(uri.to_owned());
        }
        let encoded = serde_json::to_string(&revoked).unwrap_or_default();
        extra.push(db.prepare("UPDATE ozone_verifications SET revoked_at=?1,revoked_by=?2,revoke_reason=NULLIF(?3,'')
          WHERE uri IN (SELECT value FROM json_each(?4)) AND issuer=?2 AND revoked_at IS NULL")
          .bind_refs([&D1Type::Text(&timestamp),&D1Type::Text(&actor.atproto_did),&D1Type::Text(reason),&D1Type::Text(&encoded)])?);
        output = json!({"revokedVerifications":revoked,"failedRevocations":failed});
    }
    if writes.is_empty() {
        return reply(output, 200);
    }
    let result = super::atproto_records_worker::write_records(
        env,
        &actor.account_id,
        &actor.atproto_did,
        json!({}),
        writes,
        "applyWrites",
        o,
        extra,
    )
    .await?;
    if result.status_code() >= 400 {
        return Ok(result);
    }
    reply(output, 200)
}

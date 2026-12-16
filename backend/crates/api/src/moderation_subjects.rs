//! Administrative moderation of local repositories, records and blobs.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

pub(super) fn subject_key(subject: &Value) -> Option<(String, &'static str)> {
    if let (Some(uri), Some(cid)) = (subject["uri"].as_str(), subject["cid"].as_str()) {
        crate::atproto_data::parse_at_uri(uri).ok()?;
        cid.parse::<cid::Cid>().ok()?;
        if subject.get("did").is_some()
            || subject
                .get("$type")
                .is_some_and(|t| t != "com.atproto.repo.strongRef")
        {
            return None;
        }
        return Some((uri.to_owned(), "record"));
    }
    let did = subject["did"].as_str()?;
    if !did.starts_with("did:")
        || did.len() > 2048
        || did.contains(char::is_whitespace)
        || did.contains('#')
    {
        return None;
    }
    if let Some(cid) = subject["cid"].as_str() {
        let parsed = cid.parse::<cid::Cid>().ok()?;
        if parsed.codec() != 0x55
            || subject
                .get("$type")
                .is_some_and(|t| t != "com.atproto.admin.defs#repoBlobRef")
        {
            return None;
        }
        return Some((format!("{did}#{cid}"), "blob"));
    }
    if subject
        .get("$type")
        .is_some_and(|t| t != "com.atproto.admin.defs#repoRef")
    {
        return None;
    }
    Some((did.to_owned(), "account"))
}

fn attr(value: Option<&Value>) -> Option<(i32, String)> {
    let value = value?;
    let applied = i32::from(value["applied"].as_bool()?);
    let reference = match value.get("ref") {
        None => String::new(),
        Some(v) => v.as_str().filter(|s| s.len() <= 2048)?.to_owned(),
    };
    Some((applied, reference))
}

#[derive(Deserialize)]
struct Status {
    subject_json: String,
    takedown: i32,
    takedown_ref: Option<String>,
    deactivated: i32,
    deactivated_ref: Option<String>,
}

fn response(subject: Value, status: Option<Status>, update: bool) -> Result<Response> {
    let mut result = json!({"subject":subject});
    if let Some(status) = status {
        let mut takedown = json!({"applied":status.takedown != 0});
        if let Some(r) = status.takedown_ref {
            takedown["ref"] = json!(r);
        }
        result["takedown"] = takedown;
        if !update {
            let mut deactivated = json!({"applied":status.deactivated != 0});
            if let Some(r) = status.deactivated_ref {
                deactivated["ref"] = json!(r);
            }
            result["deactivated"] = deactivated;
        }
    }
    Response::from_json(&result)
}

pub(super) async fn handle(mut request: Request, env: &Env, update: bool) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if request.method() != if update { Method::Post } else { Method::Get } {
        return error("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return error("Forbidden", 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let principal = crate::authorization::SubjectAttributes {
        account_id: actor.account_id.clone(),
        active: true,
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
        return error("Forbidden", 403);
    }
    let input: Value = if update {
        let bytes = request.bytes().await?;
        if bytes.len() > 16384 {
            return error("InvalidRequest", 400);
        }
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => return error("InvalidRequest", 400),
        }
    } else {
        let p: std::collections::BTreeMap<_, _> =
            request.url()?.query_pairs().into_owned().collect();
        match (p.get("did"), p.get("uri"), p.get("blob")) {
            (Some(did), None, None) => json!({"did":did,"$type":"com.atproto.admin.defs#repoRef"}),
            (Some(did), None, Some(cid)) => {
                json!({"did":did,"cid":cid,"$type":"com.atproto.admin.defs#repoBlobRef"})
            }
            (None, Some(uri), None) => {
                // Resolve the current CID from the repository below.
                let Ok(parsed) = crate::atproto_data::parse_at_uri(uri) else {
                    return error("InvalidRequest", 400);
                };
                #[derive(Deserialize)]
                struct CidRow {
                    cid: String,
                }
                let row = db.prepare("SELECT r.cid FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE a.atproto_did=?1 AND r.collection=?2 AND r.rkey=?3")
                    .bind_refs([&D1Type::Text(&parsed.authority),&D1Type::Text(&parsed.collection),&D1Type::Text(&parsed.rkey)])?.first::<CidRow>(None).await?;
                let Some(row) = row else {
                    return error("SubjectNotFound", 400);
                };
                json!({"$type":"com.atproto.repo.strongRef","uri":uri,"cid":row.cid})
            }
            _ => return error("InvalidRequest", 400),
        }
    };
    let subject = if update {
        input["subject"].clone()
    } else {
        input.clone()
    };
    let Some((key, kind)) = subject_key(&subject) else {
        return error("InvalidRequest", 400);
    };
    if kind == "account"
        && !crate::authorization::authorize(
            &principal,
            crate::authorization::Action::ManageAccountCredentials,
            None,
            None,
        )
        .allowed
    {
        return error("Forbidden", 403);
    }
    if update {
        let takedown = if input.get("takedown").is_some() {
            match attr(input.get("takedown")) {
                Some(v) => Some(v),
                None => return error("InvalidRequest", 400),
            }
        } else {
            None
        };
        let deactivated = if input.get("deactivated").is_some() {
            match attr(input.get("deactivated")) {
                Some(v) => Some(v),
                None => return error("InvalidRequest", 400),
            }
        } else {
            None
        };
        if (takedown.is_none() && deactivated.is_none())
            || (deactivated.is_some() && kind != "account")
        {
            return error("InvalidRequest", 400);
        }
        if let Err((name, status)) = apply_status(
            &db,
            &actor.account_id,
            &actor.atproto_did,
            &subject,
            takedown,
            deactivated,
        )
        .await?
        {
            return error(name, status);
        }
    }
    let status = db.prepare("SELECT subject_json,takedown,takedown_ref,deactivated,deactivated_ref FROM atproto_subject_status WHERE subject_key=?1")
        .bind_refs([&D1Type::Text(&key)])?.first::<Status>(None).await?;
    let subject = status
        .as_ref()
        .and_then(|s| serde_json::from_str(&s.subject_json).ok())
        .unwrap_or(subject);
    super::api_cors_response(response(subject, status, update)?, origin.as_deref())
}

pub(super) async fn apply_status(
    db: &worker::D1Database,
    actor_id: &str,
    actor_did: &str,
    subject: &Value,
    takedown: Option<(i32, String)>,
    deactivated: Option<(i32, String)>,
) -> Result<std::result::Result<(), (&'static str, u16)>> {
    let Some((key, kind)) = subject_key(subject) else {
        return Ok(Err(("InvalidRequest", 400)));
    };
    // Resource ownership is resolved exclusively against the local PDS.
    let did = if kind == "record" {
        crate::atproto_data::parse_at_uri(&key)
            .ok()
            .map(|v| v.authority)
            .unwrap_or_default()
    } else {
        subject["did"].as_str().unwrap_or("").to_owned()
    };
    #[derive(Deserialize)]
    struct Account {
        id: String,
        status: String,
    }
    let account = db
        .prepare("SELECT id,status FROM forum_accounts WHERE atproto_did=?1")
        .bind_refs([&D1Type::Text(&did)])?
        .first::<Account>(None)
        .await?;
    let Some(account) = account else {
        return Ok(Err(("SubjectNotFound", 400)));
    };
    if kind == "record" {
        let parsed = crate::atproto_data::parse_at_uri(&key).unwrap();
        let found = db.prepare("SELECT 1 AS found FROM atproto_repo_records WHERE account_id=?1 AND collection=?2 AND rkey=?3 AND cid=?4")
                .bind_refs([&D1Type::Text(&account.id),&D1Type::Text(&parsed.collection),&D1Type::Text(&parsed.rkey),&D1Type::Text(subject["cid"].as_str().unwrap_or(""))])?.first::<Value>(None).await?;
        if found.is_none() {
            return Ok(Err(("SubjectNotFound", 400)));
        }
    } else if kind == "blob" {
        let found = db
            .prepare("SELECT 1 AS found FROM atproto_blobs WHERE account_id=?1 AND cid=?2")
            .bind_refs([
                &D1Type::Text(&account.id),
                &D1Type::Text(subject["cid"].as_str().unwrap_or("")),
            ])?
            .first::<Value>(None)
            .await?;
        if found.is_none() {
            return Ok(Err(("SubjectNotFound", 400)));
        }
    }
    if kind == "account" {
        let protected = db.prepare("SELECT 1 AS found FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin' AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP)")
            .bind_refs([&D1Type::Text(&account.id)])?.first::<i32>(Some("found")).await?.is_some();
        let actor_is_site_admin = db.prepare("SELECT 1 AS found FROM site_account_roles WHERE account_id=?1 AND role_key='site_admin' AND (expires_at IS NULL OR expires_at>CURRENT_TIMESTAMP)")
            .bind_refs([&D1Type::Text(actor_id)])?.first::<i32>(Some("found")).await?.is_some();
        if protected && !actor_is_site_admin {
            return Ok(Err(("Forbidden", 403)));
        }
    }
    if kind == "account" && did == actor_did {
        return Ok(Err(("Forbidden", 403)));
    }
    if kind == "account" && account.status == "closed" {
        return Ok(Err(("Forbidden", 403)));
    }
    let sj = subject.to_string();
    let td = takedown.as_ref().map_or(-1, |v| v.0);
    let tr = takedown.as_ref().map_or("", |v| v.1.as_str());
    let dd = deactivated.as_ref().map_or(-1, |v| v.0);
    let dr = deactivated.as_ref().map_or("", |v| v.1.as_str());
    let audit = uuid::Uuid::new_v4().to_string();
    let mut statements = vec![db.prepare("INSERT INTO atproto_subject_status(subject_key,subject_json,takedown,takedown_ref,deactivated,deactivated_ref,updated_by) VALUES (?1,?2,max(?3,0),nullif(?4,''),max(?5,0),nullif(?6,''),?7) ON CONFLICT(subject_key) DO UPDATE SET subject_json=excluded.subject_json,takedown=CASE WHEN ?3<0 THEN takedown ELSE ?3 END,takedown_ref=CASE WHEN ?3<0 THEN takedown_ref ELSE nullif(?4,'') END,deactivated=CASE WHEN ?5<0 THEN deactivated ELSE ?5 END,deactivated_ref=CASE WHEN ?5<0 THEN deactivated_ref ELSE nullif(?6,'') END,updated_by=?7,updated_at=CURRENT_TIMESTAMP")
          .bind_refs([&D1Type::Text(&key),&D1Type::Text(&sj),&D1Type::Integer(td),&D1Type::Text(tr),&D1Type::Integer(dd),&D1Type::Text(dr),&D1Type::Text(actor_id)])?];
    if kind == "account" {
        statements.push(db.prepare("INSERT OR IGNORE INTO atproto_moderation_visibility SELECT ?1,'account',id,status FROM forum_accounts WHERE id=?2 AND status='active' AND EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?1 AND (takedown=1 OR deactivated=1))").bind_refs([&D1Type::Text(&key),&D1Type::Text(&account.id)])?);
        statements.push(db.prepare("UPDATE forum_accounts SET status='suspended' WHERE id=?2 AND EXISTS(SELECT 1 FROM atproto_moderation_visibility WHERE subject_key=?1 AND resource_kind='account' AND resource_id=?2) AND EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?1 AND (takedown=1 OR deactivated=1))").bind_refs([&D1Type::Text(&key),&D1Type::Text(&account.id)])?);
        statements.push(db.prepare("DELETE FROM forum_sessions WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?2 AND (takedown=1 OR deactivated=1))").bind_refs([&D1Type::Text(&account.id),&D1Type::Text(&key)])?);
        statements.push(db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?2 AND (takedown=1 OR deactivated=1))").bind_refs([&D1Type::Text(&account.id),&D1Type::Text(&key)])?);
        statements.push(db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?2 AND (takedown=1 OR deactivated=1))").bind_refs([&D1Type::Text(&account.id),&D1Type::Text(&key)])?);
        statements.push(db.prepare("UPDATE forum_accounts SET status='active' WHERE id=?2 AND status='suspended' AND EXISTS(SELECT 1 FROM atproto_moderation_visibility WHERE subject_key=?1 AND resource_kind='account' AND resource_id=?2) AND NOT EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?1 AND (takedown=1 OR deactivated=1))").bind_refs([&D1Type::Text(&key),&D1Type::Text(&account.id)])?);
    }
    statements.push(db.prepare("INSERT INTO atproto_admin_audit(id,actor_account_id,target_did,action) VALUES (?1,?2,?3,'updateSubjectStatus')").bind_refs([&D1Type::Text(&audit),&D1Type::Text(actor_id),&D1Type::Text(&key)])?);
    db.batch(statements).await?;
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::{attr, subject_key};
    use serde_json::json;

    #[test]
    fn subject_keys_distinguish_accounts_and_reject_conflicting_types() {
        assert_eq!(
            subject_key(&json!({"did":"did:plc:alice"})),
            Some(("did:plc:alice".into(), "account"))
        );
        for subject in [
            json!({}),
            json!({"did":"not-a-did"}),
            json!({"did":"did:plc:alice#fragment"}),
            json!({"did":"did:plc:alice other"}),
            json!({"did":"did:plc:alice","$type":"wrong"}),
            json!({"uri":"at://invalid","cid":"invalid"}),
            json!({"did":"did:plc:alice","cid":"invalid"}),
        ] {
            assert!(subject_key(&subject).is_none(), "{subject}");
        }
    }

    #[test]
    fn moderation_attributes_require_boolean_and_bounded_reference() {
        assert_eq!(attr(None), None);
        assert_eq!(
            attr(Some(&json!({"applied":true}))),
            Some((1, String::new()))
        );
        assert_eq!(
            attr(Some(&json!({"applied":false,"ref":"case-1"}))),
            Some((0, "case-1".into()))
        );
        assert_eq!(attr(Some(&json!({"applied":"true"}))), None);
        assert_eq!(attr(Some(&json!({"applied":true,"ref":42}))), None);
        assert_eq!(
            attr(Some(&json!({"applied":true,"ref":"x".repeat(2049)}))),
            None
        );
    }
}

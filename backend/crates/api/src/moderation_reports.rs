//! Shared moderation report intake for native and XRPC clients.
use super::{atproto_session_from_token, bearer_token, is_local, rate_limit_allowed};
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

fn valid_chat_subject(subject: &Value) -> bool {
    subject["$type"] == "chat.bsky.convo.defs#messageRef"
        && subject["did"]
            .as_str()
            .is_some_and(|d| crate::atproto_data::document_url(d).is_some())
        && ["convoId", "messageId"].iter().all(|k| {
            subject[*k].as_str().is_some_and(|s| {
                !s.is_empty()
                    && s.len() <= 256
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            })
        })
}

pub(super) fn valid_subject(subject: &Value) -> bool {
    if let Some(did) = subject["did"].as_str() {
        return did.starts_with("did:")
            && did.len() <= 2048
            && !did.contains(char::is_whitespace)
            && subject.get("uri").is_none()
            && subject
                .get("$type")
                .is_none_or(|v| v == "com.atproto.admin.defs#repoRef");
    }
    let (Some(uri), Some(cid)) = (subject["uri"].as_str(), subject["cid"].as_str()) else {
        return false;
    };
    crate::atproto_data::parse_at_uri(uri).is_ok()
        && cid.parse::<cid::Cid>().is_ok()
        && subject
            .get("$type")
            .is_none_or(|v| v == "com.atproto.repo.strongRef")
}

pub(super) async fn create(mut request: Request, env: &Env) -> Result<Response> {
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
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
    let bytes = request.bytes().await?;
    if bytes.len() > 32768 {
        return error("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(reason_type) = input["reasonType"].as_str().filter(|v| {
        (v.starts_with("com.atproto.moderation.defs#reason")
            || v.starts_with("tools.ozone.report.defs#reason"))
            && v.len() <= 128
            && v.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'#'))
    }) else {
        return error("InvalidRequest", 400);
    };
    let subject = &input["subject"];
    if !valid_subject(subject) && !valid_chat_subject(subject) {
        return error("InvalidRequest", 400);
    }
    let reason = match input.get("reason") {
        None | Some(Value::Null) => None,
        Some(v) => match v
            .as_str()
            .filter(|v| v.len() <= 20000 && v.chars().count() <= 2000)
        {
            Some(v) => Some(v),
            None => return error("InvalidRequest", 400),
        },
    };
    let tool = input.get("modTool").filter(|v| !v.is_null());
    if tool.is_some_and(|v| {
        v["name"]
            .as_str()
            .is_none_or(|n| n.is_empty() || n.len() > 256)
    }) {
        return error("InvalidRequest", 400);
    }
    if subject["$type"] == "chat.bsky.convo.defs#messageRef" {
        // Only a participant can report a message, and the claimed author must match.
        let found = env
            .d1("DB")?
            .prepare(
                "SELECT m.id FROM atproto_chat_messages m
            JOIN forum_accounts a ON a.id=m.sender_id
            JOIN atproto_chat_members member ON member.convo_id=m.convo_id
            WHERE m.id=?1 AND m.convo_id=?2 AND a.atproto_did=?3
              AND member.account_id=?4 AND member.status<>'left'",
            )
            .bind_refs(&[
                D1Type::Text(subject["messageId"].as_str().unwrap_or_default()),
                D1Type::Text(subject["convoId"].as_str().unwrap_or_default()),
                D1Type::Text(subject["did"].as_str().unwrap_or_default()),
                D1Type::Text(&actor.account_id),
            ])?
            .first::<String>(Some("id"))
            .await?;
        if found.is_none() {
            return error("InvalidSubject", 400);
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let subject_json = subject.to_string();
    let tool_json = tool.map(Value::to_string).unwrap_or_default();
    let db = env.d1("DB")?;
    // Native reports and protocol reports enter the same review queue.
    db.prepare("INSERT INTO forum_reports (id, reporter_account_id, subject_json, reason_type, reason, mod_tool_json) VALUES (?1,?2,?3,?4,NULLIF(?5,''),NULLIF(?6,''))")
        .bind_refs([&D1Type::Text(&id), &D1Type::Text(&actor.account_id), &D1Type::Text(&subject_json),
            &D1Type::Text(reason_type), &D1Type::Text(reason.unwrap_or("")), &D1Type::Text(&tool_json)])?.run().await?;
    #[derive(serde::Deserialize)]
    struct Report {
        report_number: i64,
        created_at: String,
    }
    let report = db.prepare("SELECT report_number, strftime('%Y-%m-%dT%H:%M:%fZ', created_at) AS created_at FROM forum_reports WHERE id = ?1")
        .bind_refs([&D1Type::Text(&id)])?.first::<Report>(None).await?
        .ok_or_else(|| worker::Error::RustError("Report missing".into()))?;
    let mut result = json!({"id":report.report_number,"reasonType":reason_type,"subject":subject,
        "reportedBy":actor.atproto_did,"createdAt":report.created_at});
    if let Some(reason) = reason {
        result["reason"] = json!(reason);
    }
    Ok(Response::from_json(&result)?)
}

pub(super) async fn review(mut request: Request, env: &Env, path: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, PATCH, OPTIONS");
    }
    let Some(user) = super::authenticated_user(&request, env).await? else {
        return super::api_error(origin.as_deref(), 401, "UNAUTHENTICATED", "entre na conta");
    };
    if !super::authorize_user(
        &user,
        crate::authorization::Action::ManageReports,
        None,
        None,
    ) {
        return super::api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let db = env.d1("DB")?;
    let base = "/site/admin/moderation/reports";
    let result = if path == base && request.method() == Method::Get {
        let url = request.url()?;
        let cursor = url
            .query_pairs()
            .find(|(k, _)| k == "cursor")
            .map(|(_, v)| v.into_owned());
        let before = match cursor.as_deref() {
            Some(v) => match v.parse::<i32>() {
                Ok(n) if n > 0 => n,
                _ => {
                    return super::api_error(
                        origin.as_deref(),
                        400,
                        "INVALID_CURSOR",
                        "cursor inválido",
                    );
                }
            },
            None => i32::MAX,
        };
        #[derive(serde::Deserialize)]
        struct Row {
            report_number: i64,
            subject_json: Option<String>,
            reason_type: String,
            reason: Option<String>,
            status: String,
            created_at: String,
            reviewed_at: Option<String>,
        }
        let rows = db.prepare("SELECT report_number, subject_json, reason_type, reason, status, created_at, reviewed_at FROM forum_reports WHERE report_number < ?1 ORDER BY report_number DESC LIMIT 51")
            .bind_refs([&D1Type::Integer(before)])?.all().await?.results::<Row>()?;
        let more = rows.len() > 50;
        let cursor = if more {
            rows.get(49).map(|r| r.report_number.to_string())
        } else {
            None
        };
        let items: Vec<_> = rows.into_iter().take(50).map(|r| json!({
            "id":r.report_number, "subject":r.subject_json.and_then(|v| serde_json::from_str::<Value>(&v).ok()),
            "reasonType":r.reason_type, "reason":r.reason, "status":r.status,
            "createdAt":r.created_at, "reviewedAt":r.reviewed_at
        })).collect();
        json!({"reports":items,"cursor":cursor})
    } else if let Some(id) = path
        .strip_prefix(&format!("{base}/"))
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|v| *v > 0 && request.method() == Method::Patch)
    {
        if !super::csrf_is_valid(&request, &user)? {
            return super::api_error(origin.as_deref(), 403, "CSRF_INVALID", "sessão inválida");
        }
        let bytes = request.bytes().await?;
        let input = if bytes.len() <= 1024 {
            serde_json::from_slice::<Value>(&bytes).ok()
        } else {
            None
        };
        let Some(status) = input
            .as_ref()
            .and_then(|v| v["status"].as_str())
            .filter(|v| matches!(*v, "open" | "reviewing" | "resolved" | "dismissed"))
        else {
            return super::api_error(origin.as_deref(), 400, "INVALID_INPUT", "status inválido");
        };
        let update = db.prepare("UPDATE forum_reports SET status = ?2, reviewed_by = ?3, reviewed_at = CURRENT_TIMESTAMP WHERE report_number = ?1")
            .bind_refs([&D1Type::Integer(id), &D1Type::Text(status), &D1Type::Text(&user.account.id)])?.run().await?;
        if update.meta()?.and_then(|m| m.changes).unwrap_or(0) == 0 {
            return super::api_error(
                origin.as_deref(),
                404,
                "NOT_FOUND",
                "denúncia não encontrada",
            );
        }
        json!({"id":id,"status":status})
    } else {
        return super::api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    };
    let mut response = Response::from_json(&result)?;
    super::api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::{valid_chat_subject, valid_subject};
    use serde_json::json;

    #[test]
    fn report_subjects_validate_identity_and_message_boundaries() {
        assert!(valid_subject(&json!({"did":"did:plc:alice"})));
        assert!(!valid_subject(
            &json!({"did":"did:plc:alice","uri":"at://x"})
        ));
        assert!(!valid_subject(
            &json!({"did":"did:plc:alice","$type":"wrong"})
        ));
        assert!(!valid_subject(
            &json!({"uri":"at://did:plc:alice/app.bsky.feed.post/key","cid":"bad"})
        ));
        let message = json!({"$type":"chat.bsky.convo.defs#messageRef","did":"did:plc:abcdefghijklmnopqrstuvwx","convoId":"abc-1","messageId":"msg_2"});
        assert!(valid_chat_subject(&message));
        for (key, value) in [
            ("did", json!("bad")),
            ("convoId", json!("")),
            ("messageId", json!("a/b")),
            ("messageId", json!("x".repeat(257))),
        ] {
            let mut invalid = message.clone();
            invalid[key] = value;
            assert!(!valid_chat_subject(&invalid), "{invalid}");
        }
    }
}

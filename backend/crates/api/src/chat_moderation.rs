//! Restricted aggregate chat statistics for moderation.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(mut req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let reply = |body: Value, status| {
        let mut response = super::api_cors_response(
            Response::from_json(&body)?.with_status(status),
            origin.as_deref(),
        )?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if req.method()
        != if method == "updateActorAccess" {
            Method::Post
        } else {
            Method::Get
        }
    {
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
    if method == "updateActorAccess" {
        let role = super::ozone_team::role(&db, &principal.account_id).await?;
        if role.as_deref() != Some("admin") {
            return reply(json!({"error":"Forbidden"}), 403);
        }
        let bytes = req.bytes().await?;
        if bytes.len() > 4096 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let Some(did) = input["actor"]
            .as_str()
            .filter(|d| crate::atproto_data::document_url(d).is_some())
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let Some(allowed) = input["allowAccess"].as_bool() else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let reference = match input.get("ref") {
            None => "",
            Some(v) => match v.as_str().filter(|s| s.len() <= 256) {
                Some(s) => s,
                None => return reply(json!({"error":"InvalidRequest"}), 400),
            },
        };
        let account = db
            .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1")
            .bind_refs([&D1Type::Text(did)])?
            .first::<String>(Some("id"))
            .await?;
        let Some(account) = account else {
            return reply(json!({"error":"AccountNotFound"}), 400);
        };
        db.prepare("INSERT INTO atproto_chat_actor_access(account_id,allowed,updated_by,reference) VALUES (?1,?2,?3,nullif(?4,''))
            ON CONFLICT(account_id) DO UPDATE SET allowed=excluded.allowed,updated_by=excluded.updated_by,
            reference=excluded.reference,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')")
            .bind_refs(&[D1Type::Text(&account),D1Type::Integer(i32::from(allowed)),
              D1Type::Text(&principal.account_id),D1Type::Text(reference)])?.run().await?;
        return reply(json!({}), 200);
    }
    if method == "getMessageContext" {
        let params: Vec<_> = req.url()?.query_pairs().into_owned().collect();
        let param = |key: &str| {
            params
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        let Some(message_id) = param("messageId").filter(|s| !s.is_empty() && s.len() <= 256)
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let convo = param("convoId").unwrap_or("");
        let count = |key: &str| -> Option<i64> {
            param(key)
                .map_or(Some(5), |v| v.parse::<i64>().ok())
                .filter(|v| *v >= 0)
        };
        let (Some(before), Some(after)) = (count("before"), count("after")) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        // Context access is restricted to reported messages. Triage cannot read private content.
        let team_role = super::ozone_team::role(&db, &principal.account_id).await?;
        if !matches!(team_role.as_deref(), Some("admin" | "moderator")) {
            return reply(json!({"error":"Forbidden"}), 403);
        }
        let reported = db.prepare("SELECT m.convo_id,m.seq FROM atproto_chat_messages m
            JOIN forum_accounts a ON a.id=m.sender_id
            WHERE m.id=?1 AND (?2='' OR m.convo_id=?2) AND EXISTS(
              SELECT 1 FROM forum_reports r WHERE json_extract(r.subject_json,'$.$type')='chat.bsky.convo.defs#messageRef'
              AND json_extract(r.subject_json,'$.messageId')=m.id
              AND json_extract(r.subject_json,'$.convoId')=m.convo_id
              AND json_extract(r.subject_json,'$.did')=a.atproto_did)")
          .bind_refs(&[D1Type::Text(message_id),D1Type::Text(convo)])?.first::<Value>(None).await?;
        let Some(reported) = reported else {
            return reply(json!({"error":"NoReportForMessage"}), 400);
        };
        let Some(convo_id) = reported["convo_id"].as_str() else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let seq = reported["seq"].as_i64().unwrap_or_default();
        let seq_key = seq.to_string();
        let rows = db.prepare("SELECT id FROM (
            SELECT id,seq FROM atproto_chat_messages WHERE convo_id=?1 AND seq<?2 ORDER BY seq DESC LIMIT ?3
          ) UNION ALL SELECT id FROM atproto_chat_messages WHERE convo_id=?1 AND seq=?2
          UNION ALL SELECT id FROM (SELECT id,seq FROM atproto_chat_messages WHERE convo_id=?1 AND seq>?2 ORDER BY seq ASC LIMIT ?4)")
          .bind_refs(&[D1Type::Text(convo_id),D1Type::Text(&seq_key),
            D1Type::Integer(before.min(5) as i32),D1Type::Integer(after.min(5) as i32)])?
          .all().await?.results::<Value>()?;
        let mut messages = Vec::new();
        for row in rows {
            if let Some(id) = row["id"].as_str() {
                if let Some(message) = super::social_chat::message(env, convo_id, id, "").await? {
                    messages.push(message);
                }
            }
        }
        return reply(json!({"messages":messages}), 200);
    }
    if method != "getActorMetadata" {
        let params: Vec<_> = req.url()?.query_pairs().into_owned().collect();
        let ids: Vec<_> = params
            .iter()
            .filter(|(k, _)| {
                k == if method == "getConvos" {
                    "convoIds"
                } else {
                    "convoId"
                }
            })
            .map(|(_, v)| v.clone())
            .collect();
        if ids.is_empty()
            || ids.len() > if method == "getConvos" { 100 } else { 1 }
            || ids.iter().any(|id| id.is_empty() || id.len() > 256)
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        if method == "getConvoMembers" {
            let limit = params
                .iter()
                .find(|(k, _)| k == "limit")
                .map_or(Some(50), |(_, v)| v.parse::<i32>().ok())
                .filter(|n| (1..=100).contains(n));
            let cursor = params
                .iter()
                .find(|(k, _)| k == "cursor")
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            let Some(limit) = limit else {
                return reply(json!({"error":"InvalidRequest"}), 400);
            };
            if cursor.len() > 256 {
                return reply(json!({"error":"InvalidRequest"}), 400);
            }
            let exists = db
                .prepare("SELECT id FROM atproto_chat_convos WHERE id=?1")
                .bind_refs([&D1Type::Text(&ids[0])])?
                .first::<Value>(None)
                .await?;
            if exists.is_none() {
                return reply(json!({"error":"InvalidConvo"}), 400);
            }
            let rows = db.prepare("SELECT a.atproto_did,a.handle,a.display_name,a.avatar_url,a.id FROM atproto_chat_members m JOIN forum_accounts a ON a.id=m.account_id WHERE m.convo_id=?1 AND m.status<>'left' AND a.id>?2 ORDER BY a.id LIMIT ?3")
                .bind_refs([&D1Type::Text(&ids[0]),&D1Type::Text(cursor),&D1Type::Integer(limit+1)])?.all().await?.results::<Value>()?;
            let mut out = json!({"members":rows.iter().take(limit as usize).map(|r| {
                let mut profile = json!({"did":r["atproto_did"],"handle":format!("{}.social.baudeberries.com",r["handle"].as_str().unwrap_or("")),"displayName":r["display_name"]});
                if r["avatar_url"].is_string() { profile["avatar"] = r["avatar_url"].clone(); }
                profile
            }).collect::<Vec<_>>()});
            if rows.len() > limit as usize {
                out["cursor"] = rows[(limit - 1) as usize]["id"].clone();
            }
            return reply(out, 200);
        }
        let encoded = serde_json::to_string(&ids).unwrap_or_default();
        let rows = db.prepare("SELECT c.id,c.updated_at,c.locked,g.name,g.created_at,
          (SELECT COUNT(*) FROM atproto_chat_members m WHERE m.convo_id=c.id AND m.status<>'left') AS members,
          (SELECT COUNT(*) FROM atproto_chat_join_requests j WHERE j.convo_id=c.id) AS requests
          FROM json_each(?1) i JOIN atproto_chat_convos c ON c.id=i.value
          LEFT JOIN atproto_chat_groups g ON g.convo_id=c.id ORDER BY CAST(i.key AS INTEGER)")
          .bind_refs([&D1Type::Text(&encoded)])?.all().await?.results::<Value>()?;
        let convos: Vec<_> = rows.iter().map(|r| {
            let kind = if r["name"].is_string() {
                json!({"$type":"chat.bsky.moderation.defs#groupConvo","name":r["name"],"createdAt":r["created_at"],
                    "joinRequestCount":r["requests"].as_i64().unwrap_or(0).min(21),"memberCount":r["members"],"memberLimit":100,
                    "lockStatus":if r["locked"] == 1 { "locked" } else { "unlocked" }})
            } else { json!({"$type":"chat.bsky.moderation.defs#directConvo"}) };
            json!({"id":r["id"],"rev":r["updated_at"],"kind":kind})
        }).collect();
        return if method == "getConvo" {
            match convos.first() {
                Some(convo) => reply(json!({"convo":convo}), 200),
                None => reply(json!({"error":"InvalidConvo"}), 400),
            }
        } else {
            reply(json!({"convos":convos}), 200)
        };
    }
    let actors: Vec<_> = req
        .url()?
        .query_pairs()
        .filter(|(k, _)| k == "actor")
        .map(|(_, v)| v.into_owned())
        .collect();
    if actors.len() != 1 || crate::atproto_data::document_url(&actors[0]).is_none() {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let row = db.prepare("SELECT
        (SELECT COUNT(*) FROM atproto_chat_messages m JOIN forum_accounts a ON a.id=m.sender_id WHERE a.atproto_did=?1 AND m.sent_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 day')) AS day_sent,
        (SELECT COUNT(*) FROM atproto_chat_messages m JOIN forum_accounts a ON a.id=m.sender_id WHERE a.atproto_did=?1 AND m.sent_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 month')) AS month_sent,
        (SELECT COUNT(*) FROM atproto_chat_messages m JOIN forum_accounts a ON a.id=m.sender_id WHERE a.atproto_did=?1) AS all_sent")
        .bind_refs([&D1Type::Text(&actors[0])])?.first::<Value>(None).await?.unwrap_or(json!({}));
    // Received and conversation counts use current membership, including archived conversations.
    let membership = db.prepare("SELECT
        (SELECT COUNT(*) FROM atproto_chat_messages m JOIN atproto_chat_members cm ON cm.convo_id=m.convo_id JOIN forum_accounts a ON a.id=cm.account_id WHERE a.atproto_did=?1 AND m.sender_id<>a.id AND m.sent_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 day')) AS day_received,
        (SELECT COUNT(*) FROM atproto_chat_messages m JOIN atproto_chat_members cm ON cm.convo_id=m.convo_id JOIN forum_accounts a ON a.id=cm.account_id WHERE a.atproto_did=?1 AND m.sender_id<>a.id AND m.sent_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 month')) AS month_received,
        (SELECT COUNT(*) FROM atproto_chat_messages m JOIN atproto_chat_members cm ON cm.convo_id=m.convo_id JOIN forum_accounts a ON a.id=cm.account_id WHERE a.atproto_did=?1 AND m.sender_id<>a.id) AS all_received,
        (SELECT COUNT(*) FROM atproto_chat_members cm JOIN forum_accounts a ON a.id=cm.account_id WHERE a.atproto_did=?1) AS all_convos,
        (SELECT COUNT(*) FROM atproto_chat_convos c JOIN forum_accounts a ON a.id=c.created_by WHERE a.atproto_did=?1) AS all_started,
        (SELECT COUNT(*) FROM atproto_chat_members cm JOIN forum_accounts a ON a.id=cm.account_id JOIN atproto_chat_convos c ON c.id=cm.convo_id WHERE a.atproto_did=?1 AND c.updated_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 day')) AS day_convos,
        (SELECT COUNT(*) FROM atproto_chat_members cm JOIN forum_accounts a ON a.id=cm.account_id JOIN atproto_chat_convos c ON c.id=cm.convo_id WHERE a.atproto_did=?1 AND c.updated_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 month')) AS month_convos,
        (SELECT COUNT(*) FROM atproto_chat_convos c JOIN forum_accounts a ON a.id=c.created_by WHERE a.atproto_did=?1 AND c.created_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 day')) AS day_started,
        (SELECT COUNT(*) FROM atproto_chat_convos c JOIN forum_accounts a ON a.id=c.created_by WHERE a.atproto_did=?1 AND c.created_at>=strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 month')) AS month_started")
        .bind_refs([&D1Type::Text(&actors[0])])?.first::<Value>(None).await?.unwrap_or(json!({}));
    reply(
        json!({
            "day":{"messagesSent":row["day_sent"],"messagesReceived":membership["day_received"],"convos":membership["day_convos"],"convosStarted":membership["day_started"]},
            "month":{"messagesSent":row["month_sent"],"messagesReceived":membership["month_received"],"convos":membership["month_convos"],"convosStarted":membership["month_started"]},
            "all":{"messagesSent":row["all_sent"],"messagesReceived":membership["all_received"],"convos":membership["all_convos"],"convosStarted":membership["all_started"]}
        }),
        200,
    )
}

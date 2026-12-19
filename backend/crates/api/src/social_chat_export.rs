//! Account-scoped JSONL export. Pages are read lazily to bound Worker memory.
use serde::Deserialize;
use serde_json::json;
use worker::{D1Database, D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct ExportRow {
    position: i64,
    line: String,
}

// Every query is constrained to the authenticated account. Hidden messages and
// conversations the account has left are excluded from the current view.
const PAGES: [&str; 4] = [
    "SELECT c.rowid AS position,json_object('type','convo','id',c.id,'status',m.status,'muted',m.muted,'readSeq',m.read_seq) AS line
     FROM atproto_chat_members m JOIN atproto_chat_convos c ON c.id=m.convo_id
     WHERE m.account_id=?1 AND m.status<>'left' AND c.rowid>CAST(?2 AS INTEGER) ORDER BY c.rowid LIMIT 100",
    "SELECT msg.seq AS position,json_object('type','message','id',msg.id,'convoId',msg.convo_id,'sender',a.atproto_did,'sentAt',msg.sent_at,'input',json(msg.input_json)) AS line
     FROM atproto_chat_messages msg JOIN atproto_chat_members m ON m.convo_id=msg.convo_id
     JOIN forum_accounts a ON a.id=msg.sender_id
     WHERE m.account_id=?1 AND m.status<>'left' AND msg.deleted_at IS NULL AND msg.seq>CAST(?2 AS INTEGER)
       AND NOT EXISTS(SELECT 1 FROM atproto_chat_hidden h WHERE h.message_id=msg.id AND h.account_id=?1)
     ORDER BY msg.seq LIMIT 100",
    "SELECT r.rowid AS position,json_object('type','reaction','messageId',r.message_id,'value',r.value,'createdAt',r.created_at) AS line
     FROM atproto_chat_reactions r JOIN atproto_chat_messages msg ON msg.id=r.message_id
     JOIN atproto_chat_members m ON m.convo_id=msg.convo_id
     WHERE r.account_id=?1 AND m.account_id=?1 AND m.status<>'left' AND r.rowid>CAST(?2 AS INTEGER)
       AND NOT EXISTS(SELECT 1 FROM atproto_chat_hidden h WHERE h.message_id=msg.id AND h.account_id=?1)
     ORDER BY r.rowid LIMIT 100",
    "SELECT rowid AS position,json_object('type','preferences','chat',json(chat_json),'chatRequest',json(chat_request_json)) AS line
     FROM atproto_chat_notification_preferences WHERE account_id=?1 AND rowid>CAST(?2 AS INTEGER) ORDER BY rowid LIMIT 100",
];

/// Uma página privada de exportação para o cliente GraphQL.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn export_page(
    env: &Env,
    account: &str,
    stage: usize,
    cursor: i64,
) -> Result<serde_json::Value> {
    let Some(sql) = PAGES.get(stage) else {
        return Ok(json!({"lines": [], "stage": null, "cursor": null}));
    };
    let position = cursor.to_string();
    let rows = env
        .d1("DB")?
        .prepare(*sql)
        .bind_refs([&D1Type::Text(account), &D1Type::Text(&position)])?
        .all()
        .await?
        .results::<ExportRow>()?;
    if let Some(last) = rows.last() {
        return Ok(
            json!({"lines": rows.iter().map(|r| &r.line).collect::<Vec<_>>(),
            "stage": stage, "cursor": last.position.to_string()}),
        );
    }
    Ok(json!({"lines": [], "stage": stage + 1, "cursor": "0"}))
}

pub(crate) async fn export_account_data(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let error = |name: &str, status| -> Result<Response> {
        Ok(Response::from_json(&json!({"error":name}))?.with_status(status))
    };
    if !super::super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let Some(token) = super::super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) =
        super::super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" || (actor.privileged == 0 && !token.starts_with("bdbat_")) {
        return error("Forbidden", 403);
    }
    // Data export remains available to users whose chat access was revoked.
    let db: D1Database = env.d1("DB")?;
    let stream = futures_util::stream::try_unfold(
        (db, actor.account_id, 0usize, 0i64),
        |(db, account, mut stage, mut cursor)| async move {
            while stage < PAGES.len() {
                let position = cursor.to_string();
                let rows = db
                    .prepare(PAGES[stage])
                    .bind_refs([&D1Type::Text(&account), &D1Type::Text(&position)])?
                    .all()
                    .await?
                    .results::<ExportRow>()?;
                if let Some(last) = rows.last() {
                    cursor = last.position;
                    let mut chunk = Vec::new();
                    for row in rows {
                        chunk.extend_from_slice(row.line.as_bytes());
                        chunk.push(b'\n');
                    }
                    return Ok(Some((chunk, (db, account, stage, cursor))));
                }
                stage += 1;
                cursor = 0;
            }
            Ok::<_, worker::Error>(None)
        },
    );
    let mut response =
        super::super::api_cors_response(Response::from_stream(stream)?, origin.as_deref())?;
    response
        .headers_mut()
        .set("Content-Type", "application/jsonl")?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    response.headers_mut().set(
        "Content-Disposition",
        "attachment; filename=chat-export.jsonl",
    )?;
    Ok(response)
}

/// Erase only this account's chat data. Keep tombstones for other members
/// and leave the platform identity and its non-chat data untouched.
pub(crate) async fn delete_account(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let error = |name: &str, status| -> Result<Response> {
        Ok(Response::from_json(&json!({"error":name}))?.with_status(status))
    };
    if !super::super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    let Some(token) = super::super::bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) =
        super::super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" || (actor.privileged == 0 && !token.starts_with("bdbat_")) {
        return error("Forbidden", 403);
    }
    if !super::super::is_local(env) && !super::super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let db = env.d1("DB")?;
    let account = D1Type::Text(&actor.account_id);
    let statements = [
        "UPDATE atproto_chat_messages SET input_json='{}',deleted_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE sender_id=?1 AND deleted_at IS NULL",
        "DELETE FROM atproto_chat_join_links WHERE convo_id IN (SELECT convo_id FROM atproto_chat_groups WHERE owner_id=?1)",
        "DELETE FROM atproto_chat_join_requests WHERE account_id=?1",
        "UPDATE atproto_chat_members SET status='left' WHERE account_id=?1 AND status<>'left'",
        "DELETE FROM atproto_chat_reactions WHERE account_id=?1",
        "DELETE FROM atproto_chat_hidden WHERE account_id=?1",
        "DELETE FROM atproto_chat_notification_preferences WHERE account_id=?1",
        "DELETE FROM atproto_chat_events WHERE account_id=?1",
    ];
    let mut batch = Vec::with_capacity(statements.len());
    for sql in statements {
        batch.push(db.prepare(sql).bind_refs([&account])?);
    }
    db.batch(batch).await?;
    let mut response =
        super::super::api_cors_response(Response::from_json(&json!({}))?, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

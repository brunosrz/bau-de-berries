//! Moderator views of shared account preferences and moderation history.
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn handle(req: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let o = origin.as_deref();
    let reply = |body, status| {
        let mut response =
            super::api_cors_response(Response::from_json(&body)?.with_status(status), o)?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        Ok(response)
    };
    if !super::request_origin_allowed(o, env) {
        return reply(json!({"error":"OriginNotAllowed"}), 403);
    }
    if req.method() == Method::Options {
        return super::api_preflight(o, "GET, OPTIONS");
    }
    if req.method() != Method::Get {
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
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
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
    if method == "getReporterStats" {
        let dids: Vec<String> = req
            .url()?
            .query_pairs()
            .filter(|(key, _)| key == "dids")
            .map(|(_, v)| v.into_owned())
            .collect();
        if dids.is_empty()
            || dids.len() > 100
            || dids
                .iter()
                .any(|d| crate::atproto_data::document_url(d).is_none())
        {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Stats {
            did: String,
            account_report_count: i64,
            record_report_count: i64,
            reported_account_count: i64,
            reported_record_count: i64,
            takendown_account_count: i64,
            takendown_record_count: i64,
            labeled_account_count: i64,
            labeled_record_count: i64,
        }
        let encoded =
            serde_json::to_string(&dids).map_err(|e| worker::Error::RustError(e.to_string()))?;
        let rows = db.prepare("WITH requested AS (SELECT DISTINCT value did FROM json_each(?1)),
          reports AS (SELECT a.atproto_did reporter,r.report_number,
            CASE WHEN json_extract(r.subject_json,'$.uri') IS NOT NULL THEN 'record' ELSE 'account' END kind,
            coalesce(json_extract(r.subject_json,'$.uri'),json_extract(r.subject_json,'$.did')) subject
            FROM forum_reports r JOIN forum_accounts a ON a.id=r.reporter_account_id
            WHERE a.atproto_did IN (SELECT did FROM requested)),
          actions AS (SELECT DISTINCT r.report_number,e.event_type FROM reports r
            JOIN ozone_event_reports er ON er.report_number=r.report_number
            JOIN ozone_moderation_events e ON e.id=er.event_id AND e.state='applied')
          SELECT q.did,
            count(DISTINCT CASE WHEN r.kind='account' THEN r.report_number END) accountReportCount,
            count(DISTINCT CASE WHEN r.kind='record' THEN r.report_number END) recordReportCount,
            count(DISTINCT CASE WHEN r.kind='account' THEN r.subject END) reportedAccountCount,
            count(DISTINCT CASE WHEN r.kind='record' THEN r.subject END) reportedRecordCount,
            count(DISTINCT CASE WHEN r.kind='account' AND t.event_type='modEventTakedown' THEN r.subject END) takendownAccountCount,
            count(DISTINCT CASE WHEN r.kind='record' AND t.event_type='modEventTakedown' THEN r.subject END) takendownRecordCount,
            count(DISTINCT CASE WHEN r.kind='account' AND t.event_type='modEventLabel' THEN r.subject END) labeledAccountCount,
            count(DISTINCT CASE WHEN r.kind='record' AND t.event_type='modEventLabel' THEN r.subject END) labeledRecordCount
          FROM requested q LEFT JOIN reports r ON r.reporter=q.did LEFT JOIN actions t ON t.report_number=r.report_number
          GROUP BY q.did ORDER BY q.did")
            .bind_refs([&D1Type::Text(&encoded)])?.all().await?.results::<Stats>()?;
        return reply(
            json!({"stats":rows.into_iter().map(|r| json!({
            "did":r.did,"accountReportCount":r.account_report_count,"recordReportCount":r.record_report_count,
            "reportedAccountCount":r.reported_account_count,"reportedRecordCount":r.reported_record_count,
            "takendownAccountCount":r.takendown_account_count,"takendownRecordCount":r.takendown_record_count,
            "labeledAccountCount":r.labeled_account_count,"labeledRecordCount":r.labeled_record_count
        })).collect::<Vec<_>>() }),
            200,
        );
    }
    let did = req
        .url()?
        .query_pairs()
        .find(|(key, _)| key == "did")
        .map(|(_, v)| v.into_owned());
    let Some(did) = did.filter(|d| crate::atproto_data::document_url(d).is_some()) else {
        return reply(json!({"error":"InvalidRequest"}), 400);
    };
    let account = db
        .prepare("SELECT id FROM forum_accounts WHERE atproto_did=?1")
        .bind_refs([&D1Type::Text(&did)])?
        .first::<String>(Some("id"))
        .await?;
    if method == "getAccountPreferences" {
        let Some(account) = account else {
            return reply(json!({"error":"RepoNotFound"}), 400);
        };
        let stored = db
            .prepare("SELECT preferences_json FROM forum_social_preferences WHERE account_id=?1")
            .bind_refs([&D1Type::Text(&account)])?
            .first::<String>(Some("preferences_json"))
            .await?;
        let prefs = stored
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("atprotoPreferences").cloned())
            .filter(Value::is_array)
            .unwrap_or_else(|| json!([]));
        return reply(json!({"preferences":prefs}), 200);
    }
    #[derive(Deserialize)]
    struct Summary {
        day: String,
        subject_type: String,
        event_type: String,
        count: i64,
    }
    let rows = db.prepare("SELECT date(created_at) day, CASE WHEN json_extract(subject_json,'$.uri') IS NOT NULL THEN 'record' ELSE 'account' END subject_type, event_type, count(*) count FROM ozone_moderation_events WHERE state='applied' AND (subject_key=?1 OR substr(subject_key,1,length(?1)+6)='at://' || ?1 || '/') GROUP BY day,subject_type,event_type ORDER BY day DESC,subject_type,event_type")
        .bind_refs([&D1Type::Text(&did)])?.all().await?.results::<Summary>()?;
    if rows.is_empty() && account.is_none() {
        let remote = db
            .prepare("SELECT did FROM atproto_federated_repos WHERE did=?1")
            .bind_refs([&D1Type::Text(&did)])?
            .first::<String>(Some("did"))
            .await?;
        if remote.is_none() {
            return reply(json!({"error":"RepoNotFound"}), 400);
        }
    }
    let mut timeline: Vec<Value> = Vec::new();
    for row in rows {
        if timeline.last().is_none_or(|v| v["day"] != row.day) {
            timeline.push(json!({"day":row.day,"summary":[]}));
        }
        timeline.last_mut().unwrap()["summary"].as_array_mut().unwrap().push(json!({
            "eventSubjectType":row.subject_type,"eventType":format!("tools.ozone.moderation.defs#{}",row.event_type),"count":row.count
        }));
    }
    reply(json!({"timeline":timeline}), 200)
}

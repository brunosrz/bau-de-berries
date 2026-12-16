//! Resolve labeler service declarations from local or verified federated repositories.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn services(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "OriginNotAllowed",
            "Origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return super::api_error(
            origin.as_deref(),
            405,
            "MethodNotAllowed",
            "Método não permitido",
        );
    }
    let dids: Vec<String> = request
        .url()?
        .query_pairs()
        .filter(|(k, _)| k == "dids")
        .map(|(_, v)| v.into_owned())
        .collect();
    if dids.is_empty()
        || dids.len() > 50
        || dids
            .iter()
            .any(|d| !d.starts_with("did:") || d.len() > 2048)
    {
        return super::api_error(origin.as_deref(), 400, "InvalidRequest", "DIDs inválidos");
    }
    let detailed = request
        .url()?
        .query_pairs()
        .any(|(k, v)| k == "detailed" && v == "true");
    let viewer = if let Some(token) = super::bearer_token(&request)? {
        let Some(session) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return super::api_error(origin.as_deref(), 401, "InvalidToken", "Sessão inválida");
        };
        if session.status != "active" {
            return super::api_error(origin.as_deref(), 403, "AccountTakedown", "Conta inativa");
        }
        session.account_id
    } else {
        String::new()
    };
    let db = env.d1("DB")?;
    let encoded =
        serde_json::to_string(&dids).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let rows = db.prepare("WITH services AS (
      SELECT a.atproto_did AS did,r.cid,r.value_json,a.handle,a.display_name,a.avatar_url,NULL AS pds,NULL AS profile_json
      FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
      WHERE a.status='active' AND r.collection='app.bsky.labeler.service' AND r.rkey='self' AND a.atproto_did IN (SELECT value FROM json_each(?1))
      UNION ALL
      SELECT r.did,r.cid,r.value_json,NULL,NULL,NULL,p.pds,profile.value_json FROM atproto_federated_records r
      JOIN atproto_federated_repos p ON p.did=r.did
      LEFT JOIN atproto_federated_records profile ON profile.did=r.did AND profile.collection='app.bsky.actor.profile' AND profile.rkey='self'
      WHERE r.collection='app.bsky.labeler.service' AND r.rkey='self' AND r.did IN (SELECT value FROM json_each(?1))
    ) SELECT s.*,
      (SELECT COUNT(*) FROM atproto_visible_repo_records l WHERE l.collection='app.bsky.feed.like' AND json_extract(l.value_json,'$.subject.uri')='at://' || s.did || '/app.bsky.labeler.service/self') +
      (SELECT COUNT(*) FROM atproto_federated_records l WHERE l.collection='app.bsky.feed.like' AND json_extract(l.value_json,'$.subject.uri')='at://' || s.did || '/app.bsky.labeler.service/self') AS likes,
      (SELECT rkey FROM atproto_visible_repo_records l WHERE l.account_id=?2 AND l.collection='app.bsky.feed.like' AND json_extract(l.value_json,'$.subject.uri')='at://' || s.did || '/app.bsky.labeler.service/self' LIMIT 1) AS viewer_rkey
      FROM services s")
      .bind_refs([&D1Type::Text(&encoded), &D1Type::Text(&viewer)])?.all().await?.results::<Value>()?;
    let viewer_did: Option<String> = if viewer.is_empty() {
        None
    } else {
        db.prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
            .bind_refs([&D1Type::Text(&viewer)])?
            .first(Some("atproto_did"))
            .await?
    };
    let mut views = Vec::new();
    for did in dids {
        let Some(row) = rows.iter().find(|r| r["did"] == did) else {
            continue;
        };
        let Ok(record) = serde_json::from_str::<Value>(row["value_json"].as_str().unwrap_or(""))
        else {
            continue;
        };
        let mut creator = json!({"did":did,"handle":"handle.invalid"});
        if let Some(handle) = row["handle"].as_str() {
            creator["handle"] = json!(format!("{handle}.social.baudeberries.com"));
            creator["displayName"] = row["display_name"].clone();
            if !row["avatar_url"].is_null() {
                creator["avatar"] = row["avatar_url"].clone();
            }
        } else if let Ok(profile) =
            serde_json::from_str::<Value>(row["profile_json"].as_str().unwrap_or("{}"))
        {
            if let Some(name) = profile.get("displayName") {
                creator["displayName"] = name.clone();
            }
            if let Some(cid) = profile["avatar"]["ref"]["$link"].as_str() {
                if let Some(pds) = row["pds"].as_str() {
                    let mut url = url::Url::parse(pds)
                        .map_err(|e| worker::Error::RustError(e.to_string()))?;
                    url.set_path("/xrpc/com.atproto.sync.getBlob");
                    url.query_pairs_mut()
                        .append_pair("did", &did)
                        .append_pair("cid", cid);
                    creator["avatar"] = json!(url.as_str());
                }
            }
        }
        let uri = format!("at://{did}/app.bsky.labeler.service/self");
        let mut view = json!({"uri":uri,"cid":row["cid"],"creator":creator,"indexedAt":record["createdAt"],"likeCount":row["likes"]});
        if let (Some(key), Some(viewer_did)) = (row["viewer_rkey"].as_str(), viewer_did.as_ref()) {
            view["viewer"] = json!({"like":format!("at://{viewer_did}/app.bsky.feed.like/{key}")});
        }
        if detailed {
            view["policies"] = record["policies"].clone();
            for field in ["reasonTypes", "subjectTypes", "subjectCollections"] {
                if let Some(value) = record.get(field) {
                    view[field] = value.clone();
                }
            }
        }
        views.push(view);
    }
    let mut response = super::api_cors_response(
        Response::from_json(&json!({"views":views}))?,
        origin.as_deref(),
    )?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

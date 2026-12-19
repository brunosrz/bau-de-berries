//! Hydrate public external records from the shared repository index.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn record_uri(uri: &str) -> Option<crate::atproto_data::AtUri> {
    let parsed = crate::atproto_data::parse_at_uri(uri).ok()?;
    (parsed.authority.starts_with("did:")
        && !parsed.collection.is_empty()
        && !parsed.rkey.is_empty())
    .then_some(parsed)
}

fn web_url(value: &str) -> Option<url::Url> {
    let url = url::Url::parse(value).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

async fn load(env: &Env, uri: &str, cid: Option<&str>, viewer: &str) -> Result<Option<Value>> {
    let Some(p) = record_uri(uri) else {
        return Ok(None);
    };
    let row = env.d1("DB")?.prepare("SELECT r.cid,r.value_json FROM (
        SELECT a.atproto_did AS did,r.collection,r.rkey,r.cid,r.value_json FROM atproto_visible_repo_records r
          JOIN forum_accounts a ON a.id=r.account_id WHERE a.status='active'
        UNION ALL SELECT did,collection,rkey,cid,value_json FROM atproto_federated_records r
          WHERE NOT EXISTS(SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did)
      ) r JOIN atproto_public_actors a ON a.did=r.did
      WHERE r.did=?1 AND r.collection=?2 AND r.rkey=?3 AND (?4='' OR r.cid=?4)
      AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE (s.takedown=1 OR s.deactivated=1)
        AND (s.subject_key=r.did OR s.subject_key='at://' || r.did || '/' || r.collection || '/' || r.rkey))
      AND NOT EXISTS(SELECT 1 FROM atproto_public_blocks b WHERE
        (b.actor_did=?5 AND b.target_did=r.did) OR (b.actor_did=r.did AND b.target_did=?5))")
      .bind_refs([&D1Type::Text(&p.authority),&D1Type::Text(&p.collection),&D1Type::Text(&p.rkey),
        &D1Type::Text(cid.unwrap_or("")),&D1Type::Text(viewer)])?.first::<Value>(None).await?;
    let Some(row) = row else { return Ok(None) };
    let Some(record) = row["value_json"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
    else {
        return Ok(None);
    };
    if record["$type"] != p.collection {
        return Ok(None);
    }
    Ok(Some(
        json!({"ref":{"uri":uri,"cid":row["cid"]},"record":record}),
    ))
}

async fn hydrate(env: &Env, uri: &str, cid: Option<&str>, viewer: &str) -> Result<Value> {
    let Some(root) = load(env, uri, cid, viewer).await? else {
        return Ok(json!({}));
    };
    let record = &root["record"];
    let mut refs = vec![root["ref"].clone()];
    let mut records = vec![record.clone()];
    let mut view = None;
    if record["$type"] == "place.stream.livestream" {
        let created = record["createdAt"]
            .as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
        if let (Some(title), Some(created)) = (record["title"].as_str(), created) {
            let now = i64::try_from(super::unix_timestamp()).unwrap_or(i64::MAX);
            let heartbeat = record["lastSeenAt"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .unwrap_or(created);
            let ended = record["endedAt"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
            let active = now.abs_diff(heartbeat.timestamp()) < 120
                && ended.is_none_or(|t| t.timestamp() > now);
            let url = ["canonicalUrl", "url"]
                .iter()
                .find_map(|key| record[*key].as_str().and_then(web_url))
                .map(|u| u.to_string())
                .unwrap_or_else(|| uri.to_owned());
            let mut stream = json!({"$type":"app.bsky.embed.external#viewLivestream","uri":url,
                "title":title,"description":"","createdAt":record["createdAt"],"startedAt":record["createdAt"],"active":active});
            for key in ["endedAt", "lastSeenAt"] {
                if record.get(key).is_some() {
                    stream[key] = record[key].clone();
                }
            }
            view = Some(stream);
        }
    } else if record["$type"] == "site.standard.publication" {
        if let (Some(base), Some(name)) = (
            record["url"].as_str().and_then(web_url),
            record["name"].as_str().filter(|s| !s.is_empty()),
        ) {
            view = Some(
                json!({"$type":"app.bsky.embed.external#viewArticlePublication","uri":base.as_str(),"title":name,
              "description":record["description"].as_str().unwrap_or("")}),
            );
        }
    } else if record["$type"] == "site.standard.document" {
        let mut base = record["site"].as_str().and_then(web_url);
        let mut publisher = None;
        if base.is_none()
            && let Some(site) = record["site"].as_str()
            && record_uri(site).is_some_and(|p| p.collection == "site.standard.publication")
            && let Some(publication) = load(env, site, None, viewer).await?
        {
            let pub_record = &publication["record"];
            if let (Some(url), Some(name)) = (
                pub_record["url"].as_str().and_then(web_url),
                pub_record["name"].as_str().filter(|s| !s.is_empty()),
            ) {
                publisher = Some(
                    json!({"$type":"app.bsky.embed.external#viewArticlePublication","uri":url.as_str(),"title":name,
                  "description":pub_record["description"].as_str().unwrap_or("")}),
                );
                base = Some(url);
                refs.push(publication["ref"].clone());
                records.push(pub_record.clone());
            }
        }
        if let (Some(base), Some(title)) =
            (base, record["title"].as_str().filter(|s| !s.is_empty()))
        {
            let path = record["path"].as_str().unwrap_or("");
            let joined = if path.is_empty() {
                base.to_string()
            } else {
                format!(
                    "{}/{}",
                    base.as_str().trim_end_matches('/'),
                    path.trim_start_matches('/')
                )
            };
            if let Some(url) = web_url(&joined) {
                let mut article = json!({"$type":"app.bsky.embed.external#viewArticle","uri":url.as_str(),"title":title,
                  "description":record["description"].as_str().unwrap_or("")});
                if let Some(v) = record.get("publishedAt") {
                    article["createdAt"] = v.clone();
                }
                if let Some(v) = record.get("updatedAt") {
                    article["updatedAt"] = v.clone();
                }
                if let Some(p) = publisher {
                    article["publisher"] = p;
                }
                view = Some(article);
            }
        }
    }
    let mut out = json!({"associatedRefs":refs,"associatedRecords":records});
    if let Some(v) = view {
        out["view"] = v;
    }
    Ok(out)
}

/// Atividade dos autores seguidos, usando o mesmo índice e as mesmas regras
/// de visibilidade da hidratação individual.
#[cfg(target_arch = "wasm32")]
pub(super) async fn activity_for_account(
    env: &Env,
    account_id: &str,
    cursor: Option<&str>,
) -> Result<Option<Value>> {
    if cursor.is_some_and(|c| c.len() > 1024 || !c.contains('|')) {
        return Ok(None);
    }
    let db = env.d1("DB")?;
    let viewer = db
        .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1 AND status='active'")
        .bind_refs([&D1Type::Text(account_id)])?
        .first::<String>(Some("atproto_did"))
        .await?;
    let Some(viewer) = viewer else {
        return Ok(None);
    };
    let rows = db.prepare("WITH records AS (
        SELECT a.atproto_did AS did,r.collection,r.rkey,r.cid,r.value_json
          FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
          WHERE a.status='active'
        UNION ALL
        SELECT did,collection,rkey,cid,value_json FROM atproto_federated_records r
          WHERE NOT EXISTS(SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did)
      ), candidates AS (
        SELECT r.*,a.handle,a.display_name,a.avatar_url,
          COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),a.created_at) AS indexed
        FROM records r JOIN atproto_public_actors a ON a.did=r.did
        WHERE r.collection IN ('site.standard.document','place.stream.livestream')
          AND (r.did=?1 OR EXISTS(SELECT 1 FROM atproto_public_follows f WHERE f.follower_did=?1 AND f.target_did=r.did))
          AND NOT EXISTS(SELECT 1 FROM atproto_public_blocks b WHERE
            (b.actor_did=?1 AND b.target_did=r.did) OR (b.actor_did=r.did AND b.target_did=?1))
          AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE (s.takedown=1 OR s.deactivated=1)
            AND (s.subject_key=r.did OR s.subject_key='at://' || r.did || '/' || r.collection || '/' || r.rkey))
      ), ordered AS (
        SELECT *,indexed || '|' || did || '/' || collection || '/' || rkey AS sort_key FROM candidates
      ) SELECT * FROM ordered WHERE (?2='' OR sort_key<?2) ORDER BY sort_key DESC LIMIT 11")
      .bind_refs([&D1Type::Text(&viewer), &D1Type::Text(cursor.unwrap_or(""))])?
      .all().await?.results::<Value>()?;
    let has_more = rows.len() > 10;
    let next = if has_more {
        rows[9]["sort_key"].as_str().map(str::to_owned)
    } else {
        None
    };
    let mut feed = Vec::new();
    let mut profiles = std::collections::BTreeMap::new();
    for row in rows.iter().take(10) {
        let (Some(did), Some(collection), Some(rkey), Some(indexed)) = (
            row["did"].as_str(),
            row["collection"].as_str(),
            row["rkey"].as_str(),
            row["indexed"].as_str(),
        ) else {
            continue;
        };
        let uri = format!("at://{did}/{collection}/{rkey}");
        let hydrated = hydrate(env, &uri, row["cid"].as_str(), &viewer).await?;
        let Some(view) = hydrated.get("view") else {
            continue;
        };
        let reference = json!({"uri":uri,"cid":row["cid"]});
        feed.push(
            json!({"$type":"app.bsky.unspecced.getAtmosphereTimelineV2#activityItem",
          "ref":reference,"collection":collection,"indexedAt":indexed,"actor":did,
          "subject":{"$type":"app.bsky.unspecced.getAtmosphereTimelineV2#activitySubject",
            "ref":reference,"view":view}}),
        );
        profiles.entry(did.to_owned()).or_insert_with(|| {
            let mut profile = json!({"$type":"app.bsky.actor.defs#profileViewBasic","did":did,"handle":row["handle"]});
            if let Some(name) = row["display_name"].as_str() { profile["displayName"] = json!(name); }
            if let Some(avatar) = row["avatar_url"].as_str() { profile["avatar"] = json!(avatar); }
            profile
        });
    }
    let mut result = json!({"feed":feed,"relatedViews":profiles.into_values().collect::<Vec<_>>()});
    if let Some(cursor) = next {
        result["cursor"] = json!(cursor);
    }
    Ok(Some(result))
}

/// Descoberta pública de artigos, publicações e transmissões indexados.
#[cfg(target_arch = "wasm32")]
pub(super) async fn explore(env: &Env, viewer: &str) -> Result<Value> {
    let rows = env.d1("DB")?.prepare("WITH records AS (
      SELECT a.atproto_did AS did,r.collection,r.rkey,r.cid,r.value_json
        FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE a.status='active'
      UNION ALL SELECT did,collection,rkey,cid,value_json FROM atproto_federated_records r
        WHERE NOT EXISTS(SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did)
    ), ranked AS (
      SELECT r.did,r.collection,r.rkey,r.cid,
        ROW_NUMBER() OVER (PARTITION BY r.collection ORDER BY
          COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),a.created_at) DESC,
          r.did,r.rkey) AS position
      FROM records r JOIN atproto_public_actors a ON a.did=r.did
      WHERE r.collection IN ('site.standard.document','site.standard.publication','place.stream.livestream')
        AND NOT EXISTS(SELECT 1 FROM atproto_public_blocks b WHERE ?1<>'' AND
          ((b.actor_did=?1 AND b.target_did=r.did) OR (b.actor_did=r.did AND b.target_did=?1)))
        AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE (s.takedown=1 OR s.deactivated=1)
          AND (s.subject_key=r.did OR s.subject_key='at://' || r.did || '/' || r.collection || '/' || r.rkey))
    ) SELECT did,collection,rkey,cid FROM ranked WHERE position<=4 ORDER BY collection,position")
      .bind_refs([&D1Type::Text(viewer)])?.all().await?.results::<Value>()?;
    let mut articles = Vec::new();
    let mut publications = Vec::new();
    let mut livestreams = Vec::new();
    for row in rows {
        let (Some(did), Some(collection), Some(rkey)) = (
            row["did"].as_str(),
            row["collection"].as_str(),
            row["rkey"].as_str(),
        ) else {
            continue;
        };
        let hydrated = hydrate(
            env,
            &format!("at://{did}/{collection}/{rkey}"),
            row["cid"].as_str(),
            viewer,
        )
        .await?;
        let Some(view) = hydrated.get("view") else {
            continue;
        };
        let item = json!({"featured":false,"view":view});
        match collection {
            "site.standard.document" => articles.push(item),
            "site.standard.publication" => publications.push(item),
            "place.stream.livestream" if view["active"] == true => livestreams.push(item),
            _ => (),
        }
    }
    Ok(
        json!({"articles":{"items":articles},"publications":{"items":publications},
      "photos":{"items":[]},"livestreams":{"items":livestreams}}),
    )
}

/// Resolve referências para a conta autenticada pelo GraphQL.
#[cfg(target_arch = "wasm32")]
pub(super) async fn views_for_account(
    env: &Env,
    account_id: &str,
    refs: &[Value],
) -> Result<Option<Vec<Value>>> {
    if refs.is_empty()
        || refs.len() > 25
        || refs.iter().any(|r| {
            r["uri"]
                .as_str()
                .is_none_or(|uri| record_uri(uri).is_none())
                || (!r["cid"].is_null()
                    && r["cid"]
                        .as_str()
                        .is_none_or(|cid| cid.parse::<cid::Cid>().is_err()))
        })
    {
        return Ok(None);
    }
    let viewer = env
        .d1("DB")?
        .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1 AND status='active'")
        .bind_refs([&D1Type::Text(account_id)])?
        .first::<String>(Some("atproto_did"))
        .await?;
    let Some(viewer) = viewer else {
        return Ok(None);
    };
    let mut views = Vec::with_capacity(refs.len());
    for reference in refs {
        views.push(
            hydrate(
                env,
                reference["uri"].as_str().unwrap_or(""),
                reference["cid"].as_str(),
                &viewer,
            )
            .await?,
        );
    }
    Ok(Some(views))
}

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
    let batch = method == "getAtmosphereRecordViews";
    if req.method() != if batch { Method::Post } else { Method::Get } {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let Some(token) = super::bearer_token(&req)? else {
        return reply(json!({"error":"AuthenticationRequired"}), 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return reply(json!({"error":"InvalidToken"}), 401);
    };
    if actor.status != "active" {
        return reply(json!({"error":"Forbidden"}), 403);
    }
    let refs = if batch {
        let bytes = req.bytes().await?;
        if bytes.len() > 65536 {
            return reply(json!({"error":"InvalidRequest"}), 400);
        }
        let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        let Some(refs) = input["records"]
            .as_array()
            .filter(|v| (1..=25).contains(&v.len()))
        else {
            return reply(json!({"error":"InvalidRequest"}), 400);
        };
        refs.clone()
    } else {
        let p: std::collections::BTreeMap<_, _> = req.url()?.query_pairs().into_owned().collect();
        vec![json!({"uri":p.get("uri"),"cid":p.get("cid")})]
    };
    if refs.iter().any(|r| {
        r["uri"].as_str().is_none_or(|u| record_uri(u).is_none())
            || (!r["cid"].is_null()
                && r["cid"]
                    .as_str()
                    .is_none_or(|cid| cid.parse::<cid::Cid>().is_err()))
    }) {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let mut views = Vec::new();
    for r in refs {
        views.push(
            hydrate(
                env,
                r["uri"].as_str().unwrap_or(""),
                r["cid"].as_str(),
                &actor.atproto_did,
            )
            .await?,
        );
    }
    if batch {
        reply(json!({"views":views}), 200)
    } else {
        reply(views.remove(0), 200)
    }
}

fn canonical_url(value: &str) -> Option<String> {
    let mut url = web_url(value)?;
    url.set_query(None);
    url.set_fragment(None);
    Some(url.as_str().trim_end_matches('/').to_owned())
}

pub(super) async fn embed(req: Request, env: &Env) -> Result<Response> {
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
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if req.method() != Method::Get {
        return reply(json!({"error":"MethodNotAllowed"}), 405);
    }
    let viewer = if let Some(token) = super::bearer_token(&req)? {
        let Some(actor) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return reply(json!({"error":"InvalidToken"}), 401);
        };
        if actor.status != "active" {
            return reply(json!({"error":"Forbidden"}), 403);
        }
        actor.atproto_did
    } else {
        String::new()
    };
    let params: Vec<(String, String)> = req.url()?.query_pairs().into_owned().collect();
    let values = |key: &str| {
        params
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
    };
    let urls = values("url");
    if urls.len() != 1 || canonical_url(urls[0]).is_none() {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let explicit = values("canonicalUri");
    let legacy = values("uris");
    if explicit.len() > 1 || legacy.len() > 4 {
        return reply(json!({"error":"InvalidRequest"}), 400);
    }
    let selected = if let Some(uri) = explicit.first() {
        record_uri(uri).map(|_| *uri)
    } else {
        ["site.standard.document", "site.standard.publication"]
            .iter()
            .find_map(|collection| {
                legacy
                    .iter()
                    .copied()
                    .find(|uri| record_uri(uri).is_some_and(|p| p.collection == *collection))
            })
    };
    let Some(uri) = selected else {
        return reply(json!({}), 200);
    };
    let Some(root) = load(env, uri, None, &viewer).await? else {
        return reply(
            json!({"validationErrors":[{"code":"RecordUnavailable","message":"The selected record is unavailable or has an invalid type."}]}),
            200,
        );
    };
    let record = &root["record"];
    let collection = record["$type"].as_str().unwrap_or("");
    if !matches!(
        collection,
        "site.standard.document" | "site.standard.publication"
    ) {
        return reply(
            json!({"validationErrors":[{"code":"UnsupportedRecordType","message":"This record type is not supported for external embed enrichment."}]}),
            200,
        );
    }
    let declared = if collection == "site.standard.publication" {
        record["url"]
            .as_str()
            .and_then(web_url)
            .map(|u| u.to_string())
    } else {
        let site = record["site"].as_str().unwrap_or("");
        let base = if web_url(site).is_some() {
            Some(site.to_owned())
        } else if record_uri(site).is_some_and(|p| p.collection == "site.standard.publication") {
            load(env, site, None, &viewer)
                .await?
                .and_then(|p| p["record"]["url"].as_str().map(str::to_owned))
        } else {
            None
        };
        base.map(|base| {
            let path = record["path"].as_str().unwrap_or("");
            if path.is_empty() {
                base
            } else {
                format!(
                    "{}/{}",
                    base.trim_end_matches('/'),
                    path.trim_start_matches('/')
                )
            }
        })
    };
    let Some(declared) = declared.and_then(|s| canonical_url(&s)) else {
        return reply(
            json!({"validationErrors":[{"code":"RecordUnavailable","message":"The record or its referenced publication is unavailable or invalid."}]}),
            200,
        );
    };
    let assumed = canonical_url(urls[0]).unwrap_or_default();
    let hydrated = hydrate(env, uri, None, &viewer).await?;
    if assumed != declared && !assumed.starts_with(&format!("{declared}/")) {
        return reply(
            json!({"validationErrors":[{"code":"UrlMismatch","message":"The supplied URL does not match the record’s declared website and path."}],
            "unverifiedAssociatedRefs":hydrated["associatedRefs"],"unverifiedAssociatedRecords":hydrated["associatedRecords"]}),
            200,
        );
    }
    let mut out = hydrated.clone();
    if let Some(data) = hydrated.get("view") {
        out.as_object_mut().map(|o| o.remove("view"));
        out["data"] = data.clone();
        let mut external = json!({"uri":urls[0],"title":data["title"],"description":data["description"],
            "associatedRefs":hydrated["associatedRefs"]});
        for key in ["createdAt", "updatedAt"] {
            if let Some(value) = data.get(key) {
                external[key] = value.clone();
            }
        }
        out["view"] = json!({"external":external,"data":data});
    }
    reply(out, 200)
}

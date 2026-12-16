//! Verify and index remote public repositories using independently resolved DID documents.
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::StreamExt;
use ipld_core::ipld::Ipld;
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

/// Restrict resolver requests to supported DID methods and public HTTPS hosts.
fn document_url(did: &str) -> Option<String> {
    if let Some(id) = did.strip_prefix("did:plc:") {
        return (id.len() == 24
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b)))
        .then(|| format!("https://plc.directory/{did}"));
    }
    let mut parts = did.strip_prefix("did:web:")?.split(':');
    let host = parts.next()?;
    let path: Vec<_> = parts.collect();
    if path.iter().any(|s| {
        s.is_empty()
            || *s == "."
            || *s == ".."
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }) {
        return None;
    }
    let url = if path.is_empty() {
        format!("https://{host}/.well-known/did.json")
    } else {
        format!("https://{host}/{}/did.json", path.join("/"))
    };
    crate::atproto_oauth::public_https_url(&url)?;
    Some(url)
}

fn identity(doc: &Value, did: &str) -> Option<(String, Vec<u8>, bool)> {
    if doc["id"] != did {
        return None;
    }
    let key = doc["verificationMethod"].as_array()?.iter().find(|m| {
        (m["id"] == format!("{did}#atproto") || m["id"] == "#atproto")
            && m["controller"] == did
            && m["type"] == "Multikey"
    })?["publicKeyMultibase"]
        .as_str()?;
    let (base, bytes) = multibase::decode(key).ok()?;
    if base != multibase::Base::Base58Btc || bytes.len() != 35 {
        return None;
    }
    let p256 = match bytes[..2] {
        [0xe7, 0x01] => false,
        [0x80, 0x24] => true,
        _ => return None,
    };
    let service = doc["service"].as_array()?.iter().find(|s| {
        (s["id"] == "#atproto_pds" || s["id"] == format!("{did}#atproto_pds"))
            && s["type"] == "AtprotoPersonalDataServer"
    })?["serviceEndpoint"]
        .as_str()?;
    let url = crate::atproto_oauth::public_https_url(service)?;
    if url.path() != "/" || url.query().is_some() {
        return None;
    }
    Some((
        url.origin().ascii_serialization(),
        bytes[2..].to_vec(),
        p256,
    ))
}

async fn fetch_bytes(url: &str, max: usize) -> Option<Vec<u8>> {
    crate::atproto_oauth::public_https_url(url)?;
    let mut init = worker::RequestInit::new();
    init.with_redirect(worker::RequestRedirect::Error);
    let request = Request::new_with_init(url, &init).ok()?;
    let mut response = worker::Fetch::Request(request).send().await.ok()?;
    if response.status_code() != 200
        || response
            .headers()
            .get("content-length")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|n| n > max)
    {
        return None;
    }
    let mut stream = response.stream().ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.ok()?;
        if chunk.len() > max.saturating_sub(bytes.len()) {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

fn to_json(value: &Ipld) -> Value {
    match value {
        Ipld::Null => Value::Null,
        Ipld::Bool(v) => json!(v),
        Ipld::Integer(v) => json!(v.to_string().parse::<i64>().ok()),
        Ipld::Float(v) => json!(v),
        Ipld::String(v) => json!(v),
        Ipld::Bytes(v) => json!({"$bytes":STANDARD.encode(v)}),
        Ipld::Link(v) => json!({"$link":v.to_string()}),
        Ipld::List(v) => json!(v.iter().map(to_json).collect::<Vec<_>>()),
        Ipld::Map(v) => json!(
            v.iter()
                .map(|(k, v)| (k.clone(), to_json(v)))
                .collect::<std::collections::BTreeMap<_, _>>()
        ),
    }
}

/// Hydrate a post from a verified remote repository. The index is never a source of local identity.
pub(super) async fn post_view(env: &Env, uri: &str) -> Result<Option<Value>> {
    let Ok(parsed) = crate::atproto_data::parse_at_uri(uri) else {
        return Ok(None);
    };
    if parsed.collection != "app.bsky.feed.post" {
        return Ok(None);
    }
    let db = env.d1("DB")?;
    let row = db.prepare("SELECT r.did,r.cid,r.value_json,p.pds,p.indexed_at,profile.value_json AS profile_json,
      (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.like' AND json_extract(x.value_json,'$.subject.uri')=?1) AS likes,
      (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.post' AND json_extract(x.value_json,'$.reply.parent.uri')=?1) AS replies,
      (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.repost' AND json_extract(x.value_json,'$.subject.uri')=?1) AS reposts
      FROM atproto_federated_records r JOIN atproto_federated_repos p ON p.did=r.did
      LEFT JOIN atproto_federated_records profile ON profile.did=r.did AND profile.collection='app.bsky.actor.profile' AND profile.rkey='self'
      WHERE 'at://' || r.did || '/' || r.collection || '/' || r.rkey=?1")
      .bind_refs([&D1Type::Text(uri)])?.first::<Value>(None).await?;
    let Some(row) = row else { return Ok(None) };
    let record: Value = serde_json::from_str(row["value_json"].as_str().unwrap_or("{}"))
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let profile: Value =
        serde_json::from_str(row["profile_json"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
    // A handle is only trustworthy after bidirectional resolution. DID remains authoritative.
    let mut author = json!({"did":row["did"],"handle":"handle.invalid"});
    if let Some(name) = profile["displayName"].as_str() {
        author["displayName"] = json!(name);
    }
    if let Some(cid) = profile["avatar"]["ref"]["$link"].as_str() {
        let mut url = url::Url::parse(row["pds"].as_str().unwrap_or(""))
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        url.set_path("/xrpc/com.atproto.sync.getBlob");
        url.query_pairs_mut()
            .append_pair("did", row["did"].as_str().unwrap_or(""))
            .append_pair("cid", cid);
        author["avatar"] = json!(url.as_str());
    }
    Ok(Some(
        json!({"uri":uri,"cid":row["cid"],"author":author,"record":record,
       "indexedAt":row["indexed_at"],"likeCount":row["likes"],"replyCount":row["replies"],"repostCount":row["reposts"]}),
    ))
}

/// Replace a verified remote snapshot atomically. Only site moderators may initiate sync.
pub(super) async fn sync(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    let Some(user) = super::authenticated_user(&request, env).await? else {
        return error("AuthenticationRequired", 401);
    };
    if !super::authorize_user(
        &user,
        crate::authorization::Action::ManageReports,
        None,
        None,
    ) || !super::csrf_is_valid(&request, &user)?
    {
        return error("Forbidden", 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return error("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(did) = input["did"].as_str() else {
        return error("InvalidRequest", 400);
    };
    sync_did(did, env, origin.as_deref()).await
}

/// Refresh a previously approved repository using the same verification path as manual sync.
pub(super) async fn sync_did(did: &str, env: &Env, origin: Option<&str>) -> Result<Response> {
    let local: Option<i64> = env
        .d1("DB")?
        .prepare("SELECT 1 AS found FROM forum_accounts WHERE atproto_did=?1")
        .bind_refs([&D1Type::Text(did)])?
        .first(Some("found"))
        .await?;
    if local.is_some() {
        return error("LocalRepository", 409);
    }
    let Some(url) = document_url(did) else {
        return error("UnsupportedDid", 400);
    };
    let Some(doc) = fetch_bytes(&url, 65536)
        .await
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return error("IdentityResolutionFailed", 502);
    };
    let Some((pds, key, p256)) = identity(&doc, did) else {
        return error("InvalidDidDocument", 400);
    };
    let url = format!("{pds}/xrpc/com.atproto.sync.getRepo?did={did}");
    let Some(car) = fetch_bytes(&url, 8 * 1024 * 1024).await else {
        return error("RepositoryFetchFailed", 502);
    };
    let Ok(repo) = crate::atproto_repo::verify_repository_car_curve(&car, did, &key, p256) else {
        return error("InvalidRepository", 400);
    };
    if repo.records.len() > 5000 {
        return error("RepositoryTooLarge", 400);
    }
    let Ok((roots, blocks)) = crate::atproto_repo::read_car(&car) else {
        return error("InvalidRepository", 400);
    };
    let mut records = Vec::new();
    let mut total = 0usize;
    for (path, cid) in repo.records {
        let Some((collection, rkey)) = path.split_once('/') else {
            return error("InvalidRepository", 400);
        };
        let Some(bytes) = blocks.get(&cid) else {
            return error("InvalidRepository", 400);
        };
        let Ok(value) = serde_ipld_dagcbor::from_slice::<Ipld>(bytes) else {
            return error("InvalidRepository", 400);
        };
        let value = to_json(&value);
        let encoded =
            serde_json::to_string(&value).map_err(|e| worker::Error::RustError(e.to_string()))?;
        total += encoded.len();
        if total > 8 * 1024 * 1024 || encoded.len() > 65536 {
            return error("RepositoryTooLarge", 400);
        }
        records
            .push(json!({"collection":collection,"rkey":rkey,"cid":cid.to_string(),"value":value}));
    }
    let db = env.d1("DB")?;
    #[derive(serde::Deserialize)]
    struct Existing {
        rev: String,
        commit_cid: String,
    }
    let current = db
        .prepare("SELECT rev,commit_cid FROM atproto_federated_repos WHERE did=?1")
        .bind_refs([&D1Type::Text(did)])?
        .first::<Existing>(None)
        .await?;
    let commit = roots[0].to_string();
    if let Some(current) = current {
        if current.rev > repo.rev || (current.rev == repo.rev && current.commit_cid != commit) {
            return error("RevisionConflict", 409);
        }
        if current.rev == repo.rev {
            return super::api_cors_response(
                Response::from_json(&json!({"did":did,"rev":repo.rev,"unchanged":true}))?,
                origin,
            );
        }
    }
    // A database trigger rejects stale revisions inside the same transaction.
    let mut statements = vec![
        db.prepare("INSERT INTO atproto_federated_repos(did,pds,rev,commit_cid,indexed_at) VALUES (?1,?2,?3,?4,strftime('%Y-%m-%dT%H:%M:%fZ','now')) ON CONFLICT(did) DO UPDATE SET pds=excluded.pds,rev=excluded.rev,commit_cid=excluded.commit_cid,indexed_at=excluded.indexed_at")
            .bind_refs([&D1Type::Text(did), &D1Type::Text(&pds), &D1Type::Text(&repo.rev), &D1Type::Text(&commit)])?,
        db.prepare("DELETE FROM atproto_federated_records WHERE did=?1").bind_refs([&D1Type::Text(did)])?,
    ];
    // Bound JSON values stay below D1's per-value limit.
    let mut chunk = Vec::new();
    let mut chunk_size = 0;
    for record in &records {
        let size = serde_json::to_vec(record)
            .map_err(|e| worker::Error::RustError(e.to_string()))?
            .len();
        if !chunk.is_empty() && chunk_size + size > 500_000 {
            let encoded = serde_json::to_string(&chunk)
                .map_err(|e| worker::Error::RustError(e.to_string()))?;
            statements.push(db.prepare("INSERT INTO atproto_federated_records(did,collection,rkey,cid,value_json) SELECT ?1,json_extract(value,'$.collection'),json_extract(value,'$.rkey'),json_extract(value,'$.cid'),json_extract(value,'$.value') FROM json_each(?2)")
                .bind_refs([&D1Type::Text(did), &D1Type::Text(&encoded)])?);
            chunk.clear();
            chunk_size = 0;
        }
        chunk.push(record);
        chunk_size += size;
    }
    if !chunk.is_empty() {
        let encoded =
            serde_json::to_string(&chunk).map_err(|e| worker::Error::RustError(e.to_string()))?;
        statements.push(db.prepare("INSERT INTO atproto_federated_records(did,collection,rkey,cid,value_json) SELECT ?1,json_extract(value,'$.collection'),json_extract(value,'$.rkey'),json_extract(value,'$.cid'),json_extract(value,'$.value') FROM json_each(?2)")
            .bind_refs([&D1Type::Text(did), &D1Type::Text(&encoded)])?);
    }
    db.batch(statements).await?;
    super::api_cors_response(
        Response::from_json(&json!({"did":did,"rev":repo.rev,"records":records.len()}))?,
        origin,
    )
}

/// Refresh one approved remote repository per tick, including failed attempts in the rotation.
pub(super) async fn refresh_next(env: &Env) -> Result<()> {
    let db = env.d1("DB")?;
    let row = db.prepare("SELECT did FROM atproto_federated_repos ORDER BY COALESCE(last_attempt_at,'') ASC,did LIMIT 1")
        .first::<Value>(None).await?;
    let Some(did) = row.as_ref().and_then(|r| r["did"].as_str()) else {
        return Ok(());
    };
    db.prepare("UPDATE atproto_federated_repos SET last_attempt_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE did=?1")
        .bind_refs([&D1Type::Text(did)])?.run().await?;
    let response = sync_did(did, env, None).await?;
    if response.status_code() >= 400 {
        worker::console_warn!(
            "Remote repository refresh returned HTTP {}",
            response.status_code()
        );
    }
    Ok(())
}

/// Project the public profile from verified records without creating a local account.
pub(super) async fn profile_view(env: &Env, did: &str) -> Result<Option<Value>> {
    if !did.starts_with("did:") {
        return Ok(None);
    }
    let row = env.d1("DB")?.prepare("SELECT p.did,p.pds,p.indexed_at,r.value_json,
      (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.did=p.did AND x.collection='app.bsky.feed.post') AS posts,
      (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.did=p.did AND x.collection='app.bsky.graph.follow') AS follows,
      (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.graph.follow' AND json_extract(x.value_json,'$.subject')=p.did) AS followers
      FROM atproto_federated_repos p LEFT JOIN atproto_federated_records r ON r.did=p.did AND r.collection='app.bsky.actor.profile' AND r.rkey='self' WHERE p.did=?1")
      .bind_refs([&D1Type::Text(did)])?.first::<Value>(None).await?;
    let Some(row) = row else { return Ok(None) };
    let profile: Value =
        serde_json::from_str(row["value_json"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
    let mut out = json!({"did":did,"handle":"handle.invalid","indexedAt":row["indexed_at"],
        "postsCount":row["posts"],"followsCount":row["follows"],"followersCount":row["followers"]});
    for (source, dest) in [
        ("displayName", "displayName"),
        ("description", "description"),
    ] {
        if let Some(v) = profile.get(source) {
            out[dest] = v.clone();
        }
    }
    if let Some(cid) = profile["avatar"]["ref"]["$link"].as_str() {
        let mut url = url::Url::parse(row["pds"].as_str().unwrap_or(""))
            .map_err(|e| worker::Error::RustError(e.to_string()))?;
        url.set_path("/xrpc/com.atproto.sync.getBlob");
        url.query_pairs_mut()
            .append_pair("did", did)
            .append_pair("cid", cid);
        out["avatar"] = json!(url.as_str());
    }
    Ok(Some(out))
}

/// Return a cursor-paginated author feed for an indexed remote DID.
pub(super) async fn author_feed(
    env: &Env,
    did: &str,
    limit: u32,
    cursor: &str,
) -> Result<Option<Value>> {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    if profile_view(env, did).await?.is_none() {
        return Ok(None);
    }
    let after: Option<String> = if cursor.is_empty() {
        Some(String::new())
    } else {
        URL_SAFE_NO_PAD
            .decode(cursor)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    };
    let Some(after) = after else {
        return Err(worker::Error::RustError("Invalid cursor".into()));
    };
    let rows = env.d1("DB")?.prepare("SELECT rkey FROM atproto_federated_records WHERE did=?1 AND collection='app.bsky.feed.post' AND (?2='' OR rkey<?2) ORDER BY rkey DESC LIMIT ?3")
      .bind_refs([&D1Type::Text(did),&D1Type::Text(&after),&D1Type::Integer(limit as i32+1)])?.all().await?.results::<Value>()?;
    let next = if rows.len() > limit as usize {
        rows[limit as usize - 1]["rkey"]
            .as_str()
            .map(|key| URL_SAFE_NO_PAD.encode(key))
    } else {
        None
    };
    let mut feed = Vec::new();
    for row in rows.iter().take(limit as usize) {
        let uri = format!(
            "at://{did}/app.bsky.feed.post/{}",
            row["rkey"].as_str().unwrap_or("")
        );
        if let Some(post) = post_view(env, &uri).await? {
            feed.push(json!({"post":post}));
        }
    }
    Ok(Some(json!({"feed":feed,"cursor":next})))
}

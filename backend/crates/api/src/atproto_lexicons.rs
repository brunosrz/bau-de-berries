//! Resolve Lexicons through their DNS authority and the authoritative repository.
fn authority(nsid: &str) -> Option<String> {
    if !crate::atproto_data::valid_nsid(nsid) {
        return None;
    }
    let mut parts: Vec<_> = nsid.split('.').collect();
    parts.pop()?;
    parts.reverse();
    Some(format!("_lexicon.{}", parts.join(".").to_ascii_lowercase()))
}

fn dns_did(answer: &serde_json::Value, name: &str) -> Option<String> {
    if answer["Status"] != 0 {
        return None;
    }
    let mut dids = std::collections::BTreeSet::new();
    for record in answer["Answer"].as_array()? {
        if record["type"] != 16
            || !record["name"]
                .as_str()
                .is_some_and(|n| n.trim_end_matches('.').eq_ignore_ascii_case(name))
        {
            continue;
        }
        let text = record["data"]
            .as_str()?
            .trim_matches('"')
            .replace("\" \"", "");
        if let Some(did) = text.strip_prefix("did=")
            && crate::atproto_data::document_url(did).is_some()
        {
            dids.insert(did.to_owned());
        }
    }
    if dids.len() == 1 {
        dids.into_iter().next()
    } else {
        None
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn resolve(
    request: worker::Request,
    env: &worker::Env,
) -> worker::Result<worker::Response> {
    use serde_json::{Value, json};
    use worker::{D1Type, Method, Response};
    let origin = request.headers().get("Origin")?;
    let fail = |name: &str, status| {
        super::api_cors_response(
            Response::from_json(&json!({"error":name}))?.with_status(status),
            origin.as_deref(),
        )
    };
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return fail("OriginNotAllowed", 403);
    }
    if request.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    let nsid = request
        .url()?
        .query_pairs()
        .find(|(k, _)| k == "nsid")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    let Some(name) = authority(&nsid) else {
        return fail("InvalidRequest", 400);
    };
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let mut dns = url::Url::parse("https://cloudflare-dns.com/dns-query").unwrap();
    dns.query_pairs_mut()
        .append_pair("name", &name)
        .append_pair("type", "TXT");
    let mut init = worker::RequestInit::new();
    let headers = worker::Headers::new();
    headers.set("Accept", "application/dns-json")?;
    init.with_headers(headers)
        .with_redirect(worker::RequestRedirect::Error);
    let req = worker::Request::new_with_init(dns.as_str(), &init)?;
    let mut response = worker::Fetch::Request(req).send().await?;
    if response.status_code() != 200 {
        return fail("LexiconNotFound", 400);
    }
    let bytes = response.bytes().await?;
    if bytes.len() > 65536 {
        return fail("LexiconNotFound", 400);
    }
    let answer: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let Some(did) = dns_did(&answer, &name) else {
        return fail("LexiconNotFound", 400);
    };
    let db = env.d1("DB")?;
    let local = db.prepare("SELECT r.cid,r.value_json FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
      WHERE a.status='active' AND a.atproto_did=?1 AND r.collection='com.atproto.lexicon.schema' AND r.rkey=?2")
      .bind_refs([&D1Type::Text(&did),&D1Type::Text(&nsid)])?.first::<Value>(None).await?;
    let (cid, value) = if let Some(row) = local {
        let value = serde_json::from_str::<Value>(row["value_json"].as_str().unwrap_or(""))
            .unwrap_or(Value::Null);
        (row["cid"].clone(), value)
    } else {
        let Some(doc_url) = crate::atproto_data::document_url(&did) else {
            return fail("LexiconNotFound", 400);
        };
        let Some(doc) = super::atproto_federation::fetch_bytes(&doc_url, 65536)
            .await
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return fail("LexiconNotFound", 400);
        };
        let Some((pds, _, _)) = super::atproto_federation::identity(&doc, &did) else {
            return fail("LexiconNotFound", 400);
        };
        let mut url = url::Url::parse(&pds).map_err(|e| worker::Error::RustError(e.to_string()))?;
        url.set_path("/xrpc/com.atproto.repo.getRecord");
        url.query_pairs_mut()
            .append_pair("repo", &did)
            .append_pair("collection", "com.atproto.lexicon.schema")
            .append_pair("rkey", &nsid);
        let Some(record) = super::atproto_federation::fetch_bytes(url.as_str(), 1_000_000)
            .await
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return fail("LexiconNotFound", 400);
        };
        (record["cid"].clone(), record["value"].clone())
    };
    if value["$type"] != "com.atproto.lexicon.schema"
        || value["id"] != nsid
        || value["lexicon"] != 1
        || !value["defs"]
            .as_object()
            .is_some_and(|defs| !defs.is_empty())
        || crate::atproto_data::record_cid(&value, "com.atproto.lexicon.schema")
            .ok()
            .map(|c| c.to_string())
            .as_deref()
            != cid.as_str()
    {
        return fail("LexiconNotFound", 400);
    }
    let mut schema = value;
    if let Some(map) = schema.as_object_mut() {
        map.remove("$type");
    }
    let mut result = super::api_cors_response(
        Response::from_json(
            &json!({"uri":format!("at://{did}/com.atproto.lexicon.schema/{nsid}"),"cid":cid,"schema":schema}),
        )?,
        origin.as_deref(),
    )?;
    result.headers_mut().set("Cache-Control", "no-store")?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_exact_authority_only() {
        assert_eq!(
            authority("app.bsky.feed.post").as_deref(),
            Some("_lexicon.feed.bsky.app")
        );
        assert!(authority("invalid").is_none());
        let response = serde_json::json!({"Status":0,"Answer":[
            {"name":"_lexicon.feed.bsky.app.","type":16,"data":"\"did=did:plc:abcdefghijklmnopqrstuvwx\""}
        ]});
        assert_eq!(
            dns_did(&response, "_lexicon.feed.bsky.app").as_deref(),
            Some("did:plc:abcdefghijklmnopqrstuvwx")
        );
        assert!(dns_did(&response, "_lexicon.bsky.app").is_none());
    }
    #[test]
    fn rejects_ambiguous_dns_authority() {
        let response = serde_json::json!({"Status":0,"Answer":[
          {"name":"_lexicon.example.com.","type":16,"data":"\"did=did:plc:abcdefghijklmnopqrstuvwx\""},
          {"name":"_lexicon.example.com.","type":16,"data":"\"did=did:plc:abcdefghijklmnopqrstuvwy\""}
        ]});
        assert!(dns_did(&response, "_lexicon.example.com").is_none());
    }
}

//! Validation shared by the AT Protocol OAuth authorization server.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use url::Url;

#[derive(Debug, Deserialize)]
pub struct ClientMetadata {
    pub client_id: String,
    pub redirect_uris: Vec<String>,
    pub scope: String,
    pub response_types: Vec<String>,
    pub grant_types: Vec<String>,
    pub token_endpoint_auth_method: String,
    pub dpop_bound_access_tokens: bool,
    pub application_type: Option<String>,
    pub token_endpoint_auth_signing_alg: Option<String>,
    pub jwks: Option<serde_json::Value>,
    pub jwks_uri: Option<String>,
}

#[derive(Debug)]
pub struct AuthorizationRequest {
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
    pub state: String,
    pub challenge: String,
    pub login_hint: Option<String>,
}

pub fn public_https_url(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port().is_some()
        || host.parse::<std::net::IpAddr>().is_ok()
        || host.starts_with('[')
        || !host.contains('.')
        || host.ends_with('.')
        || [
            ".localhost",
            ".local",
            ".internal",
            ".home",
            ".test",
            ".invalid",
        ]
        .iter()
        .any(|suffix| host.ends_with(suffix))
    {
        return None;
    }
    Some(url)
}

pub fn validate_client(client: &ClientMetadata, client_id: &str) -> bool {
    let Some(id_url) = public_https_url(client_id) else {
        return false;
    };
    if id_url.path() == "/"
        || id_url.query().is_some()
        || client.client_id != client_id
        || !client.dpop_bound_access_tokens
        || !client.response_types.iter().any(|v| v == "code")
        || !client.grant_types.iter().any(|v| v == "authorization_code")
        || !client.scope.split_whitespace().any(|v| v == "atproto")
        || client.redirect_uris.is_empty()
        || client.redirect_uris.len() > 32
    {
        return false;
    }
    let native = client.application_type.as_deref() == Some("native");
    if client
        .application_type
        .as_deref()
        .is_some_and(|v| !matches!(v, "web" | "native"))
    {
        return false;
    }
    if !client.redirect_uris.iter().all(|uri| {
        let Ok(url) = Url::parse(uri) else {
            return false;
        };
        if url.fragment().is_some() || !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        if url.scheme() == "https" {
            return public_https_url(uri).is_some() && (!native || url.origin() == id_url.origin());
        }
        if native && url.scheme() == "http" {
            return matches!(url.host_str(), Some("127.0.0.1" | "[::1]"));
        }
        let reverse = id_url
            .host_str()
            .unwrap_or_default()
            .split('.')
            .rev()
            .collect::<Vec<_>>()
            .join(".");
        native
            && url.host_str().is_none()
            && uri.starts_with(&format!("{reverse}:/"))
            && !uri.starts_with(&format!("{reverse}://"))
    }) {
        return false;
    }
    match client.token_endpoint_auth_method.as_str() {
        "none" => {
            client.jwks.is_none()
                && client.jwks_uri.is_none()
                && client.token_endpoint_auth_signing_alg.is_none()
        }
        "private_key_jwt" => {
            client.token_endpoint_auth_signing_alg.as_deref() == Some("ES256")
                && (client.jwks.is_some()
                    ^ client
                        .jwks_uri
                        .as_ref()
                        .is_some_and(|uri| public_https_url(uri).is_some()))
        }
        _ => false,
    }
}

fn redirect_matches(client_id: &str, registered: &str, requested: &str) -> bool {
    if registered == requested {
        return true;
    }
    let Ok(client) = Url::parse(client_id) else {
        return false;
    };
    if client.scheme() != "http"
        || client.host_str() != Some("localhost")
        || client.port().is_some()
        || client.path() != "/"
    {
        return false;
    }
    let (Ok(mut expected), Ok(mut actual)) = (Url::parse(registered), Url::parse(requested)) else {
        return false;
    };
    if expected.scheme() != "http"
        || !matches!(expected.host_str(), Some("127.0.0.1" | "[::1]"))
        || expected.host_str() != actual.host_str()
        || actual.scheme() != "http"
    {
        return false;
    }
    expected.set_port(None).is_ok() && actual.set_port(None).is_ok() && expected == actual
}

pub fn parse_request(body: &str, client: &ClientMetadata) -> Option<AuthorizationRequest> {
    if body.len() > 16384 {
        return None;
    }
    let mut fields = BTreeMap::new();
    for (key, value) in url::form_urlencoded::parse(body.as_bytes()) {
        if fields
            .insert(key.into_owned(), value.into_owned())
            .is_some()
        {
            return None;
        }
    }
    let get = |key: &str| fields.get(key).map(String::as_str);
    let client_id = get("client_id")?;
    let redirect = get("redirect_uri")?;
    let scope = get("scope")?;
    let state = get("state")?;
    let challenge = get("code_challenge")?;
    let challenge_bytes = URL_SAFE_NO_PAD.decode(challenge).ok()?;
    if client_id != client.client_id
        || get("response_type")? != "code"
        || get("code_challenge_method")? != "S256"
        || challenge_bytes.len() != 32
        || URL_SAFE_NO_PAD.encode(&challenge_bytes) != challenge
        || state.is_empty()
        || state.len() > 1024
        || !client
            .redirect_uris
            .iter()
            .any(|v| redirect_matches(client_id, v, redirect))
        || !scope.split_whitespace().any(|v| v == "atproto")
        || scope.split_whitespace().any(|v| {
            !supported_scope(v) || !client.scope.split_whitespace().any(|allowed| allowed == v)
        })
    {
        return None;
    }
    Some(AuthorizationRequest {
        client_id: client_id.into(),
        redirect_uri: redirect.into(),
        scope: scope.into(),
        state: state.into(),
        challenge: challenge.into(),
        login_hint: get("login_hint").map(str::to_owned),
    })
}

pub fn verify_pkce(verifier: &str, challenge: &str) -> bool {
    (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._~".contains(&c))
        && URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())) == challenge
}

#[cfg(test)]
mod tests {
    use super::*;
    fn client() -> ClientMetadata {
        serde_json::from_value(serde_json::json!({"client_id":"https://client.example/oauth.json",
            "redirect_uris":["https://client.example/callback"],"scope":"atproto transition:generic",
            "response_types":["code"],"grant_types":["authorization_code","refresh_token"],
            "token_endpoint_auth_method":"none","dpop_bound_access_tokens":true})).unwrap()
    }
    #[test]
    fn validates_metadata_and_rejects_unsafe_urls() {
        let c = client();
        assert!(validate_client(&c, &c.client_id));
        for url in [
            "http://client.example/a",
            "https://127.0.0.1/a",
            "https://[::1]/a",
            "https://user@client.example/a",
            "https://host.local/a",
            "https://client.example/a#x",
        ] {
            assert!(public_https_url(url).is_none(), "{url}");
        }
        assert!(!validate_client(&c, "https://other.example/oauth.json"));
    }
    #[test]
    fn enforces_pkce_redirect_scope_and_unique_fields() {
        let c = client();
        let verifier = "a".repeat(43);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let form = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("client_id", &c.client_id)
            .append_pair("redirect_uri", &c.redirect_uris[0])
            .append_pair("scope", "atproto")
            .append_pair("state", "state")
            .append_pair("response_type", "code")
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge)
            .finish();
        assert!(parse_request(&form, &c).is_some());
        assert!(parse_request(&(form.clone() + "&state=other"), &c).is_none());
        assert!(parse_request(&form.replace("S256", "plain"), &c).is_none());
        assert!(verify_pkce(&verifier, &challenge));
        assert!(!verify_pkce(&"b".repeat(43), &challenge));
    }
}

/// Verify a confidential client's private_key_jwt and return its stable key binding and replay ID.
pub fn verify_client_assertion(
    assertion: &str,
    jwks: &serde_json::Value,
    client_id: &str,
    issuer: &str,
    now: i64,
) -> Option<(String, String)> {
    verify_client_jwt(assertion, jwks, client_id, issuer, now, None)
}

pub fn verify_client_jwt(
    assertion: &str, jwks: &serde_json::Value, client_id: &str, issuer: &str,
    now: i64, typ: Option<&str>,
) -> Option<(String, String)> {
    use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
    if assertion.len() > 8192 {
        return None;
    }
    let parts: Vec<_> = assertion.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let header: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).ok()?).ok()?;
    let claims: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).ok()?).ok()?;
    let kid = header["kid"].as_str();
    if (typ.is_none() && kid.is_none()) || typ.is_some_and(|t| header["typ"] != t)
        || header["alg"] != "ES256"
        || header.get("jwk").is_some()
        || header.get("crit").is_some()
        || claims["iss"] != client_id
        || claims["sub"] != client_id
        || claims["aud"] != issuer
    {
        return None;
    }
    let iat = claims["iat"].as_i64()?;
    let exp = claims["exp"].as_i64()?;
    let jti = claims["jti"].as_str()?;
    if iat > now + 30
        || iat < now - 300
        || exp <= now
        || exp > iat + 300
        || jti.is_empty()
        || jti.len() > 256
    {
        return None;
    }
    let keys = jwks["keys"].as_array()?;
    let matching: Vec<_> = keys.iter().filter(|key| match kid {
        Some(id) => key["kid"] == id,
        None => keys.len() == 1,
    }).collect();
    if matching.len() != 1 {
        return None;
    }
    let jwk = matching[0];
    if jwk["kty"] != "EC"
        || jwk["crv"] != "P-256"
        || jwk.get("d").is_some()
        || jwk.get("alg").is_some_and(|v| v != "ES256")
        || jwk.get("use").is_some_and(|v| v != "sig")
    {
        return None;
    }
    let x = jwk["x"].as_str()?;
    let y = jwk["y"].as_str()?;
    let xb = URL_SAFE_NO_PAD.decode(x).ok()?;
    let yb = URL_SAFE_NO_PAD.decode(y).ok()?;
    if xb.len() != 32 || yb.len() != 32 {
        return None;
    }
    let mut point = vec![4];
    point.extend(xb);
    point.extend(yb);
    let key = VerifyingKey::from_sec1_bytes(&point).ok()?;
    let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(parts[2]).ok()?).ok()?;
    key.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
        .ok()?;
    let canonical = format!(r#"{{"crv":"P-256","kty":"EC","x":"{x}","y":"{y}"}}"#);
    let thumbprint = URL_SAFE_NO_PAD.encode(Sha256::digest(canonical.as_bytes()));
    Some((
        serde_json::json!({"kid":kid,"alg":"ES256","jkt":thumbprint}).to_string(),
        jti.into(),
    ))
}

/// Parse a directly requested repository permission. Unknown parameters fail closed.
pub fn repo_permission(scope: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (resource, query) = scope.split_once('?').unwrap_or((scope, ""));
    let positional = resource.strip_prefix("repo:");
    if positional.is_none() && resource != "repo" {
        return None;
    }
    let mut collections = Vec::new();
    let mut actions = Vec::new();
    if let Some(value) = positional {
        let encoded = format!("v={value}");
        let (_, decoded) = url::form_urlencoded::parse(encoded.as_bytes()).next()?;
        collections.push(decoded.into_owned());
    }
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "collection" if positional.is_none() => collections.push(value.into_owned()),
            "action" => actions.push(value.into_owned()),
            _ => return None,
        }
    }
    if collections.is_empty()
        || collections
            .iter()
            .any(|v| v != "*" && !crate::atproto_data::valid_nsid(v))
        || actions
            .iter()
            .any(|v| !matches!(v.as_str(), "create" | "update" | "delete"))
    {
        return None;
    }
    Some((collections, actions))
}

pub fn permits_record(scope: &str, collection: &str, action: &str) -> bool {
    scope.split_whitespace().any(|permission| {
        if permission == "transition:generic" {
            return true;
        }
        repo_permission(permission).is_some_and(|(collections, actions)| {
            collections.iter().any(|v| v == "*" || v == collection)
                && (actions.is_empty() || actions.iter().any(|v| v == action))
        })
    })
}

/// Account-level permissions are deliberately separate from repository record writes.
pub fn account_permission(scope: &str) -> Option<(&str, &str)> {
    let (resource, query) = scope.split_once('?').unwrap_or((scope, ""));
    let attr = resource.strip_prefix("account:")?;
    let mut action = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key != "action" || action.is_some() { return None; }
        action = Some(value.into_owned());
    }
    match (attr, action.as_deref().unwrap_or("read")) {
        ("email", "read") => Some(("email", "read")),
        ("email", "manage") => Some(("email", "manage")),
        ("repo", "read") => Some(("repo", "read")),
        ("repo", "manage") => Some(("repo", "manage")),
        _ => None,
    }
}

pub fn permits_account(scope: &str, attr: &str, action: &str) -> bool {
    scope.split_whitespace().any(|s| account_permission(s).is_some_and(|(a, granted)|
        a == attr && (granted == action || granted == "manage" && action == "read")))
}

/// Parse a blob permission without accepting unknown parameters.
pub fn blob_permission(scope: &str) -> Option<Vec<String>> {
    let (resource, query) = scope.split_once('?').unwrap_or((scope, ""));
    let mut accepts = Vec::new();
    if let Some(value) = resource.strip_prefix("blob:") {
        accepts.push(value.to_owned());
    } else if resource != "blob" {
        return None;
    }
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key != "accept" { return None; }
        accepts.push(value.into_owned());
    }
    if accepts.is_empty() || accepts.len() > 32 || accepts.iter().any(|mime| {
        let Some((kind, subtype)) = mime.split_once('/') else { return true; };
        let token = |s: &str| !s.is_empty() && s.bytes().all(|c|
            c.is_ascii_lowercase() || c.is_ascii_digit() || b"!#$&^_.+-".contains(&c));
        !(mime == "*/*" || (token(kind) && (subtype == "*" || token(subtype))))
    }) { return None; }
    Some(accepts)
}

pub fn permits_blob(scope: &str, mime: &str) -> bool {
    scope.split_whitespace().any(|permission| permission == "transition:generic" ||
        blob_permission(permission).is_some_and(|types| types.iter().any(|pattern|
            pattern == "*/*" || pattern == mime ||
            pattern.strip_suffix("/*").is_some_and(|kind|
                mime.split_once('/').is_some_and(|(actual, _)| actual == kind)))))
}

fn supported_scope(scope: &str) -> bool {
    matches!(
        scope,
        "atproto"
            | "transition:generic"
            | "transition:email"
            | "transition:chat.bsky"
            | "account:email"
    ) || repo_permission(scope).is_some() || blob_permission(scope).is_some() || account_permission(scope).is_some()
}

#[cfg(test)]
mod permission_tests {
    use super::*;

    #[test]
    fn account_management_is_distinct_from_record_writes() {
        assert!(permits_account("atproto account:repo?action=manage", "repo", "manage"));
        assert!(!permits_account("account:repo", "repo", "manage"));
        assert!(!permits_account("repo:*", "repo", "manage"));
        assert!(permits_account("account:email?action=manage", "email", "read"));
        assert!(account_permission("account:repo?action=manage&extra=1").is_none());
    }

    #[test]
    fn blob_scopes_are_mime_limited_and_fail_closed() {
        assert!(permits_blob("atproto blob:image/*", "image/png"));
        assert!(!permits_blob("atproto blob:image/*", "video/mp4"));
        assert!(permits_blob("blob?accept=image%2Fpng&accept=video%2Fmp4", "video/mp4"));
        assert!(!permits_blob("blob:*/*?unknown=yes", "image/png"));
        assert!(blob_permission("blob:*/png").is_none());
        assert!(blob_permission("blob:image/png?unknown=yes").is_none());
    }

    #[test]
    fn record_permissions_are_collection_and_action_specific() {
        let scope = "atproto repo:app.bsky.feed.post?action=create&action=delete";
        assert!(permits_record(scope, "app.bsky.feed.post", "create"));
        assert!(permits_record(scope, "app.bsky.feed.post", "delete"));
        assert!(!permits_record(scope, "app.bsky.feed.post", "update"));
        assert!(!permits_record(scope, "app.bsky.feed.like", "create"));
        assert!(permits_record(
            "atproto repo:*?action=delete",
            "app.bsky.feed.like",
            "delete"
        ));
        assert!(permits_record(
            "atproto repo?collection=app.bsky.feed.post&collection=app.bsky.feed.like",
            "app.bsky.feed.like",
            "update"
        ));
        assert!(!permits_record(
            "atproto repo:app.bsky.feed.post?unknown=1",
            "app.bsky.feed.post",
            "create"
        ));
        assert!(!permits_record(
            "atproto repo:app.bsky.feed.post?collection=app.bsky.feed.like",
            "app.bsky.feed.post",
            "create"
        ));
        assert!(!permits_record("atproto", "app.bsky.feed.post", "create"));
    }
}

#[cfg(test)]
mod client_attestation_tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Signer};

    #[test]
    fn attestation_requires_matching_type_audience_and_published_key() {
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let point = key.verifying_key().to_encoded_point(false);
        let jwks = serde_json::json!({"keys":[{"kty":"EC","crv":"P-256",
            "x":URL_SAFE_NO_PAD.encode(point.x().unwrap()),
            "y":URL_SAFE_NO_PAD.encode(point.y().unwrap())}]});
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"ES256","typ":"atproto-client-attestation+jwt"}"#);
        let payload = URL_SAFE_NO_PAD.encode(br#"{"iss":"https://app.example/client","sub":"https://app.example/client","aud":"did:web:example.com#atproto_pds","iat":100,"exp":160,"jti":"unique"}"#);
        let input = format!("{header}.{payload}");
        let sig: p256::ecdsa::Signature = key.sign(input.as_bytes());
        let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()));
        let check = |aud, typ| verify_client_jwt(&token, &jwks, "https://app.example/client", aud, 120, Some(typ)).is_some();
        assert!(check("did:web:example.com#atproto_pds", "atproto-client-attestation+jwt"));
        assert!(!check("did:web:other#atproto_pds", "atproto-client-attestation+jwt"));
        assert!(!check("did:web:example.com#atproto_pds", "JWT"));
    }
}

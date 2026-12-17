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
    assertion: &str,
    jwks: &serde_json::Value,
    client_id: &str,
    issuer: &str,
    now: i64,
    typ: Option<&str>,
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
    if (typ.is_none() && kid.is_none())
        || typ.is_some_and(|t| header["typ"] != t)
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
    let matching: Vec<_> = keys
        .iter()
        .filter(|key| match kid {
            Some(id) => key["kid"] == id,
            None => keys.len() == 1,
        })
        .collect();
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
        if key != "action" || action.is_some() {
            return None;
        }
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
    scope.split_whitespace().any(|s| {
        account_permission(s).is_some_and(|(a, granted)| {
            a == attr && (granted == action || granted == "manage" && action == "read")
        })
    })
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
        if key != "accept" {
            return None;
        }
        accepts.push(value.into_owned());
    }
    if accepts.is_empty()
        || accepts.len() > 32
        || accepts.iter().any(|mime| {
            let Some((kind, subtype)) = mime.split_once('/') else {
                return true;
            };
            let token = |s: &str| {
                !s.is_empty()
                    && s.bytes().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || b"!#$&^_.+-".contains(&c)
                    })
            };
            !(mime == "*/*" || (token(kind) && (subtype == "*" || token(subtype))))
        })
    {
        return None;
    }
    Some(accepts)
}

pub fn permits_blob(scope: &str, mime: &str) -> bool {
    scope.split_whitespace().any(|permission| {
        permission == "transition:generic"
            || blob_permission(permission).is_some_and(|types| {
                types.iter().any(|pattern| {
                    pattern == "*/*"
                        || pattern == mime
                        || pattern.strip_suffix("/*").is_some_and(|kind| {
                            mime.split_once('/')
                                .is_some_and(|(actual, _)| actual == kind)
                        })
                })
            })
    })
}

/// Parse an include scope and its optional inherited RPC audience.
pub fn include_scope(scope: &str) -> Option<(&str, Option<String>)> {
    let (resource, query) = scope.split_once('?').unwrap_or((scope, ""));
    let nsid = resource.strip_prefix("include:")?;
    if !crate::atproto_data::valid_nsid(nsid) {
        return None;
    }
    let mut audience = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key != "aud"
            || audience.is_some()
            || !value.starts_with("did:")
            || !value.contains('#')
            || value.len() > 2048
        {
            return None;
        }
        audience = Some(value.into_owned());
    }
    Some((nsid, audience))
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpacePermission {
    pub space_type: String,
    pub authority: String,
    pub skey: String,
    pub collections: Vec<String>,
    pub actions: Vec<String>,
    pub manage: Vec<String>,
}

pub fn space_permission(scope: &str) -> Option<SpacePermission> {
    let (resource, query) = scope.split_once('?').unwrap_or((scope, ""));
    let mut types = Vec::new();
    if let Some(t) = resource.strip_prefix("space:") {
        types.push(t.to_owned());
    } else if resource != "space" {
        return None;
    }
    let mut authority = None;
    let mut skey = None;
    let mut collections = Vec::new();
    let mut actions = Vec::new();
    let mut manage = Vec::new();
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "spaceType" if resource == "space" => types.push(value.into_owned()),
            "authority" if authority.is_none() => authority = Some(value.into_owned()),
            "skey" if skey.is_none() => skey = Some(value.into_owned()),
            "collection" => collections.push(value.into_owned()),
            "action" => actions.push(value.into_owned()),
            "manage" => manage.push(value.into_owned()),
            _ => return None,
        }
    }
    if types.len() != 1
        || !(types[0] == "*" || crate::atproto_data::valid_nsid(&types[0]))
        || collections.len() > 128
        || actions.len() > 5
        || manage.len() > 3
        || collections
            .iter()
            .any(|c| c != "*" && !crate::atproto_data::valid_nsid(c))
        || actions.iter().any(|a| {
            !matches!(
                a.as_str(),
                "read" | "read_self" | "create" | "update" | "delete"
            )
        })
        || manage
            .iter()
            .any(|a| !matches!(a.as_str(), "create" | "update" | "delete"))
    {
        return None;
    }
    let authority = authority.unwrap_or_else(|| "self".into());
    let skey = skey.unwrap_or_else(|| "*".into());
    if !(matches!(authority.as_str(), "self" | "*")
        || crate::atproto_data::document_url(&authority).is_some())
        || !(skey == "*"
            || crate::atproto_data::valid_rkey(&skey) && !matches!(skey.as_str(), "." | ".."))
    {
        return None;
    }
    Some(SpacePermission {
        space_type: types.remove(0),
        authority,
        skey,
        collections,
        actions,
        manage,
    })
}

/// Check one operation against one complete grant, without combining constraints
/// from unrelated grants. An absent collection list requires the declared type collections.
#[allow(clippy::too_many_arguments)]
pub fn permits_space(
    scope: &str,
    kind: &str,
    authority: &str,
    actor: &str,
    key: &str,
    action: &str,
    collection: Option<&str>,
    declared: &[String],
    management: bool,
) -> bool {
    scope.split_whitespace().any(|s| {
        space_permission(s).is_some_and(|p| {
            (p.space_type == "*" || p.space_type == kind)
                && (p.authority == "*"
                    || p.authority == authority
                    || p.authority == "self" && authority == actor)
                && (p.skey == "*" || p.skey == key)
                && if management {
                    p.manage.iter().any(|a| a == action)
                } else {
                    let action_ok = p.actions.is_empty()
                        || p.actions
                            .iter()
                            .any(|a| a == action || a == "read" && action == "read_self");
                    let collection_ok = collection.is_none_or(|c| {
                        let allowed = if p.collections.is_empty() {
                            declared
                        } else {
                            &p.collections
                        };
                        allowed.iter().any(|v| v == "*" || v == c)
                    });
                    action_ok && collection_ok
                }
        })
    })
}

/// A listing must be covered in its entirety by a grant, including its filters.
pub fn permits_space_listing(
    scope: &str,
    actor: &str,
    kind: Option<&str>,
    authority: Option<&str>,
) -> bool {
    scope
        .split_whitespace()
        .filter_map(space_permission)
        .any(|p| {
            let granted_authority = if p.authority == "self" {
                actor
            } else {
                &p.authority
            };
            (p.space_type == "*" || kind.is_some_and(|k| k == p.space_type))
                && (granted_authority == "*" || authority.is_some_and(|a| a == granted_authority))
                && p.skey == "*"
                && (p.actions.is_empty()
                    || p.actions
                        .iter()
                        .any(|a| matches!(a.as_str(), "read" | "read_self")))
        })
}

/// Identity permissions cannot be bundled in permission sets.
pub fn permits_identity(scope: &str, attribute: &str) -> bool {
    scope.split_whitespace().any(|s| {
        s == "transition:generic"
            || s.split_once('?')
                .map_or(
                    s,
                    |(resource, query)| {
                        if query.is_empty() { resource } else { "" }
                    },
                )
                .strip_prefix("identity:")
                .is_some_and(|attr| attr == "*" || attr == attribute)
    })
}

/// Parse an RPC permission, requiring a service audience.
pub fn rpc_permission(scope: &str) -> Option<(Vec<String>, String)> {
    let (resource, query) = scope.split_once('?').unwrap_or((scope, ""));
    let mut methods = Vec::new();
    if let Some(method) = resource.strip_prefix("rpc:") {
        methods.push(method.to_owned());
    } else if resource != "rpc" {
        return None;
    }
    let mut audience = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "lxm" if resource == "rpc" => methods.push(value.into_owned()),
            "aud" if audience.is_none() => audience = Some(value.into_owned()),
            _ => return None,
        }
    }
    let aud = audience?;
    if methods.is_empty()
        || methods.len() > 64
        || methods
            .iter()
            .any(|m| m != "*" && !crate::atproto_data::valid_nsid(m))
        || !(aud == "*" || aud.starts_with("did:") && aud.contains('#') && aud.len() <= 2048)
        || aud == "*" && methods.iter().any(|m| m == "*")
    {
        return None;
    }
    Some((methods, aud))
}

pub fn permits_rpc(scope: &str, method: &str, audience: &str) -> bool {
    scope.split_whitespace().any(|s| {
        s == "transition:generic"
            || rpc_permission(s).is_some_and(|(methods, aud)| {
                (aud == "*" || aud == audience) && methods.iter().any(|m| m == "*" || m == method)
            })
    })
}

/// Compile only fully understood permissions within the publisher's NSID namespace.
pub fn permission_set_scopes(
    nsid: &str,
    schema: &serde_json::Value,
    inherited_aud: Option<&str>,
) -> Option<Vec<String>> {
    if schema["id"] != nsid
        || schema["lexicon"] != 1
        || schema["defs"]["main"]["type"] != "permission-set"
    {
        return None;
    }
    let namespace = nsid.rsplit_once('.')?.0;
    let permissions = schema["defs"]["main"]["permissions"].as_array()?;
    if permissions.len() > 1024 {
        return None;
    }
    let mut scopes = Vec::new();
    for permission in permissions {
        let Some(obj) = permission.as_object() else {
            continue;
        };
        if permission["type"] == "permission" && permission["resource"] == "space" {
            if obj.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "type"
                        | "resource"
                        | "spaceType"
                        | "authority"
                        | "skey"
                        | "collection"
                        | "action"
                        | "manage"
                )
            }) {
                continue;
            }
            let Some(kind) = permission["spaceType"].as_str().filter(|v| {
                crate::atproto_data::valid_nsid(v)
                    && v.strip_prefix(namespace)
                        .is_some_and(|tail| tail.starts_with('.'))
            }) else {
                continue;
            };
            let mut scope = format!("space:{kind}");
            let mut pairs = url::form_urlencoded::Serializer::new(String::new());
            let mut valid = true;
            for key in ["authority", "skey", "collection", "action", "manage"] {
                if let Some(value) = permission.get(key) {
                    if key == "authority" || key == "skey" {
                        if let Some(v) = value.as_str() {
                            pairs.append_pair(key, v);
                        } else {
                            valid = false;
                        }
                    } else if let Some(values) = value.as_array().filter(|v| !v.is_empty()) {
                        for v in values {
                            if let Some(v) = v.as_str().filter(|v| *v != "*") {
                                pairs.append_pair(key, v);
                            } else {
                                valid = false;
                            }
                        }
                    } else {
                        valid = false;
                    }
                }
            }
            let query = pairs.finish();
            if !query.is_empty() {
                scope.push('?');
                scope.push_str(&query);
            }
            if valid && space_permission(&scope).is_some() {
                scopes.push(scope);
            }
            continue;
        }
        if permission["type"] == "permission" && permission["resource"] == "rpc" {
            if obj.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "type" | "resource" | "lxm" | "aud" | "inheritAud"
                )
            }) {
                continue;
            }
            let audience = if permission["inheritAud"] == true && permission.get("aud").is_none() {
                inherited_aud
            } else if permission.get("inheritAud").is_none_or(|v| v == false)
                && permission["aud"] == "*"
            {
                Some("*")
            } else {
                None
            };
            let Some(audience) = audience else {
                continue;
            };
            let Some(methods) = permission["lxm"].as_array().filter(|v| !v.is_empty()) else {
                continue;
            };
            if methods.iter().any(|v| {
                !v.as_str().is_some_and(|m| {
                    crate::atproto_data::valid_nsid(m)
                        && m.strip_prefix(namespace)
                            .is_some_and(|tail| tail.starts_with('.'))
                })
            }) {
                continue;
            }
            for method in methods.iter().filter_map(|v| v.as_str()) {
                let query = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("aud", audience)
                    .finish();
                scopes.push(format!("rpc:{method}?{query}"));
            }
            continue;
        }
        if permission["type"] != "permission"
            || permission["resource"] != "repo"
            || obj
                .keys()
                .any(|k| !matches!(k.as_str(), "type" | "resource" | "collection" | "action"))
        {
            continue;
        }
        let Some(collections) = permission["collection"]
            .as_array()
            .filter(|v| !v.is_empty())
        else {
            continue;
        };
        let actions = match permission.get("action") {
            None => Vec::new(),
            Some(v) => {
                let Some(values) = v.as_array() else {
                    continue;
                };
                if values.is_empty()
                    || values
                        .iter()
                        .any(|v| !matches!(v.as_str(), Some("create" | "update" | "delete")))
                {
                    continue;
                }
                values.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>()
            }
        };
        if collections.iter().any(|v| {
            !v.as_str().is_some_and(|s| {
                crate::atproto_data::valid_nsid(s)
                    && s.strip_prefix(namespace)
                        .is_some_and(|tail| tail.starts_with('.'))
            })
        }) {
            continue;
        }
        for collection in collections.iter().filter_map(|v| v.as_str()) {
            let mut scope = format!("repo:{collection}");
            for action in &actions {
                scope.push(if scope.contains('?') { '&' } else { '?' });
                scope.push_str("action=");
                scope.push_str(action);
            }
            scopes.push(scope);
        }
    }
    Some(scopes)
}

fn supported_scope(scope: &str) -> bool {
    matches!(
        scope,
        "atproto"
            | "transition:generic"
            | "transition:email"
            | "transition:chat.bsky"
            | "account:email"
    ) || repo_permission(scope).is_some()
        || blob_permission(scope).is_some()
        || account_permission(scope).is_some()
        || include_scope(scope).is_some()
        || rpc_permission(scope).is_some()
        || matches!(scope, "identity:handle" | "identity:*")
        || space_permission(scope).is_some()
}

#[cfg(test)]
mod permission_tests {
    use super::*;

    #[test]
    fn scope_parsers_reject_ambiguous_or_malformed_parameters() {
        for scope in [
            "repo",
            "repo:bad",
            "repo:app.example.post?collection=app.example.other",
            "repo:app.example.post?action=admin",
            "repo:app.example.post?unknown=x",
        ] {
            assert!(repo_permission(scope).is_none(), "{scope}");
        }
        for scope in [
            "account:email?action=manage&action=read",
            "account:email?unknown=x",
            "account:repo?action=delete",
            "account:other",
        ] {
            assert!(account_permission(scope).is_none(), "{scope}");
        }
        for scope in [
            "blob",
            "blob:image",
            "blob:IMAGE/png",
            "blob:*/png",
            "blob?accept=image/png&unknown=x",
            "blob?accept=application/json&accept=",
        ] {
            assert!(blob_permission(scope).is_none(), "{scope}");
        }
        for scope in [
            "include:bad",
            "include:app.example.auth?aud=not-a-did",
            "include:app.example.auth?aud=did:web:a%23x&aud=did:web:b%23x",
            "include:app.example.auth?other=x",
        ] {
            assert!(include_scope(scope).is_none(), "{scope}");
        }
        for scope in [
            "space",
            "space:bad",
            "space:app.example.space?authority=bad",
            "space:app.example.space?skey=..",
            "space:app.example.space?action=admin",
            "space:app.example.space?manage=read",
            "space:app.example.space?unknown=x",
            "space:app.example.space?authority=self&authority=self",
        ] {
            assert!(space_permission(scope).is_none(), "{scope}");
        }
        assert!(permits_blob("blob:image/*", "image/png"));
        assert!(!permits_blob("blob:image/*", "video/mp4"));
        assert!(permits_account(
            "account:email?action=manage",
            "email",
            "read"
        ));
        assert!(!permits_account("account:email", "email", "manage"));
    }

    #[test]
    fn space_listing_requires_coverage_of_filters() {
        assert!(!permits_space_listing(
            "space:app.example.forum",
            "did:plc:alice",
            None,
            None
        ));
        assert!(permits_space_listing(
            "space:app.example.forum",
            "did:plc:alice",
            Some("app.example.forum"),
            Some("did:plc:alice")
        ));
        assert!(permits_space_listing(
            "space:*?authority=*&action=read_self",
            "did:plc:alice",
            None,
            None
        ));
        assert!(!permits_space_listing(
            "space:*?authority=*&skey=one",
            "did:plc:alice",
            None,
            None
        ));
    }

    #[test]
    fn space_grants_keep_authority_key_action_and_collection_together() {
        let scope = "space:app.example.forum?authority=*&skey=one&collection=app.example.post&action=create&manage=update";
        assert!(permits_space(
            scope,
            "app.example.forum",
            "did:plc:a",
            "did:plc:b",
            "one",
            "create",
            Some("app.example.post"),
            &[],
            false
        ));
        assert!(!permits_space(
            scope,
            "app.example.forum",
            "did:plc:a",
            "did:plc:b",
            "two",
            "create",
            Some("app.example.post"),
            &[],
            false
        ));
        assert!(!permits_space(
            scope,
            "app.example.forum",
            "did:plc:a",
            "did:plc:b",
            "one",
            "delete",
            Some("app.example.post"),
            &[],
            false
        ));
        assert!(permits_space(
            scope,
            "app.example.forum",
            "did:plc:a",
            "did:plc:b",
            "one",
            "update",
            None,
            &[],
            true
        ));
        assert!(!permits_space(
            "space:app.example.forum",
            "app.example.forum",
            "did:plc:a",
            "did:plc:b",
            "one",
            "read",
            None,
            &[],
            false
        ));
        assert!(space_permission("space:app.example.*").is_none());
    }

    #[test]
    fn identity_permissions_are_explicit() {
        assert!(permits_identity("atproto identity:handle", "handle"));
        assert!(permits_identity("atproto identity:*", "handle"));
        assert!(!permits_identity("atproto repo:*", "handle"));
        assert!(!permits_identity("identity:handle?action=manage", "handle"));
        assert!(!supported_scope("identity:unknown"));
    }

    #[test]
    fn rpc_permissions_bind_method_and_audience() {
        let scope = "rpc:app.example.getFeed?aud=did:web:api.example%23appview";
        assert!(permits_rpc(
            scope,
            "app.example.getFeed",
            "did:web:api.example#appview"
        ));
        assert!(!permits_rpc(
            scope,
            "app.example.getFeed",
            "did:web:other.example#appview"
        ));
        assert!(!permits_rpc(
            scope,
            "app.example.delete",
            "did:web:api.example#appview"
        ));
        assert!(rpc_permission("rpc:*?aud=*").is_none());
        let schema = serde_json::json!({"lexicon":1,"id":"app.example.authFull","defs":{"main":{
          "type":"permission-set","permissions":[{"type":"permission","resource":"rpc",
          "inheritAud":true,"lxm":["app.example.getFeed"]}]}}});
        assert!(
            permission_set_scopes("app.example.authFull", &schema, None)
                .unwrap()
                .is_empty()
        );
        let scopes = permission_set_scopes(
            "app.example.authFull",
            &schema,
            Some("did:web:api.example#appview"),
        )
        .unwrap();
        assert!(permits_rpc(
            &scopes[0],
            "app.example.getFeed",
            "did:web:api.example#appview"
        ));
    }

    #[test]
    fn permission_sets_cannot_grant_outside_their_namespace() {
        let schema = serde_json::json!({"lexicon":1,"id":"app.example.authFull","defs":{"main":{
        "type":"permission-set","permissions":[
            {"type":"permission","resource":"repo","collection":["app.example.post"],"action":["create"]},
            {"type":"permission","resource":"repo","collection":["app.other.post"]},
            {"type":"permission","resource":"repo","collection":["*"]},
            {"type":"permission","resource":"repo","collection":["app.example.like"],"unknown":true}
        ]}}});
        let scopes = permission_set_scopes("app.example.authFull", &schema, None).unwrap();
        assert_eq!(scopes, vec!["repo:app.example.post?action=create"]);
        assert!(permits_record(&scopes[0], "app.example.post", "create"));
        assert!(!permits_record(&scopes[0], "app.example.post", "delete"));
        assert!(include_scope("include:app.example.authFull?unknown=x").is_none());
        assert!(
            include_scope("include:app.example.authFull?aud=did:web:api.example%23svc").is_some()
        );
    }

    #[test]
    fn permission_sets_validate_space_rpc_and_repository_grants_independently() {
        use serde_json::json;
        let schema = json!({"lexicon":1,"id":"app.example.auth","defs":{"main":{
        "type":"permission-set","permissions":[
            null,
            {"type":"permission","resource":"space","spaceType":"app.example.space",
             "authority":"self","skey":"main","collection":["app.example.post"],
             "action":["read","create"],"manage":["update"]},
            {"type":"permission","resource":"rpc","lxm":["app.example.read"],"inheritAud":true},
            {"type":"permission","resource":"rpc","lxm":["app.example.public"],"aud":"*"},
            {"type":"permission","resource":"repo","collection":["app.example.post","app.example.like"]},
            {"type":"permission","resource":"space","spaceType":"app.other.space"},
            {"type":"permission","resource":"space","spaceType":"app.example.space","action":["*"]},
            {"type":"permission","resource":"space","spaceType":"app.example.space","authority":4},
            {"type":"permission","resource":"space","spaceType":"app.example.space","manage":[]},
            {"type":"permission","resource":"space","spaceType":"app.example.space","extra":true},
            {"type":"permission","resource":"rpc","lxm":["app.other.read"],"aud":"*"},
            {"type":"permission","resource":"rpc","lxm":["app.example.read"],"aud":"did:web:other"},
            {"type":"permission","resource":"rpc","lxm":[],"aud":"*"},
            {"type":"permission","resource":"repo","collection":["app.example.post"],"action":["admin"]},
            {"type":"permission","resource":"repo","collection":["app.example.post"],"action":"create"}
        ]}}});
        let scopes =
            permission_set_scopes("app.example.auth", &schema, Some("did:web:api.example#svc"))
                .unwrap();
        assert_eq!(scopes.len(), 5);
        assert!(space_permission(&scopes[0]).is_some());
        assert!(permits_rpc(
            &scopes[1],
            "app.example.read",
            "did:web:api.example#svc"
        ));
        assert!(permits_rpc(
            &scopes[2],
            "app.example.public",
            "did:web:other#svc"
        ));
        assert!(permits_record(&scopes[3], "app.example.post", "delete"));
        assert!(permits_record(&scopes[4], "app.example.like", "create"));
        assert_eq!(
            permission_set_scopes("app.example.auth", &schema, None)
                .unwrap()
                .len(),
            4
        );
        assert!(permission_set_scopes("app.other.auth", &schema, None).is_none());
        let mut invalid = schema.clone();
        invalid["defs"]["main"]["permissions"] = json!(vec![json!({}); 1025]);
        assert!(permission_set_scopes("app.example.auth", &invalid, None).is_none());
    }

    #[test]
    fn account_management_is_distinct_from_record_writes() {
        assert!(permits_account(
            "atproto account:repo?action=manage",
            "repo",
            "manage"
        ));
        assert!(!permits_account("account:repo", "repo", "manage"));
        assert!(!permits_account("repo:*", "repo", "manage"));
        assert!(permits_account(
            "account:email?action=manage",
            "email",
            "read"
        ));
        assert!(account_permission("account:repo?action=manage&extra=1").is_none());
    }

    #[test]
    fn blob_scopes_are_mime_limited_and_fail_closed() {
        assert!(permits_blob("atproto blob:image/*", "image/png"));
        assert!(!permits_blob("atproto blob:image/*", "video/mp4"));
        assert!(permits_blob(
            "blob?accept=image%2Fpng&accept=video%2Fmp4",
            "video/mp4"
        ));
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
    fn confidential_client_assertions_reject_ambiguous_keys_and_claims() {
        use serde_json::json;
        let key = SigningKey::from_slice(&[11; 32]).unwrap();
        let point = key.verifying_key().to_encoded_point(false);
        let jwk = json!({"kid":"key-1","kty":"EC","crv":"P-256","alg":"ES256","use":"sig",
            "x":URL_SAFE_NO_PAD.encode(point.x().unwrap()),"y":URL_SAFE_NO_PAD.encode(point.y().unwrap())});
        let header = json!({"alg":"ES256","kid":"key-1","typ":"JWT"});
        let claims = json!({"iss":"client","sub":"client","aud":"server","iat":100,"exp":200,"jti":"unique"});
        let sign = |h: &serde_json::Value, c: &serde_json::Value| {
            let h = URL_SAFE_NO_PAD.encode(serde_json::to_vec(h).unwrap());
            let c = URL_SAFE_NO_PAD.encode(serde_json::to_vec(c).unwrap());
            let input = format!("{h}.{c}");
            let sig: p256::ecdsa::Signature = key.sign(input.as_bytes());
            format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
        };
        let keys = json!({"keys":[jwk.clone()]});
        let token = sign(&header, &claims);
        assert_eq!(
            verify_client_assertion(&token, &keys, "client", "server", 150)
                .unwrap()
                .1,
            "unique"
        );
        for bad in ["", "a.b", "a.b.c.d", "!.e30.AA", &"x".repeat(8193)] {
            assert!(verify_client_assertion(bad, &keys, "client", "server", 150).is_none());
        }
        for (field, value) in [
            ("alg", json!("none")),
            ("kid", json!("missing")),
            ("jwk", json!({})),
            ("crit", json!([])),
        ] {
            let mut h = header.clone();
            h[field] = value;
            assert!(
                verify_client_assertion(&sign(&h, &claims), &keys, "client", "server", 150)
                    .is_none()
            );
        }
        for (field, value) in [
            ("iss", json!("other")),
            ("sub", json!("other")),
            ("aud", json!("other")),
            ("iat", json!(181)),
            ("iat", json!(-151)),
            ("exp", json!(150)),
            ("exp", json!(401)),
            ("jti", json!("")),
            ("jti", json!("x".repeat(257))),
        ] {
            let mut c = claims.clone();
            c[field] = value;
            assert!(
                verify_client_assertion(&sign(&header, &c), &keys, "client", "server", 150)
                    .is_none(),
                "{field}"
            );
        }
        for (field, value) in [
            ("kty", json!("RSA")),
            ("crv", json!("P-384")),
            ("d", json!("private")),
            ("alg", json!("ES384")),
            ("use", json!("enc")),
            ("x", json!("AA")),
            ("y", json!("!")),
        ] {
            let mut k = jwk.clone();
            k[field] = value;
            assert!(
                verify_client_assertion(&token, &json!({"keys":[k]}), "client", "server", 150)
                    .is_none(),
                "{field}"
            );
        }
        assert!(
            verify_client_assertion(
                &token,
                &json!({"keys":[jwk.clone(),jwk]}),
                "client",
                "server",
                150
            )
            .is_none()
        );
        let invalid_signature = format!(
            "{}.{}",
            token.rsplit_once('.').unwrap().0,
            URL_SAFE_NO_PAD.encode([0; 64])
        );
        assert!(
            verify_client_assertion(&invalid_signature, &keys, "client", "server", 150).is_none()
        );
    }

    #[test]
    fn attestation_requires_matching_type_audience_and_published_key() {
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let point = key.verifying_key().to_encoded_point(false);
        let jwks = serde_json::json!({"keys":[{"kty":"EC","crv":"P-256",
            "x":URL_SAFE_NO_PAD.encode(point.x().unwrap()),
            "y":URL_SAFE_NO_PAD.encode(point.y().unwrap())}]});
        let header =
            URL_SAFE_NO_PAD.encode(br#"{"alg":"ES256","typ":"atproto-client-attestation+jwt"}"#);
        let payload = URL_SAFE_NO_PAD.encode(br#"{"iss":"https://app.example/client","sub":"https://app.example/client","aud":"did:web:example.com#atproto_pds","iat":100,"exp":160,"jti":"unique"}"#);
        let input = format!("{header}.{payload}");
        let sig: p256::ecdsa::Signature = key.sign(input.as_bytes());
        let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()));
        let check = |aud, typ| {
            verify_client_jwt(
                &token,
                &jwks,
                "https://app.example/client",
                aud,
                120,
                Some(typ),
            )
            .is_some()
        };
        assert!(check(
            "did:web:example.com#atproto_pds",
            "atproto-client-attestation+jwt"
        ));
        assert!(!check(
            "did:web:other#atproto_pds",
            "atproto-client-attestation+jwt"
        ));
        assert!(!check("did:web:example.com#atproto_pds", "JWT"));
    }
}

//! Pushed authorization requests for the shared account authorization server.
use super::{atproto_jwt_secret, hash_token, is_local, new_token, unix_timestamp};
use crate::{atproto_dpop, atproto_oauth};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use worker::{D1Type, Env, Method, Request, Response, Result};

fn nonce(env: &Env, issuer: &str, bucket: u64) -> Result<String> {
    let secret = atproto_jwt_secret(env)?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
        .map_err(|_| worker::Error::RustError("Invalid OAuth secret".into()))?;
    mac.update(format!("atproto-dpop-nonce-v1\0{issuer}\0{bucket}").as_bytes());
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

fn response(body: serde_json::Value, status: u16, nonce: &str) -> Result<Response> {
    let mut res = Response::from_json(&body)?.with_status(status);
    let headers = res.headers_mut();
    headers.set("Cache-Control", "no-store")?;
    headers.set("DPoP-Nonce", nonce)?;
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set("Access-Control-Expose-Headers", "DPoP-Nonce")?;
    Ok(res)
}

fn failure(error: &str, nonce: &str) -> Result<Response> {
    response(serde_json::json!({"error":error}), 400, nonce)
}

async fn fetch_json(url: &str) -> Option<serde_json::Value> {
    atproto_oauth::public_https_url(url)?;
    let mut init = worker::RequestInit::new();
    init.with_redirect(worker::RequestRedirect::Manual);
    let req = Request::new_with_init(url, &init).ok()?;
    let mut res = worker::Fetch::Request(req).send().await.ok()?;
    if res.status_code() != 200 {
        return None;
    }
    let bytes = res.bytes().await.ok()?;
    if bytes.len() > 64 * 1024 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Resolve permission sets at authorization and refresh time. Access tokens retain
/// the resulting snapshot until they expire.
async fn effective_scopes(env: &Env, requested: &str) -> Option<String> {
    let mut result = Vec::new();
    let mut includes = 0;
    for scope in requested.split_whitespace() {
        let Some((nsid, aud)) = atproto_oauth::include_scope(scope) else {
            result.push(scope.to_owned());
            continue;
        };
        includes += 1;
        if includes > 8 {
            return None;
        }
        let db = env.d1("DB").ok()?;
        let now = unix_timestamp();
        let cached = db
            .prepare(
                "SELECT schema_json,resolved_at FROM atproto_permission_set_cache WHERE nsid=?1",
            )
            .bind_refs([&D1Type::Text(nsid)])
            .ok()?
            .first::<serde_json::Value>(None)
            .await
            .ok()?;
        let cached_schema = cached.as_ref().and_then(|row| {
            let age = now.saturating_sub(row["resolved_at"].as_u64()?);
            if age > 86400 {
                return None;
            }
            Some((
                age,
                serde_json::from_str::<serde_json::Value>(row["schema_json"].as_str()?).ok()?,
            ))
        });
        let schema = if let Some((_, schema)) =
            cached_schema.as_ref().filter(|(age, _)| *age < 3600)
        {
            schema.clone()
        } else if let Some((_, _, schema)) =
            super::atproto_lexicons::resolve_schema(nsid, env).await
        {
            if atproto_oauth::permission_set_scopes(nsid, &schema, aud.as_deref()).is_none() {
                return None;
            }
            let encoded = schema.to_string();
            db.prepare("INSERT INTO atproto_permission_set_cache(nsid,schema_json,resolved_at) VALUES (?1,?2,?3) ON CONFLICT(nsid) DO UPDATE SET schema_json=excluded.schema_json,resolved_at=excluded.resolved_at")
                .bind_refs([&D1Type::Text(nsid), &D1Type::Text(&encoded), &D1Type::Integer(now as i32)]).ok()?.run().await.ok()?;
            schema
        } else {
            cached_schema?.1
        };
        result.extend(atproto_oauth::permission_set_scopes(
            nsid,
            &schema,
            aud.as_deref(),
        )?);
        if result.len() > 2048 {
            return None;
        }
    }
    Some(result.join(" "))
}

async fn client_metadata(env: &Env, id: &str) -> Option<atproto_oauth::ClientMetadata> {
    if is_local(env) {
        // The specification defines a virtual metadata document for localhost clients.
        let url = url::Url::parse(id).ok()?;
        if url.scheme() == "http"
            && url.host_str() == Some("localhost")
            && url.port().is_none()
            && url.path() == "/"
            && url.fragment().is_none()
        {
            let redirects: Vec<_> = url
                .query_pairs()
                .filter(|(k, _)| k == "redirect_uri")
                .map(|(_, v)| v.into_owned())
                .collect();
            let scope = url
                .query_pairs()
                .find(|(k, _)| k == "scope")
                .map_or("atproto".into(), |(_, v)| v.into_owned());
            let redirects = if redirects.is_empty() {
                vec!["http://127.0.0.1/".into(), "http://[::1]/".into()]
            } else {
                redirects
            };
            if !redirects.iter().all(|r| {
                url::Url::parse(r).is_ok_and(|u| {
                    u.scheme() == "http"
                        && matches!(u.host_str(), Some("127.0.0.1" | "[::1]"))
                        && u.fragment().is_none()
                        && u.username().is_empty()
                        && u.password().is_none()
                })
            }) {
                return None;
            }
            return serde_json::from_value(serde_json::json!({"client_id":id,"redirect_uris":redirects,"scope":scope,
                "response_types":["code"],"grant_types":["authorization_code","refresh_token"],
                "token_endpoint_auth_method":"none","dpop_bound_access_tokens":true,"application_type":"native"})).ok();
        }
    }
    let value = fetch_json(id).await?;
    let client: atproto_oauth::ClientMetadata = serde_json::from_value(value).ok()?;
    atproto_oauth::validate_client(&client, id).then_some(client)
}

pub(super) async fn par(mut request: Request, env: &Env) -> Result<Response> {
    let url = request.url()?;
    let issuer = url.origin().ascii_serialization();
    let now = unix_timestamp();
    let bucket = now / 240;
    let current = nonce(env, &issuer, bucket)?;
    if request.method() == Method::Options {
        let mut res = Response::empty()?.with_status(204);
        res.headers_mut().set("Access-Control-Allow-Origin", "*")?;
        res.headers_mut()
            .set("Access-Control-Allow-Methods", "POST, OPTIONS")?;
        res.headers_mut()
            .set("Access-Control-Allow-Headers", "Content-Type, DPoP")?;
        res.headers_mut().set("DPoP-Nonce", &current)?;
        res.headers_mut()
            .set("Access-Control-Expose-Headers", "DPoP-Nonce")?;
        return Ok(res);
    }
    if request.method() != Method::Post {
        return failure("invalid_request", &current);
    }
    let Some(proof) = request.headers().get("DPoP")? else {
        return failure("use_dpop_nonce", &current);
    };
    let proof = match atproto_dpop::verify(&proof, "POST", url.as_str(), &current, None, now as i64)
    {
        Ok(proof) => proof,
        Err(atproto_dpop::DpopError::Nonce) => {
            let previous = nonce(env, &issuer, bucket.saturating_sub(1))?;
            match atproto_dpop::verify(&proof, "POST", url.as_str(), &previous, None, now as i64) {
                Ok(proof) => proof,
                Err(_) => return failure("use_dpop_nonce", &current),
            }
        }
        Err(_) => return failure("invalid_dpop_proof", &current),
    };
    let db = env.d1("DB")?;
    let proof_hash = hash_token(&format!("{}:{}", proof.thumbprint, proof.jti));
    if db
        .prepare("INSERT INTO atproto_oauth_proofs (proof_hash, expires_at) VALUES (?1, ?2)")
        .bind_refs([
            &D1Type::Text(&proof_hash),
            &D1Type::Integer((now + 600) as i32),
        ])?
        .run()
        .await
        .is_err()
    {
        return failure("invalid_dpop_proof", &current);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 16384 {
        return failure("invalid_request", &current);
    }
    let Ok(body) = std::str::from_utf8(&bytes) else {
        return failure("invalid_request", &current);
    };
    let fields: Vec<_> = url::form_urlencoded::parse(body.as_bytes())
        .into_owned()
        .collect();
    let Some((_, client_id)) = fields.iter().find(|(key, _)| key == "client_id") else {
        return failure("invalid_request", &current);
    };
    let Some(client) = client_metadata(env, client_id).await else {
        return failure("invalid_client", &current);
    };
    let Some(auth) = atproto_oauth::parse_request(body, &client) else {
        return failure("invalid_request", &current);
    };
    let Some(effective_scope) = effective_scopes(env, &auth.scope).await else {
        return failure("invalid_scope", &current);
    };
    let mut client_key = None;
    if client.token_endpoint_auth_method == "private_key_jwt" {
        let get = |key: &str| {
            fields
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        if get("client_assertion_type")
            != Some("urn:ietf:params:oauth:client-assertion-type:jwt-bearer")
        {
            return failure("invalid_client", &current);
        }
        let Some(assertion) = get("client_assertion") else {
            return failure("invalid_client", &current);
        };
        let jwks = match client.jwks.clone() {
            Some(jwks) => jwks,
            None => match client.jwks_uri.as_deref() {
                Some(uri) => match fetch_json(uri).await {
                    Some(jwks) => jwks,
                    None => return failure("invalid_client", &current),
                },
                None => return failure("invalid_client", &current),
            },
        };
        let Some((binding, jti)) = atproto_oauth::verify_client_assertion(
            assertion, &jwks, client_id, &issuer, now as i64,
        ) else {
            return failure("invalid_client", &current);
        };
        let assertion_hash = hash_token(&format!("client-assertion:{client_id}:{jti}"));
        if db
            .prepare("INSERT INTO atproto_oauth_proofs (proof_hash, expires_at) VALUES (?1, ?2)")
            .bind_refs([
                &D1Type::Text(&assertion_hash),
                &D1Type::Integer((now + 600) as i32),
            ])?
            .run()
            .await
            .is_err()
        {
            return failure("invalid_client", &current);
        }
        client_key = Some(binding);
    } else if fields
        .iter()
        .any(|(k, _)| k.starts_with("client_assertion") || k == "client_secret")
    {
        return failure("invalid_client", &current);
    }
    let request_uri = format!("urn:ietf:params:oauth:request_uri:{}", new_token());
    let request_hash = hash_token(&request_uri);
    let challenge_hash = hash_token(&auth.challenge);
    let statements = vec![
        db.prepare("INSERT INTO atproto_oauth_challenges (challenge_hash, expires_at) VALUES (?1, ?2)")
            .bind_refs([&D1Type::Text(&challenge_hash), &D1Type::Integer((now + 86400) as i32)])?,
        db.prepare("INSERT INTO atproto_oauth_requests (request_hash, client_id, redirect_uri, scope, state, challenge, dpop_jkt, login_hint, client_key_json, expires_at,effective_scope) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)")
            .bind_refs([&D1Type::Text(&request_hash), &D1Type::Text(&auth.client_id), &D1Type::Text(&auth.redirect_uri),
                &D1Type::Text(&auth.scope), &D1Type::Text(&auth.state), &D1Type::Text(&auth.challenge),
                &D1Type::Text(&proof.thumbprint), &D1Type::Text(auth.login_hint.as_deref().unwrap_or("")),
                &D1Type::Text(client_key.as_deref().unwrap_or("")), &D1Type::Integer((now + 300) as i32), &D1Type::Text(&effective_scope)])?,
    ];
    if let Err(error) = db.batch(statements).await {
        let _ = error;
        return failure("invalid_request", &current);
    }
    response(
        serde_json::json!({"request_uri":request_uri,"expires_in":300}),
        201,
        &current,
    )
}

#[derive(serde::Deserialize)]
struct AuthorizationRow {
    client_id: String,
    redirect_uri: String,
    scope: String,
    state: String,
    login_hint: Option<String>,
    form_csrf_hash: Option<String>,
    code_hash: Option<String>,
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn redirect(location: &str) -> Result<Response> {
    let mut response = Response::empty()?.with_status(303);
    response.headers_mut().set("Location", location)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    response
        .headers_mut()
        .set("Referrer-Policy", "no-referrer")?;
    Ok(response)
}

fn page(body: &str) -> Result<Response> {
    let html = format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Baú de Berries · Autorizar acesso</title><main><h1>Conta Baú de Berries</h1>{body}</main></html>"
    );
    let mut response = Response::from_html(html)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    response
        .headers_mut()
        .set("Referrer-Policy", "no-referrer")?;
    response.headers_mut().set(
        "Content-Security-Policy",
        "default-src 'none'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
    )?;
    Ok(response)
}

pub(super) async fn authorize(mut request: Request, env: &Env) -> Result<Response> {
    let url = request.url()?;
    let issuer = url.origin().ascii_serialization();
    let db = env.d1("DB")?;
    let mut fields: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    if request.method() == Method::Post {
        // Browser form submissions must originate at this authorization server.
        if request.headers().get("Origin")?.as_deref() != Some(issuer.as_str()) {
            return Response::error("Forbidden", 403);
        }
        let bytes = request.bytes().await?;
        if bytes.len() > 4096 {
            return Response::error("Invalid request", 400);
        }
        let Ok(body) = std::str::from_utf8(&bytes) else {
            return Response::error("Invalid request", 400);
        };
        fields = url::form_urlencoded::parse(body.as_bytes())
            .into_owned()
            .collect();
    } else if request.method() != Method::Get {
        return Response::error("Method not allowed", 405);
    }
    let mut params = std::collections::BTreeMap::new();
    for (key, value) in fields {
        if params.insert(key, value).is_some() {
            return Response::error("Invalid request", 400);
        }
    }
    let Some(request_uri) = params
        .get("request_uri")
        .filter(|v| v.starts_with("urn:ietf:params:oauth:request_uri:"))
    else {
        return Response::error("Invalid request", 400);
    };
    let Some(client_id) = params.get("client_id") else {
        return Response::error("Invalid client", 400);
    };
    let hash = hash_token(request_uri);
    let now = unix_timestamp();
    let row = db.prepare("SELECT client_id, redirect_uri, scope, state, challenge, dpop_jkt, login_hint, client_key_json, form_csrf_hash, account_id, code_hash FROM atproto_oauth_requests WHERE request_hash = ?1 AND expires_at > ?2 AND consumed = 0")
        .bind_refs([&D1Type::Text(&hash), &D1Type::Integer(now as i32)])?.first::<AuthorizationRow>(None).await?;
    let Some(row) = row.filter(|r| r.client_id == *client_id && r.code_hash.is_none()) else {
        return Response::error("Invalid request", 400);
    };
    let user = super::authenticated_user(&request, env)
        .await?
        .filter(|u| u.active);
    if request.method() == Method::Get {
        let csrf = new_token();
        db.prepare("UPDATE atproto_oauth_requests SET form_csrf_hash = ?2 WHERE request_hash = ?1 AND code_hash IS NULL")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Text(&hash_token(&csrf))])?.run().await?;
        let hidden = format!(
            "<input type=\"hidden\" name=\"request_uri\" value=\"{}\"><input type=\"hidden\" name=\"client_id\" value=\"{}\"><input type=\"hidden\" name=\"csrf\" value=\"{}\">",
            escape_html(request_uri),
            escape_html(client_id),
            csrf
        );
        let body = if let Some(user) = user {
            format!(
                "<p>Aplicativo <strong>{}</strong> solicita acesso à conta de {}.</p><p>Permissões: {}</p><form method=\"post\">{hidden}<button name=\"action\" value=\"approve\">Autorizar</button><button name=\"action\" value=\"deny\">Recusar</button></form>",
                escape_html(client_id),
                escape_html(&user.account.display_name),
                escape_html(&row.scope)
            )
        } else {
            format!(
                "<p>Entre para autorizar {}.</p><form method=\"post\">{hidden}<label>E-mail <input type=\"email\" name=\"email\" autocomplete=\"username\" required></label><label>Senha <input type=\"password\" name=\"password\" autocomplete=\"current-password\" required></label><button name=\"action\" value=\"login\">Entrar</button></form>",
                escape_html(client_id)
            )
        };
        return page(&body);
    }
    let csrf = params
        .get("csrf")
        .map(|v| hash_token(v))
        .unwrap_or_default();
    if row
        .form_csrf_hash
        .as_deref()
        .is_none_or(|expected| !super::constant_time_eq(expected.as_bytes(), csrf.as_bytes()))
    {
        return Response::error("Invalid CSRF token", 403);
    }
    let action = params.get("action").map(String::as_str).unwrap_or("");
    if action == "login" {
        if !is_local(env) && !super::rate_limit_allowed(&request, env).await {
            return Response::error("Too many requests", 429);
        }
        let email = params
            .get("email")
            .and_then(|v| crate::account_auth::normalize_email(v));
        let password = params
            .get("password")
            .filter(|p| (12..=1024).contains(&p.len()));
        let (Some(email), Some(password)) = (email, password) else {
            return Response::error("Invalid credentials", 401);
        };
        let account = db.prepare("SELECT id, password_hash FROM forum_accounts WHERE provider = 'email' AND provider_subject = ?1 AND status = 'active' AND email_verified_at IS NOT NULL")
            .bind_refs([&D1Type::Text(&email)])?.first::<LoginAccount>(None).await?;
        let Some(account) =
            account.filter(|a| crate::account_auth::verify_password(password, &a.password_hash))
        else {
            return Response::error("Invalid credentials", 401);
        };
        super::ozone_signatures::record(&request, &env, &account.id).await;
        let session = new_token();
        super::create_session(&db, &account.id, &session, &new_token()).await?;
        let mut target = url.clone();
        target.set_query(None);
        target
            .query_pairs_mut()
            .append_pair("request_uri", request_uri)
            .append_pair("client_id", client_id);
        let mut res = redirect(target.as_str())?;
        super::set_session_cookie(&mut res, env, &session, super::SESSION_SECONDS)?;
        return Ok(res);
    }
    let Some(user) = user else {
        return Response::error("Authentication required", 401);
    };
    if let Some(hint) = row.login_hint.as_deref().filter(|v| !v.is_empty()) {
        let matches = db.prepare("SELECT 1 AS matched FROM forum_accounts WHERE id = ?1 AND (atproto_did = ?2 OR handle = ?2 OR handle || '.social.baudeberries.com' = ?2 OR email = ?2)")
            .bind_refs([&D1Type::Text(&user.account.id), &D1Type::Text(hint)])?.first::<i32>(Some("matched")).await?;
        if matches.is_none() {
            return Response::error("Account does not match login hint", 403);
        }
    }
    let mut target = url::Url::parse(&row.redirect_uri)
        .map_err(|_| worker::Error::RustError("Invalid redirect".into()))?;
    target
        .query_pairs_mut()
        .append_pair("state", &row.state)
        .append_pair("iss", &issuer);
    if action == "deny" {
        db.prepare("UPDATE atproto_oauth_requests SET consumed = 1 WHERE request_hash = ?1 AND consumed = 0 AND code_hash IS NULL")
            .bind_refs([&D1Type::Text(&hash)])?.run().await?;
        target
            .query_pairs_mut()
            .append_pair("error", "access_denied");
    } else if action == "approve" {
        let code = new_token();
        let code_hash = hash_token(&code);
        let result = db.prepare("UPDATE atproto_oauth_requests SET account_id = ?2, code_hash = ?3, code_expires_at = ?4, form_csrf_hash = NULL WHERE request_hash = ?1 AND consumed = 0 AND code_hash IS NULL AND expires_at > ?5")
            .bind_refs([&D1Type::Text(&hash), &D1Type::Text(&user.account.id), &D1Type::Text(&code_hash), &D1Type::Integer((now+120) as i32), &D1Type::Integer(now as i32)])?.run().await?;
        if result.meta()?.and_then(|m| m.changes).unwrap_or(0) != 1 {
            return Response::error("Request already used", 409);
        }
        target.query_pairs_mut().append_pair("code", &code);
    } else {
        return Response::error("Invalid action", 400);
    }
    redirect(target.as_str())
}

#[derive(serde::Deserialize)]
struct LoginAccount {
    id: String,
    password_hash: String,
}

async fn authenticate_client(
    env: &Env,
    fields: &[(String, String)],
    client_id: &str,
    issuer: &str,
    now: u64,
) -> Option<(atproto_oauth::ClientMetadata, String)> {
    let client = client_metadata(env, client_id).await?;
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    if client.token_endpoint_auth_method == "none" {
        if fields
            .iter()
            .any(|(k, _)| k.starts_with("client_assertion") || k == "client_secret")
        {
            return None;
        }
        return Some((client, String::new()));
    }
    if get("client_assertion_type")
        != Some("urn:ietf:params:oauth:client-assertion-type:jwt-bearer")
    {
        return None;
    }
    let jwks = match client.jwks.clone() {
        Some(jwks) => jwks,
        None => fetch_json(client.jwks_uri.as_deref()?).await?,
    };
    let (binding, jti) = atproto_oauth::verify_client_assertion(
        get("client_assertion")?,
        &jwks,
        client_id,
        issuer,
        now as i64,
    )?;
    let hash = hash_token(&format!("client-assertion:{client_id}:{jti}"));
    let db = env.d1("DB").ok()?;
    db.prepare("INSERT INTO atproto_oauth_proofs (proof_hash, expires_at) VALUES (?1, ?2)")
        .bind_refs([&D1Type::Text(&hash), &D1Type::Integer((now + 600) as i32)])
        .ok()?
        .run()
        .await
        .ok()?;
    Some((client, binding))
}

#[derive(serde::Deserialize)]
struct CodeGrant {
    client_id: String,
    redirect_uri: String,
    scope: String,
    challenge: String,
    dpop_jkt: String,
    client_key_json: Option<String>,
    did: String,
    consumed: i64,
}

#[derive(serde::Deserialize)]
struct RefreshGrant {
    id: String,
    did: String,
    scope: String,
    client_key_json: Option<String>,
}

pub(super) async fn token(mut request: Request, env: &Env) -> Result<Response> {
    let url = request.url()?;
    let issuer = url.origin().ascii_serialization();
    let now = unix_timestamp();
    let bucket = now / 240;
    let current = nonce(env, &issuer, bucket)?;
    if request.method() == Method::Options {
        let mut res = Response::empty()?.with_status(204);
        res.headers_mut().set("Access-Control-Allow-Origin", "*")?;
        res.headers_mut()
            .set("Access-Control-Allow-Methods", "POST, OPTIONS")?;
        res.headers_mut()
            .set("Access-Control-Allow-Headers", "Content-Type, DPoP")?;
        res.headers_mut()
            .set("Access-Control-Expose-Headers", "DPoP-Nonce")?;
        res.headers_mut().set("DPoP-Nonce", &current)?;
        return Ok(res);
    }
    if request.method() != Method::Post {
        return failure("invalid_request", &current);
    }
    let Some(raw_proof) = request.headers().get("DPoP")? else {
        return failure("use_dpop_nonce", &current);
    };
    let proof =
        match atproto_dpop::verify(&raw_proof, "POST", url.as_str(), &current, None, now as i64) {
            Ok(proof) => proof,
            Err(atproto_dpop::DpopError::Nonce) => {
                let previous = nonce(env, &issuer, bucket.saturating_sub(1))?;
                match atproto_dpop::verify(
                    &raw_proof,
                    "POST",
                    url.as_str(),
                    &previous,
                    None,
                    now as i64,
                ) {
                    Ok(proof) => proof,
                    Err(_) => return failure("use_dpop_nonce", &current),
                }
            }
            Err(_) => return failure("invalid_dpop_proof", &current),
        };
    let db = env.d1("DB")?;
    let proof_hash = hash_token(&format!("{}:{}", proof.thumbprint, proof.jti));
    if db
        .prepare("INSERT INTO atproto_oauth_proofs (proof_hash, expires_at) VALUES (?1, ?2)")
        .bind_refs([
            &D1Type::Text(&proof_hash),
            &D1Type::Integer((now + 600) as i32),
        ])?
        .run()
        .await
        .is_err()
    {
        return failure("invalid_dpop_proof", &current);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 16384 {
        return failure("invalid_request", &current);
    }
    let Ok(body) = std::str::from_utf8(&bytes) else {
        return failure("invalid_request", &current);
    };
    let fields: Vec<_> = url::form_urlencoded::parse(body.as_bytes())
        .into_owned()
        .collect();
    let mut unique = std::collections::HashSet::new();
    if fields.iter().any(|(k, _)| !unique.insert(k)) {
        return failure("invalid_request", &current);
    }
    let get = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let Some(client_id) = get("client_id") else {
        return failure("invalid_client", &current);
    };
    let Some((client, binding)) = authenticate_client(env, &fields, client_id, &issuer, now).await
    else {
        return failure("invalid_client", &current);
    };
    let access = format!("bdbat_{}", new_token());
    let refresh = format!("bdbrt_{}", new_token());
    let access_hash = hash_token(&access);
    let refresh_hash = hash_token(&refresh);
    let access_exp = now + 300;
    let refresh_exp = now + 14 * 86400;
    let (did, scope) = match get("grant_type") {
        Some("authorization_code") => {
            let Some(code) = get("code") else {
                return failure("invalid_grant", &current);
            };
            let Some(verifier) = get("code_verifier") else {
                return failure("invalid_grant", &current);
            };
            let code_hash = hash_token(code);
            let row = db.prepare("SELECT r.client_id, r.redirect_uri, r.scope, r.challenge, r.dpop_jkt, r.client_key_json, a.atproto_did AS did, r.consumed FROM atproto_oauth_requests r JOIN forum_accounts a ON a.id = r.account_id WHERE r.code_hash = ?1 AND (r.code_expires_at > ?2 OR r.consumed = 1) AND a.status = 'active' AND a.atproto_did IS NOT NULL")
                .bind_refs([&D1Type::Text(&code_hash), &D1Type::Integer(now as i32)])?.first::<CodeGrant>(None).await?;
            let Some(row) = row.filter(|r| {
                r.client_id == client_id
                    && Some(r.redirect_uri.as_str()) == get("redirect_uri")
                    && r.dpop_jkt == proof.thumbprint
                    && r.client_key_json.as_deref().unwrap_or("") == binding
                    && atproto_oauth::verify_pkce(verifier, &r.challenge)
            }) else {
                return failure("invalid_grant", &current);
            };
            if row.consumed != 0 {
                db.prepare(
                    "UPDATE atproto_oauth_sessions SET revoked = 1 WHERE authorization_hash = ?1",
                )
                .bind_refs([&D1Type::Text(&code_hash)])?
                .run()
                .await?;
                return failure("invalid_grant", &current);
            }
            let id = new_token();
            // The insert is conditional on the still-unused code, within the same D1 transaction.
            let results = db.batch(vec![
                db.prepare("INSERT INTO atproto_oauth_sessions (id, account_id, client_id, dpop_jkt, client_key_json, scope, effective_scope, access_hash, access_expires_at, refresh_hash, refresh_expires_at, created_at, authorization_hash) SELECT ?1, account_id, client_id, dpop_jkt, client_key_json, scope, effective_scope, ?2, ?3, ?4, ?5, ?6, ?7 FROM atproto_oauth_requests WHERE code_hash = ?7 AND consumed = 0 AND code_expires_at > ?6")
                    .bind_refs([&D1Type::Text(&id), &D1Type::Text(&access_hash), &D1Type::Integer(access_exp as i32), &D1Type::Text(&refresh_hash), &D1Type::Integer(refresh_exp as i32), &D1Type::Integer(now as i32), &D1Type::Text(&code_hash)])?,
                db.prepare("UPDATE atproto_oauth_requests SET consumed = 1 WHERE code_hash = ?1 AND consumed = 0")
                    .bind_refs([&D1Type::Text(&code_hash)])?,
            ]).await?;
            if results
                .first()
                .and_then(|r| r.meta().ok())
                .flatten()
                .and_then(|m| m.changes)
                .unwrap_or(0)
                != 1
            {
                return failure("invalid_grant", &current);
            }
            (row.did, row.scope)
        }
        Some("refresh_token") => {
            if !client.grant_types.iter().any(|v| v == "refresh_token") {
                return failure("unauthorized_client", &current);
            }
            let Some(token) = get("refresh_token").filter(|v| v.starts_with("bdbrt_")) else {
                return failure("invalid_grant", &current);
            };
            let hash = hash_token(token);
            let row = db.prepare("SELECT s.id, s.account_id, a.atproto_did AS did, s.scope, s.client_key_json FROM atproto_oauth_sessions s JOIN forum_accounts a ON a.id = s.account_id WHERE s.refresh_hash = ?1 AND s.client_id = ?2 AND s.dpop_jkt = ?3 AND s.revoked = 0 AND s.refresh_expires_at > ?4 AND a.status = 'active' AND a.atproto_did IS NOT NULL")
                .bind_refs([&D1Type::Text(&hash), &D1Type::Text(client_id), &D1Type::Text(&proof.thumbprint), &D1Type::Integer(now as i32)])?.first::<RefreshGrant>(None).await?;
            let Some(row) = row.filter(|r| r.client_key_json.as_deref().unwrap_or("") == binding)
            else {
                return failure("invalid_grant", &current);
            };
            let Some(effective_scope) = effective_scopes(env, &row.scope).await else {
                return failure("invalid_scope", &current);
            };
            let result = db.prepare("UPDATE atproto_oauth_sessions SET access_hash = ?2, access_expires_at = ?3, refresh_hash = ?4, effective_scope=?6 WHERE id = ?1 AND refresh_hash = ?5 AND revoked = 0")
                .bind_refs([&D1Type::Text(&row.id), &D1Type::Text(&access_hash), &D1Type::Integer(access_exp as i32), &D1Type::Text(&refresh_hash), &D1Type::Text(&hash), &D1Type::Text(&effective_scope)])?.run().await?;
            if result.meta()?.and_then(|m| m.changes).unwrap_or(0) != 1 {
                return failure("invalid_grant", &current);
            }
            (row.did, row.scope)
        }
        _ => return failure("unsupported_grant_type", &current),
    };
    response(
        serde_json::json!({"access_token":access,"refresh_token":refresh,"token_type":"DPoP","expires_in":300,"scope":scope,"sub":did}),
        200,
        &current,
    )
}

/// Validate sender-constrained OAuth credentials before any XRPC handler sees them.
/// Legacy password sessions continue through their own JWT validation.
pub(super) async fn resource(request: &Request, env: &Env, path: &str) -> Result<Option<Response>> {
    let Some(auth) = request.headers().get("Authorization")? else {
        return Ok(None);
    };
    let Some((scheme, token)) = auth.split_once(' ') else {
        return Ok(None);
    };
    if !scheme.eq_ignore_ascii_case("DPoP") {
        if token.starts_with("bdbat_") {
            return Ok(Some(Response::error("DPoP required", 401)?));
        }
        return Ok(None);
    }
    let url = request.url()?;
    let issuer = url.origin().ascii_serialization();
    let now = unix_timestamp();
    let current = nonce(env, &issuer, now / 240)?;
    let reject = |error: &str, status: u16| -> Result<Option<Response>> {
        let mut res = response(serde_json::json!({"error":error}), status, &current)?;
        res.headers_mut()
            .set("WWW-Authenticate", &format!("DPoP error=\"{error}\""))?;
        res.headers_mut().set(
            "Access-Control-Expose-Headers",
            "DPoP-Nonce, WWW-Authenticate",
        )?;
        Ok(Some(res))
    };
    if !token.starts_with("bdbat_") || !path.starts_with("/xrpc/") {
        return reject("invalid_token", 401);
    }
    let Some(raw) = request.headers().get("DPoP")? else {
        return reject("use_dpop_nonce", 401);
    };
    let method = format!("{:?}", request.method()).to_uppercase();
    let proof = match atproto_dpop::verify(
        &raw,
        &method,
        url.as_str(),
        &current,
        Some(token),
        now as i64,
    ) {
        Ok(proof) => proof,
        Err(atproto_dpop::DpopError::Nonce) => {
            let previous = nonce(env, &issuer, (now / 240).saturating_sub(1))?;
            match atproto_dpop::verify(
                &raw,
                &method,
                url.as_str(),
                &previous,
                Some(token),
                now as i64,
            ) {
                Ok(proof) => proof,
                Err(_) => return reject("use_dpop_nonce", 401),
            }
        }
        Err(_) => return reject("invalid_dpop_proof", 401),
    };
    let db = env.d1("DB")?;
    let hash = hash_token(token);
    let row = db.prepare("SELECT coalesce(s.effective_scope,s.scope) AS scope FROM atproto_oauth_sessions s JOIN forum_accounts a ON a.id = s.account_id WHERE s.access_hash = ?1 AND s.dpop_jkt = ?2 AND s.revoked = 0 AND s.access_expires_at > ?3 AND a.status = 'active'")
        .bind_refs([&D1Type::Text(&hash), &D1Type::Text(&proof.thumbprint), &D1Type::Integer(now as i32)])?
        .first::<ResourceGrant>(None).await?;
    let Some(row) = row else {
        return reject("invalid_token", 401);
    };
    let generic = row
        .scope
        .split_whitespace()
        .any(|s| s == "transition:generic");
    let endpoint = path.trim_start_matches("/xrpc/");
    let repo_grant = row
        .scope
        .split_whitespace()
        .any(|s| atproto_oauth::repo_permission(s).is_some());
    let rpc_grant = row
        .scope
        .split_whitespace()
        .any(|s| atproto_oauth::rpc_permission(s).is_some());
    let email_grant = atproto_oauth::permits_account(&row.scope, "email", "manage");
    let import_grant = atproto_oauth::permits_account(&row.scope, "repo", "manage");
    let blob_grant = row
        .scope
        .split_whitespace()
        .any(|s| atproto_oauth::blob_permission(s).is_some());
    let chat = row
        .scope
        .split_whitespace()
        .any(|s| s == "transition:chat.bsky");
    let space_grant = row
        .scope
        .split_whitespace()
        .any(|s| atproto_oauth::space_permission(s).is_some());
    let allowed = (space_grant
        && matches!(
            endpoint,
            "com.atproto.space.createSpace"
                | "com.atproto.space.getSpace"
                | "com.atproto.space.updateSpace"
                | "com.atproto.space.deleteSpace"
                | "com.atproto.space.listSpaces"
                | "com.atproto.space.getDelegationToken"
                | "com.atproto.space.removeWriter"
                | "com.atproto.memberspace.putMembers"
                | "com.atproto.memberspace.removeMembers"
                | "com.atproto.memberspace.listMembers"
                | "com.atproto.space.createRecord"
                | "com.atproto.space.putRecord"
                | "com.atproto.space.deleteRecord"
                | "com.atproto.space.getRecord"
                | "com.atproto.space.listRecords"
                | "com.atproto.space.applyWrites"
                | "com.atproto.space.clearRecords"
                | "com.atproto.space.getRepo"
                | "com.atproto.space.listRepoOps"
                | "com.atproto.space.getLatestCommit"
                | "com.atproto.space.getBlob"
                | "com.atproto.space.listBlobs"
                | "com.atproto.space.exportSpaceMeta"
                | "com.atproto.space.importSpaceMeta"
                | "com.atproto.space.importRepo"
                | "com.atproto.space.listWriters"
        ))
        || (atproto_oauth::permits_identity(&row.scope, "handle")
            && endpoint == "com.atproto.identity.updateHandle")
        || (chat && endpoint.starts_with("chat.bsky."))
        || (rpc_grant && endpoint == "com.atproto.server.getServiceAuth")
        || (email_grant
            && matches!(
                endpoint,
                "com.atproto.server.requestEmailConfirmation"
                    | "com.atproto.server.confirmEmail"
                    | "com.atproto.server.requestEmailUpdate"
                    | "com.atproto.server.updateEmail"
            ))
        || (import_grant && endpoint == "com.atproto.repo.importRepo")
        || (blob_grant && endpoint == "com.atproto.repo.uploadBlob")
        || endpoint == "com.atproto.server.getSession"
        || (repo_grant
            && matches!(
                endpoint,
                "com.atproto.repo.createRecord"
                    | "com.atproto.repo.putRecord"
                    | "com.atproto.repo.deleteRecord"
                    | "com.atproto.repo.applyWrites"
            ))
        || (generic
            && (endpoint.starts_with("app.bsky.")
                || endpoint.starts_with("com.atproto.repo.")
                || endpoint == "com.atproto.moderation.createReport"
                || endpoint == "com.atproto.server.getServiceAuth"
                || endpoint == "com.atproto.server.getAccountInviteCodes"
                || endpoint == "com.atproto.sync.getRepoStatus"
                || endpoint == "com.atproto.sync.getLatestCommit"
                || endpoint == "com.atproto.repo.uploadBlob"));
    if !allowed {
        return reject("insufficient_scope", 403);
    }
    let proof_hash = hash_token(&format!("{}:{}", proof.thumbprint, proof.jti));
    if db
        .prepare("INSERT INTO atproto_oauth_proofs (proof_hash, expires_at) VALUES (?1, ?2)")
        .bind_refs([
            &D1Type::Text(&proof_hash),
            &D1Type::Integer((now + 600) as i32),
        ])?
        .run()
        .await
        .is_err()
    {
        return reject("invalid_dpop_proof", 401);
    }
    Ok(None)
}

#[derive(serde::Deserialize)]
pub(super) struct ResourceGrant {
    pub(super) scope: String,
}

pub(super) fn metadata(request: &Request, resource: bool) -> Result<Response> {
    let issuer = request.url()?.origin().ascii_serialization();
    let body = if resource {
        serde_json::json!({"resource":issuer,"authorization_servers":[issuer],"bearer_methods_supported":[],"dpop_signing_alg_values_supported":["ES256"]})
    } else {
        serde_json::json!({
            "issuer":issuer,
            "authorization_endpoint":format!("{issuer}/oauth/authorize"),
            "token_endpoint":format!("{issuer}/oauth/token"),
            "pushed_authorization_request_endpoint":format!("{issuer}/oauth/par"),
            "require_pushed_authorization_requests":true,
            "client_id_metadata_document_supported":true,
            "response_types_supported":["code"],
            "grant_types_supported":["authorization_code","refresh_token"],
            "code_challenge_methods_supported":["S256"],
            "token_endpoint_auth_methods_supported":["none","private_key_jwt"],
            "token_endpoint_auth_signing_alg_values_supported":["ES256"],
            "dpop_signing_alg_values_supported":["ES256"],
            "scopes_supported":["atproto","transition:generic","transition:email","transition:chat.bsky"],
            "authorization_response_iss_parameter_supported":true
        })
    };
    let mut res = Response::from_json(&body)?;
    res.headers_mut().set("Access-Control-Allow-Origin", "*")?;
    res.headers_mut()
        .set("Cache-Control", "public, max-age=300")?;
    Ok(res)
}

#[cfg(test)]
mod html_tests {
    use super::escape_html;

    #[test]
    fn authorization_page_escapes_all_html_delimiters() {
        assert_eq!(
            escape_html("<a href=\"x&y\">'</a>"),
            "&lt;a href=&quot;x&amp;y&quot;&gt;&#39;&lt;/a&gt;"
        );
        assert_eq!(escape_html("Conta Baú"), "Conta Baú");
    }
}

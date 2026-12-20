//! Adaptador GraphQL para os mesmos serviços e políticas das rotas sociais.
use super::*;
use async_graphql::{Error, Result as GraphqlResult};
use serde_json::{Value, json};

fn graphql_error(code: &'static str) -> Error {
    use async_graphql::ErrorExtensions;
    Error::new("Não foi possível concluir a operação social")
        .extend_with(|_, extensions| extensions.set("code", code))
}

fn id(input: &Value) -> GraphqlResult<&str> {
    let value = input["id"]
        .as_str()
        .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
    if uuid::Uuid::parse_str(value).is_err() {
        return Err(graphql_error("INVALID_INPUT"));
    }
    Ok(value)
}

fn request_for(
    identity: &crate::social_graphql::RequestIdentity,
    path: &str,
    method: Method,
    body: Option<Value>,
) -> GraphqlResult<Request> {
    let headers = worker::Headers::new();
    for (name, value) in [
        ("Origin", identity.origin.as_deref()),
        ("Cookie", identity.cookie.as_deref()),
        ("X-CSRF-Token", identity.csrf.as_deref()),
        ("CF-Connecting-IP", identity.connecting_ip.as_deref()),
    ] {
        if let Some(value) = value {
            headers
                .set(name, value)
                .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        }
    }
    if body.is_some() {
        headers
            .set("Content-Type", "application/json")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
    }
    let mut init = worker::RequestInit::new();
    init.with_method(method).with_headers(headers);
    if let Some(body) = body {
        init.with_body(Some(wasm_bindgen::JsValue::from_str(&body.to_string())));
    }
    Request::new_with_init(&format!("https://api.baudeberries.com{path}"), &init)
        .map_err(|_| graphql_error("INVALID_REQUEST"))
}

// Converte identificadores da interface em identificadores persistidos, sempre pelo cadastro local.
async fn resolve_social_ids(env: &Env, value: &mut Value) -> GraphqlResult<()> {
    const PREFIX: &str = "did:web:social.baudeberries.com:accounts:";
    fn collect(value: &Value, ids: &mut std::collections::BTreeSet<String>) {
        match value {
            Value::String(s) => {
                let s = s.strip_prefix("at://").unwrap_or(s);
                if let Some(id) = s.strip_prefix(PREFIX) {
                    ids.insert(id.split('/').next().unwrap_or_default().to_owned());
                }
            }
            Value::Array(items) => {
                for item in items {
                    collect(item, ids);
                }
            }
            Value::Object(fields) => {
                for item in fields.values() {
                    collect(item, ids);
                }
            }
            _ => {}
        }
    }
    fn replace(value: &mut Value, ids: &std::collections::HashMap<String, String>) {
        match value {
            Value::String(s) => {
                let uri = s.starts_with("at://");
                let raw = s.strip_prefix("at://").unwrap_or(s);
                if let Some(local) = raw.strip_prefix(PREFIX) {
                    let (id, suffix) = local
                        .split_once('/')
                        .map_or((local, String::new()), |(id, rest)| {
                            (id, format!("/{rest}"))
                        });
                    if let Some(did) = ids.get(id) {
                        *s = format!("{}{did}{suffix}", if uri { "at://" } else { "" });
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    replace(item, ids);
                }
            }
            Value::Object(fields) => {
                for item in fields.values_mut() {
                    replace(item, ids);
                }
            }
            _ => {}
        }
    }
    let mut local = std::collections::BTreeSet::new();
    collect(value, &mut local);
    let db = env
        .d1("DB")
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
    let mut ids = std::collections::HashMap::new();
    for id in local {
        let did = db
            .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1 AND status='active'")
            .bind_refs([&worker::D1Type::Text(&id)])
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .first::<String>(Some("atproto_did"))
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .ok_or_else(|| graphql_error("NOT_FOUND"))?;
        ids.insert(id, did);
    }
    replace(value, &ids);
    Ok(())
}

async fn normalize_chat_dids(env: &Env, value: &mut Value) -> GraphqlResult<()> {
    fn collect(value: &Value, dids: &mut std::collections::BTreeSet<String>) {
        match value {
            Value::Object(fields) => {
                if let Some(did) = fields.get("did").and_then(Value::as_str) {
                    if did.starts_with("did:") {
                        dids.insert(did.to_owned());
                    }
                }
                if let Some(did) = fields.get("actor").and_then(Value::as_str)
                    && did.starts_with("did:")
                {
                    dids.insert(did.to_owned());
                }
                if let Some(did) = fields
                    .get("uri")
                    .and_then(Value::as_str)
                    .and_then(|s| s.strip_prefix("at://"))
                    .and_then(|s| s.split('/').next())
                {
                    if did.starts_with("did:") {
                        dids.insert(did.to_owned());
                    }
                }
                for child in fields.values() {
                    collect(child, dids);
                }
            }
            Value::Array(items) => {
                for item in items {
                    collect(item, dids);
                }
            }
            _ => {}
        }
    }
    fn replace(value: &mut Value, ids: &std::collections::HashMap<String, String>) {
        match value {
            Value::Object(fields) => {
                if let Some(uri) = fields.get_mut("uri") {
                    if let Some((did, rest)) = uri
                        .as_str()
                        .and_then(|s| s.strip_prefix("at://"))
                        .and_then(|s| s.split_once('/'))
                    {
                        if let Some(id) = ids.get(did) {
                            *uri = json!(format!(
                                "at://did:web:social.baudeberries.com:accounts:{id}/{rest}"
                            ));
                        }
                    }
                }
                if let Some(did) = fields.get_mut("did") {
                    if let Some(id) = did.as_str().and_then(|s| ids.get(s)) {
                        *did = json!(format!("did:web:social.baudeberries.com:accounts:{id}"));
                    }
                }
                if let Some(actor) = fields.get_mut("actor") {
                    if let Some(id) = actor.as_str().and_then(|s| ids.get(s)) {
                        *actor = json!(format!("did:web:social.baudeberries.com:accounts:{id}"));
                    }
                }
                for child in fields.values_mut() {
                    replace(child, ids);
                }
            }
            Value::Array(items) => {
                for item in items {
                    replace(item, ids);
                }
            }
            _ => {}
        }
    }
    #[derive(serde::Deserialize)]
    struct IdentityRow {
        id: String,
        atproto_did: String,
    }
    let mut dids = std::collections::BTreeSet::new();
    collect(value, &mut dids);
    let dids: Vec<_> = dids.into_iter().collect();
    let mut ids = std::collections::HashMap::new();
    let db = env
        .d1("DB")
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
    for chunk in dids.chunks(90) {
        let placeholders = (1..=chunk.len())
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT id, atproto_did FROM forum_accounts WHERE atproto_did IN ({placeholders})"
        );
        let params: Vec<_> = chunk.iter().map(|did| worker::D1Type::Text(did)).collect();
        let refs: Vec<_> = params.iter().collect();
        let rows = db
            .prepare(&sql)
            .bind_refs(refs)
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .all()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .results::<IdentityRow>()
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        for row in rows {
            ids.insert(row.atproto_did, row.id);
        }
    }
    replace(value, &ids);
    Ok(())
}

pub(crate) async fn execute(
    env: &Env,
    identity: &crate::social_graphql::RequestIdentity,
    name: &str,
    input: Value,
) -> GraphqlResult<Value> {
    if !request_origin_allowed(identity.origin.as_deref(), env) {
        return Err(graphql_error("ORIGIN_NOT_ALLOWED"));
    }
    if name == "graph" && input["method"] == "app.bsky.unspecced.getAtmosphereTimelineV2" {
        let request = request_for(identity, "/social/activity", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let mut activity = super::external_records::activity_for_account(
            env,
            &user.account.id,
            input["input"]["cursor"].as_str(),
        )
        .await
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
        .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        normalize_chat_dids(env, &mut activity).await?;
        return Ok(activity);
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "app.bsky.unspecced.getAtmosphereApps"
                    | "app.bsky.unspecced.getAtmosphereExploreTab"
            )
        )
    {
        let language = input["input"]["langs"]
            .as_array()
            .and_then(|langs| langs.first())
            .and_then(Value::as_str)
            .unwrap_or("pt");
        let request = request_for(identity, "/social/discovery", Method::Get, None)?;
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let apps = super::social_discovery::apps(language, input["input"]["category"].as_str());
        if input["method"] == "app.bsky.unspecced.getAtmosphereApps" {
            return Ok(json!({"apps":apps}));
        }
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|u| u.active);
        let viewer = if let Some(user) = user {
            env.d1("DB")
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
                .bind_refs([&worker::D1Type::Text(&user.account.id)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .first::<String>(Some("atproto_did"))
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .unwrap_or_default()
        } else {
            String::new()
        };
        let mut result = super::external_records::explore(env, &viewer)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        result["apps"] = json!(apps);
        return Ok(result);
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "app.bsky.unspecced.getAtmosphereRecordView"
                    | "app.bsky.unspecced.getAtmosphereRecordViews"
            )
        )
    {
        let request = request_for(identity, "/social/records/views", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let batch = input["method"] == "app.bsky.unspecced.getAtmosphereRecordViews";
        let refs = if batch {
            input["input"]["records"]
                .as_array()
                .cloned()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?
        } else {
            vec![input["input"].clone()]
        };
        let mut views = super::external_records::views_for_account(env, &user.account.id, &refs)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        return Ok(if batch {
            json!({"views":views})
        } else {
            views.remove(0)
        });
    }
    if name == "graph" && input["method"] == "social.mediaLimits" {
        let request = request_for(identity, "/social/media", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        let _ = user;
        return Ok(json!({
            "imageMaxBytes": super::MAX_SOCIAL_MEDIA_BYTES,
            "videoMaxBytes": super::MAX_SOCIAL_VIDEO_BYTES,
            "videoMimeTypes": ["video/mp4", "video/webm"]
        }));
    }
    if name == "graph" && input["method"] == "social.handleAvailability" {
        let request = request_for(identity, "/social/handle-availability", Method::Get, None)?;
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let handle = input["input"]["handle"]
            .as_str()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let label = super::social_handles::managed_label(handle)
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        return super::social_handles::availability_result(env, handle, label)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    if name == "graph" && input["method"] == "account.deactivate" {
        let request = request_for(identity, "/auth/account/deactivate", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        return if super::account_lifecycle::deactivate_shared(env, &user.account.id)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
        {
            Ok(json!({}))
        } else {
            Err(graphql_error("ACCOUNT_DEACTIVATION_CONFLICT"))
        };
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some("account.requestDeletion" | "account.delete")
        )
    {
        let request = request_for(identity, "/auth/account/delete", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        if input["method"] == "account.requestDeletion" {
            return super::account_deletion::request_shared(env, &user.account.id)
                .await
                .map_err(|_| graphql_error("EMAIL_DELIVERY_FAILED"));
        }
        let token = input["input"]["token"]
            .as_str()
            .filter(|v| (32..=128).contains(&v.len()))
            .ok_or_else(|| graphql_error("INVALID_TOKEN"))?;
        let password = input["input"]["password"].as_str().unwrap_or("");
        if password.len() > 1024 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let result = super::account_deletion::delete_shared(env, &user.account.id, token, password)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        return if result == "OK" {
            Ok(json!({}))
        } else {
            Err(graphql_error(result))
        };
    }
    if name == "graph" && input["method"] == "account.exportChatPage" {
        let request = request_for(identity, "/auth/account/export", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let stage = input["input"]["stage"]
            .as_u64()
            .filter(|n| *n <= 4)
            .ok_or_else(|| graphql_error("INVALID_INPUT"))? as usize;
        let cursor = input["input"]["cursor"]
            .as_str()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v >= 0)
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        return social_chat::export_page(env, &user.account.id, stage, cursor)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    if name == "graph" && input["method"] == "account.updateHandle" {
        let request = request_for(identity, "/auth/account/handle", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let label = input["input"]["handle"]
            .as_str()
            .and_then(social_handles::managed_label)
            .ok_or_else(|| graphql_error("INVALID_HANDLE"))?;
        return match social_handles::change(env, &user.account.id, label, None)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
        {
            social_handles::Change::Done => Ok(json!({})),
            social_handles::Change::Unavailable => Err(graphql_error("HANDLE_UNAVAILABLE")),
            social_handles::Change::Pending => Err(graphql_error("HANDLE_UPDATE_PENDING")),
        };
    }
    if name == "graph" && input["method"] == "account.changePassword" {
        let request = request_for(identity, "/auth/account/password", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let current = input["input"]["currentPassword"]
            .as_str()
            .filter(|p| p.len() <= 1024)
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let password = input["input"]["password"]
            .as_str()
            .filter(|p| (12..=1024).contains(&p.len()) && !p.chars().any(char::is_control))
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let account = worker::D1Type::Text(&user.account.id);
        #[derive(serde::Deserialize)]
        struct Credential {
            password_hash: Option<String>,
        }
        let credential = db.prepare("SELECT password_hash FROM forum_accounts WHERE id=?1 AND status='active' AND provider='email'")
            .bind_refs([&account]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .first::<Credential>(None).await.map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .and_then(|row| row.password_hash).ok_or_else(|| graphql_error("PASSWORD_UNAVAILABLE"))?;
        if !crate::account_auth::verify_password(current, &credential) {
            return Err(graphql_error("INVALID_PASSWORD"));
        }
        let hash = crate::account_auth::hash_password(password, &new_token());
        let results = db.batch(vec![
            db.prepare("UPDATE forum_accounts SET password_hash=?1 WHERE id=?2 AND password_hash=?3 AND status='active'")
                .bind_refs([&worker::D1Type::Text(&hash), &account, &worker::D1Type::Text(&credential)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?,
            db.prepare("DELETE FROM forum_sessions WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND password_hash=?2)")
                .bind_refs([&account, &worker::D1Type::Text(&hash)]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?,
            db.prepare("UPDATE atproto_sessions SET revoked_at=CURRENT_TIMESTAMP WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND password_hash=?2)")
                .bind_refs([&account, &worker::D1Type::Text(&hash)]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?,
            db.prepare("UPDATE atproto_oauth_sessions SET revoked=1 WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND password_hash=?2)")
                .bind_refs([&account, &worker::D1Type::Text(&hash)]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?,
            db.prepare("DELETE FROM account_password_reset_tokens WHERE account_id=?1 AND EXISTS(SELECT 1 FROM forum_accounts WHERE id=?1 AND password_hash=?2)")
                .bind_refs([&account, &worker::D1Type::Text(&hash)]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?,
        ]).await.map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if results
            .first()
            .and_then(|r| r.meta().ok().flatten())
            .and_then(|m| m.changes)
            .unwrap_or(0)
            == 0
        {
            return Err(graphql_error("CONFLICT"));
        }
        return Ok(json!({}));
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "requestEmailUpdate"
                    | "requestEmailConfirmation"
                    | "requestInitialEmail"
                    | "updateEmail"
                    | "confirmEmail"
            )
        )
    {
        let method = input["method"]
            .as_str()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let request = request_for(
            identity,
            "/auth/account/email",
            Method::Post,
            Some(input["input"].clone()),
        )?;
        let response = account_email_challenges::handle_shared(request, env, method)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let status = response.status_code();
        let mut response = response;
        let body = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if status >= 400 {
            return Err(match body["error"].as_str() {
                Some("InvalidToken") => graphql_error("INVALID_TOKEN"),
                Some("EmailUnavailable") => graphql_error("EMAIL_UNAVAILABLE"),
                Some("EmailDeliveryFailed") => graphql_error("EMAIL_DELIVERY_FAILED"),
                Some("AuthenticationRequired" | "Forbidden") => graphql_error("UNAUTHENTICATED"),
                _ => graphql_error("INVALID_INPUT"),
            });
        }
        return Ok(body);
    }
    if name == "preferences" {
        let request = request_for(identity, "/social/preferences", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if let Some(prefs) = input.get("input").filter(|v| !v.is_null()) {
            if !valid_atproto_preferences(prefs) {
                return Err(graphql_error("INVALID_INPUT"));
            }
            if !is_local(env) && !rate_limit_allowed(&request, env).await {
                return Err(graphql_error("RATE_LIMITED"));
            }
            store_social_actor_preferences(&db, &user.account.id, prefs)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        }
        return load_social_actor_preferences(&db, &user.account.id)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    if name == "notificationPreferences" {
        let auth_request = request_for(
            identity,
            "/social/notification-preferences",
            Method::Post,
            None,
        )?;
        let user = authenticated_user(&auth_request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&auth_request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let patch = input.get("patch").filter(|v| !v.is_null());
        if patch.is_some() && !is_local(env) && !rate_limit_allowed(&auth_request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        match input["scope"].as_str() {
            Some("app") => {
                if let Some(patch) = patch {
                    if !valid_atproto_notification_preferences(patch) || patch.get("chat").is_some()
                    {
                        return Err(graphql_error("INVALID_INPUT"));
                    }
                    return store_atproto_notification_preferences(&db, &user.account.id, patch)
                        .await
                        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
                }
                return load_atproto_notification_preferences(&db, &user.account.id)
                    .await
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
            }
            Some("chat") => {
                return social_chat::account_notification_preferences(&db, &user.account.id, patch)
                    .await
                    .map_err(|_| graphql_error("INVALID_INPUT"));
            }
            _ => return Err(graphql_error("INVALID_INPUT")),
        }
    }
    if name == "repository" {
        let method = input["method"]
            .as_str()
            .filter(|m| {
                matches!(
                    *m,
                    "getRecord"
                        | "listRecords"
                        | "createRecord"
                        | "putRecord"
                        | "deleteRecord"
                        | "applyWrites"
                )
            })
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let mut params = input["input"].clone();
        let allowed_collection = |c: &str| {
            matches!(
                c,
                "app.bsky.actor.profile"
                    | "site.standard.document"
                    | "site.standard.publication"
                    | "place.stream.livestream"
                    | "app.bsky.graph.list"
                    | "app.bsky.graph.listitem"
                    | "app.bsky.graph.starterpack"
                    | "app.bsky.graph.referencelistoptout"
                    | "app.bsky.feed.threadgate"
                    | "app.bsky.feed.postgate"
                    | "app.bsky.actor.contentVisibilityDeclaration"
                    | "app.bsky.notification.declaration"
                    | "chat.bsky.actor.declaration"
            )
        };
        let collection = if method == "applyWrites" {
            let writes = params["writes"]
                .as_array()
                .filter(|w| !w.is_empty() && w.len() <= 200)
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            if writes
                .iter()
                .any(|w| !w["collection"].as_str().is_some_and(allowed_collection))
            {
                return Err(graphql_error("INVALID_INPUT"));
            }
            String::new()
        } else {
            params["collection"]
                .as_str()
                .filter(|c| allowed_collection(c))
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?
                .to_owned()
        };
        resolve_social_ids(env, &mut params).await?;
        let read = matches!(method, "getRecord" | "listRecords");
        let mut response = if read {
            let mut url =
                url::Url::parse("https://api.baudeberries.com/xrpc/com.atproto.repo.getRecord")
                    .map_err(|_| graphql_error("INVALID_REQUEST"))?;
            let fields = params
                .as_object()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            for (key, value) in fields {
                if matches!(
                    key.as_str(),
                    "repo" | "collection" | "rkey" | "cid" | "cursor" | "limit" | "reverse"
                ) && !value.is_null()
                {
                    url.query_pairs_mut().append_pair(
                        key,
                        &value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string()),
                    );
                }
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let request = request_for(identity, &path, Method::Get, None)?;
            atproto_records_worker::handle(request, env, method)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
        } else {
            let auth_request = request_for(identity, "/social/repository", Method::Post, None)?;
            let user = authenticated_user(&auth_request, env)
                .await
                .map_err(|_| graphql_error("UNAUTHENTICATED"))?
                .filter(|user| user.active)
                .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
            if !csrf_is_valid(&auth_request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
                return Err(graphql_error("INVALID_CSRF"));
            }
            if !is_local(env) && !rate_limit_allowed(&auth_request, env).await {
                return Err(graphql_error("RATE_LIMITED"));
            }
            let db = env
                .d1("DB")
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            let did = db
                .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1 AND status='active'")
                .bind_refs([&worker::D1Type::Text(&user.account.id)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .first::<String>(Some("atproto_did"))
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
            if params["repo"].as_str() != Some(&did) {
                return Err(graphql_error("FORBIDDEN"));
            }
            let writes = if method == "applyWrites" {
                params["writes"]
                    .as_array()
                    .cloned()
                    .ok_or_else(|| graphql_error("INVALID_INPUT"))?
            } else {
                let action = match method {
                    "createRecord" => "create",
                    "putRecord" => "put",
                    _ => "delete",
                };
                vec![
                    json!({"action": action, "collection": collection, "rkey": params["rkey"],
                    "value": params["record"], "swapRecord": params["swapRecord"]}),
                ]
            };
            let write_input = if params["swapCommit"].is_string() {
                json!({"swapCommit": params["swapCommit"]})
            } else {
                json!({})
            };
            atproto_records_worker::write_records(
                env,
                &user.account.id,
                &did,
                write_input,
                writes,
                method,
                identity.origin.as_deref(),
                vec![],
            )
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
        };
        if response.status_code() != 200 {
            if response.status_code() == 400 {
                let body = response.json::<Value>().await.ok();
                return Err(graphql_error(
                    match body.as_ref().and_then(|v| v["error"].as_str()) {
                        Some("RecordNotFound" | "RepoNotFound") => "NOT_FOUND",
                        Some("InvalidSwap" | "RecordAlreadyExists") => "CONFLICT",
                        _ => "INVALID_INPUT",
                    },
                ));
            }
            return Err(graphql_error(match response.status_code() {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                404 => "NOT_FOUND",
                409 => "CONFLICT",
                429 => "RATE_LIMITED",
                _ => "INVALID_INPUT",
            }));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "com.atproto.server.createAppPassword"
                    | "com.atproto.server.listAppPasswords"
                    | "com.atproto.server.revokeAppPassword"
            )
        )
    {
        let method = input["method"]
            .as_str()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let read = method == "com.atproto.server.listAppPasswords";
        let request = request_for(
            identity,
            "/social/account/app-passwords",
            if read { Method::Get } else { Method::Post },
            if read {
                None
            } else {
                Some(input["input"].clone())
            },
        )?;
        let mut response = match method {
            "com.atproto.server.createAppPassword" => {
                handle_atproto_create_app_password(request, env).await
            }
            "com.atproto.server.listAppPasswords" => {
                handle_atproto_list_app_passwords(request, env).await
            }
            _ => handle_atproto_revoke_app_password(request, env).await,
        }
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error(match response.status_code() {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                404 => "NOT_FOUND",
                409 => "CONFLICT",
                _ => "INVALID_INPUT",
            }));
        }
        if method == "com.atproto.server.revokeAppPassword" {
            return Ok(json!({}));
        }
        return response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    if name == "graph" && input["method"] == "getAccountAgeAttestation" {
        let request = request_for(identity, "/social/age-assurance", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let attested = db.prepare("SELECT CASE WHEN age_attested_at IS NOT NULL THEN 1 ELSE 0 END AS attested FROM forum_accounts WHERE id=?1")
            .bind_refs([&worker::D1Type::Text(&user.account.id)])
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .first::<i32>(Some("attested")).await.map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        return Ok(json!({"isOverAge16":attested == Some(1)}));
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some("app.bsky.ageassurance.getState" | "app.bsky.unspecced.getAgeAssuranceState")
        )
    {
        let request = request_for(identity, "/social/age-assurance", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        return if input["method"] == "app.bsky.unspecced.getAgeAssuranceState" {
            Ok(json!({"status":"unknown"}))
        } else {
            let db = env
                .d1("DB")
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            let created = db.prepare("SELECT strftime('%Y-%m-%dT%H:%M:%fZ',created_at) AS created_at FROM forum_accounts WHERE id=?1")
                .bind_refs([&worker::D1Type::Text(&user.account.id)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .first::<String>(Some("created_at")).await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            Ok(
                json!({"state":{"status":"unknown","access":"unknown"},"metadata":{"accountCreatedAt":created}}),
            )
        };
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some("app.bsky.notification.registerPush" | "app.bsky.notification.unregisterPush")
        )
    {
        let remove = input["method"] == "app.bsky.notification.unregisterPush";
        let request = request_for(
            identity,
            "/social/push",
            Method::Post,
            Some(input["input"].clone()),
        )?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let response =
            push_notifications::register_for_account(request, env, remove, Some(&user.account.id))
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error(match response.status_code() {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                429 => "RATE_LIMITED",
                _ => "INVALID_INPUT",
            }));
        }
        return Ok(json!({}));
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "app.bsky.contact.getSyncStatus"
                    | "app.bsky.contact.getMatches"
                    | "app.bsky.contact.startPhoneVerification"
                    | "app.bsky.contact.verifyPhone"
                    | "app.bsky.contact.importContacts"
                    | "app.bsky.contact.dismissMatch"
                    | "app.bsky.contact.removeData"
            )
        )
    {
        let method = input["method"]
            .as_str()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let method = method.rsplit('.').next().unwrap_or_default();
        let read = matches!(method, "getSyncStatus" | "getMatches");
        let mut path = url::Url::parse("https://api.baudeberries.com/social/contacts")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        if read {
            let fields = input["input"]
                .as_object()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            for (key, value) in fields {
                if matches!(key.as_str(), "limit" | "cursor") && !value.is_null() {
                    path.query_pairs_mut().append_pair(
                        key,
                        &value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string()),
                    );
                }
            }
        }
        let path = format!("{}?{}", path.path(), path.query().unwrap_or_default());
        let request = request_for(
            identity,
            &path,
            if read { Method::Get } else { Method::Post },
            if read {
                None
            } else {
                Some(input["input"].clone())
            },
        )?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !read && !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let mut response =
            contact_discovery::handle_for_account(request, env, method, Some(&user.account.id))
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error(match response.status_code() {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                429 => "RATE_LIMITED",
                503 => "SERVICE_UNAVAILABLE",
                _ => "INVALID_INPUT",
            }));
        }
        return response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    if name == "graph" && input["method"] == "getActorDeclarations" {
        let mut actor_input = input["input"].clone();
        resolve_social_ids(env, &mut actor_input).await?;
        let actor = actor_input["actor"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 320)
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let account = db.prepare("SELECT id FROM forum_accounts WHERE status='active' AND (id=?1 OR atproto_did=?1 OR handle=?1) LIMIT 1")
            .bind_refs([&worker::D1Type::Text(actor)])
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .first::<String>(Some("id")).await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .ok_or_else(|| graphql_error("NOT_FOUND"))?;
        let chat = social_chat::declaration(env, &account, "chat.bsky.actor.declaration")
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let notifications =
            social_chat::declaration(env, &account, "app.bsky.notification.declaration")
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        return Ok(json!({"chat":chat,"notifications":notifications}));
    }
    if name == "graph" && input["method"] == "app.bsky.feed.sendInteractions" {
        let request = request_for(
            identity,
            "/social/feed/interactions",
            Method::Post,
            Some(input["input"].clone()),
        )?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let response = feed_interactions::handle_for_account(request, env, &user.account.id)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        return if response.status_code() == 200 {
            Ok(json!({}))
        } else {
            Err(graphql_error("INVALID_INPUT"))
        };
    }
    if name == "graph" && input["method"] == "chat.bsky.actor.getStatus" {
        let request = request_for(identity, "/social/chat/status", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        let enabled = social_chat::access_allowed(env, &user.account.id)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        return Ok(
            json!({"chatDisabled": !enabled, "canCreateGroups": enabled, "groupMemberLimit": 100}),
        );
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "app.bsky.graph.muteActorList"
                    | "app.bsky.graph.unmuteActorList"
                    | "app.bsky.graph.muteThread"
                    | "app.bsky.graph.unmuteThread"
            )
        )
    {
        let auth = request_for(identity, "/social/graph", Method::Post, None)?;
        let user = authenticated_user(&auth, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&auth, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let mut params = input["input"].clone();
        resolve_social_ids(env, &mut params).await?;
        let request = request_for(identity, "/social/graph", Method::Post, Some(params))?;
        let method = input["method"].as_str().unwrap_or_default();
        let enabled = matches!(
            method,
            "app.bsky.graph.muteActorList" | "app.bsky.graph.muteThread"
        );
        let response = if method.ends_with("ActorList") {
            social_lists::mute_for_account(request, env, enabled, Some(&user.account.id)).await
        } else {
            social_drafts::mute_thread_for_account(request, env, enabled, Some(&user.account.id))
                .await
        }
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        return Ok(json!({}));
    }
    if name == "graph" {
        let method = input["method"].as_str().unwrap_or_default();
        let discovery = matches!(
            method,
            "app.bsky.unspecced.getSuggestedUsers"
                | "app.bsky.unspecced.getSuggestedOnboardingUsers"
                | "app.bsky.unspecced.getSuggestedUsersForDiscover"
                | "app.bsky.unspecced.getSuggestedUsersForExplore"
                | "app.bsky.unspecced.getSuggestedUsersForSeeMore"
                | "app.bsky.actor.getSuggestions"
        );
        if discovery {
            let request = request_for(identity, "/social/discovery", Method::Get, None)?;
            let user = authenticated_user(&request, env)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .filter(|u| u.active);
            let mut url = url::Url::parse("https://api.baudeberries.com/social/discovery")
                .map_err(|_| graphql_error("INVALID_REQUEST"))?;
            if let Some(limit) = input["input"].get("limit").filter(|v| !v.is_null()) {
                url.query_pairs_mut().append_pair(
                    "limit",
                    &limit
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| limit.to_string()),
                );
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let request = request_for(identity, &path, Method::Get, None)?;
            let mut response = if method == "app.bsky.actor.getSuggestions" {
                actor_suggestions_for_account(
                    request,
                    env,
                    user.as_ref().map(|u| u.account.id.as_str()),
                )
                .await
            } else {
                social_suggestions::unspecced_users_for_account(
                    request,
                    env,
                    false,
                    user.as_ref().map(|u| u.account.id.as_str()),
                )
                .await
            }
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if response.status_code() != 200 {
                return Err(graphql_error("INVALID_INPUT"));
            }
            let mut value = response
                .json::<Value>()
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            normalize_chat_dids(env, &mut value).await?;
            return Ok(value);
        }
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "app.bsky.unspecced.getSuggestedStarterPacks"
                    | "app.bsky.unspecced.getOnboardingSuggestedStarterPacks"
            )
        )
    {
        let auth = request_for(identity, "/social/discovery", Method::Get, None)?;
        let user = authenticated_user(&auth, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|u| u.active);
        let mut url = url::Url::parse("https://api.baudeberries.com/social/discovery")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        if let Some(limit) = input["input"].get("limit").filter(|v| !v.is_null()) {
            let raw = limit
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| limit.to_string());
            url.query_pairs_mut().append_pair("limit", &raw);
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let request = request_for(identity, &path, Method::Get, None)?;
        let mut response = social_lists::suggested_packs_for_account(
            request,
            env,
            false,
            user.as_ref().map(|u| u.account.id.as_str()),
        )
        .await
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "graph" {
        let method = input["method"].as_str().unwrap_or_default();
        let feed_method = match method {
            "app.bsky.feed.getFeed" => Some("getFeed"),
            "app.bsky.feed.getFeedGenerator" => Some("getFeedGenerator"),
            "app.bsky.feed.getFeedGenerators" => Some("getFeedGenerators"),
            "app.bsky.feed.getActorFeeds" => Some("getActorFeeds"),
            "app.bsky.unspecced.getSuggestedFeeds" => Some("getSuggestedFeeds"),
            "app.bsky.unspecced.getPopularFeedGenerators" => Some("getPopularFeedGenerators"),
            _ => None,
        };
        let trend_method = match method {
            "app.bsky.unspecced.getTrends" => Some("getTrends"),
            "app.bsky.unspecced.getTrendingTopics" => Some("getTrendingTopics"),
            _ => None,
        };
        if feed_method.is_some() || trend_method.is_some() {
            let request = request_for(identity, "/social/discovery", Method::Get, None)?;
            let user = authenticated_user(&request, env)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .filter(|u| u.active);
            let mut params = input["input"].clone();
            resolve_social_ids(env, &mut params).await?;
            let fields = params
                .as_object()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let mut url = url::Url::parse("https://api.baudeberries.com/social/discovery")
                .map_err(|_| graphql_error("INVALID_REQUEST"))?;
            for (key, value) in fields {
                let values: Vec<&Value> = value
                    .as_array()
                    .map(|a| a.iter().collect())
                    .unwrap_or_else(|| vec![value]);
                for value in values {
                    if !value.is_null() {
                        let raw = value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string());
                        if raw.len() > 2048 {
                            return Err(graphql_error("INVALID_INPUT"));
                        }
                        url.query_pairs_mut().append_pair(key, &raw);
                    }
                }
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let request = request_for(identity, &path, Method::Get, None)?;
            let account = user.as_ref().map(|u| u.account.id.as_str());
            let mut response = if let Some(method) = feed_method {
                social_feeds::handle_for_account(request, env, method, account).await
            } else {
                social_trends::handle_for_account(
                    request,
                    env,
                    trend_method.unwrap_or_default(),
                    account,
                )
                .await
            }
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if response.status_code() != 200 {
                return Err(graphql_error("INVALID_INPUT"));
            }
            let mut value = response
                .json::<Value>()
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            normalize_chat_dids(env, &mut value).await?;
            return Ok(value);
        }
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some("app.bsky.graph.getKnownFollowers" | "app.bsky.graph.getSuggestedFollowsByActor")
        )
    {
        let request = request_for(identity, "/social/graph", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        let mut params = input["input"].clone();
        resolve_social_ids(env, &mut params).await?;
        let fields = params
            .as_object()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let mut url = url::Url::parse("https://api.baudeberries.com/social/graph")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        for key in ["actor", "limit", "cursor"] {
            if let Some(v) = fields.get(key).filter(|v| !v.is_null()) {
                let raw = v
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string());
                if raw.len() > 2048 {
                    return Err(graphql_error("INVALID_INPUT"));
                }
                url.query_pairs_mut().append_pair(key, &raw);
            }
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let request = request_for(identity, &path, Method::Get, None)?;
        let mut response = if input["method"] == "app.bsky.graph.getKnownFollowers" {
            known_followers_for_account(request, env, Some(&user.account.id)).await
        } else {
            social_suggestions::follows_for_account(request, env, Some(&user.account.id)).await
        }
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "graph" {
        let method = match input["method"].as_str() {
            Some("app.bsky.feed.getAuthorFeed") => Some("getAuthorFeed"),
            Some("app.bsky.feed.getQuotes") => Some("getQuotes"),
            Some("app.bsky.feed.getActorLikes") => Some("getActorLikes"),
            Some("app.bsky.feed.getPostVersions") => Some("getPostVersions"),
            Some("app.bsky.feed.getListFeed") => Some("getListFeed"),
            _ => None,
        };
        if let Some(method) = method {
            let request = request_for(identity, "/social/feed", Method::Get, None)?;
            let user = authenticated_user(&request, env)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .filter(|u| u.active);
            if method == "getActorLikes" && user.is_none() {
                return Err(graphql_error("UNAUTHENTICATED"));
            }
            let mut params = input["input"].clone();
            resolve_social_ids(env, &mut params).await?;
            let fields = params
                .as_object()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let mut url = url::Url::parse("https://api.baudeberries.com/social/feed")
                .map_err(|_| graphql_error("INVALID_REQUEST"))?;
            for (key, value) in fields {
                if !value.is_null() {
                    let raw = value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string());
                    if raw.len() > 2048 {
                        return Err(graphql_error("INVALID_INPUT"));
                    }
                    url.query_pairs_mut().append_pair(key, &raw);
                }
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let request = request_for(identity, &path, Method::Get, None)?;
            let mut response = social_views::handle_for_account(
                request,
                env,
                method,
                user.as_ref().map(|u| u.account.id.as_str()),
            )
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if response.status_code() != 200 {
                return Err(graphql_error("INVALID_INPUT"));
            }
            let mut value = response
                .json::<Value>()
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            normalize_chat_dids(env, &mut value).await?;
            return Ok(value);
        }
    }
    if name == "graph" {
        let method = match input["method"].as_str() {
            Some("app.bsky.draft.getDrafts") => Some("getDrafts"),
            Some("app.bsky.draft.createDraft") => Some("createDraft"),
            Some("app.bsky.draft.updateDraft") => Some("updateDraft"),
            Some("app.bsky.draft.deleteDraft") => Some("deleteDraft"),
            Some("app.bsky.bookmark.getBookmarks") => Some("getBookmarks"),
            Some("app.bsky.bookmark.createBookmark") => Some("createBookmark"),
            Some("app.bsky.bookmark.deleteBookmark") => Some("deleteBookmark"),
            _ => None,
        };
        if let Some(method) = method {
            let read = matches!(method, "getDrafts" | "getBookmarks");
            let auth = request_for(
                identity,
                "/social/drafts",
                if read { Method::Get } else { Method::Post },
                None,
            )?;
            let user = authenticated_user(&auth, env)
                .await
                .map_err(|_| graphql_error("UNAUTHENTICATED"))?
                .filter(|u| u.active)
                .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
            if !read
                && !csrf_is_valid(&auth, &user).map_err(|_| graphql_error("INVALID_REQUEST"))?
            {
                return Err(graphql_error("INVALID_CSRF"));
            }
            let params = input["input"]
                .as_object()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let mut url = url::Url::parse("https://api.baudeberries.com/social/drafts")
                .map_err(|_| graphql_error("INVALID_REQUEST"))?;
            if read {
                for key in ["limit", "cursor"] {
                    if let Some(value) = params.get(key).filter(|v| !v.is_null()) {
                        url.query_pairs_mut().append_pair(
                            key,
                            &value
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| value.to_string()),
                        );
                    }
                }
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let request = request_for(
                identity,
                &path,
                if read { Method::Get } else { Method::Post },
                if read {
                    None
                } else {
                    Some(input["input"].clone())
                },
            )?;
            let mut response =
                social_drafts::handle_for_account(request, env, method, Some(&user.account.id))
                    .await
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if response.status_code() != 200 {
                return Err(graphql_error("INVALID_INPUT"));
            }
            if matches!(
                method,
                "deleteDraft" | "updateDraft" | "createBookmark" | "deleteBookmark"
            ) {
                return Ok(json!({}));
            }
            return response
                .json::<Value>()
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
        }
    }
    if name == "graph" && matches!(input["method"].as_str(), Some("getBlocks" | "getMutes")) {
        let request = request_for(identity, "/social/graph", Method::Get, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        let mut url = url::Url::parse("https://api.baudeberries.com/social/graph")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        if let Some(params) = input["input"].as_object() {
            for key in ["limit", "cursor"] {
                if let Some(v) = params.get(key).filter(|v| !v.is_null()) {
                    url.query_pairs_mut().append_pair(
                        key,
                        &v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string()),
                    );
                }
            }
        } else {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let request = request_for(identity, &path, Method::Get, None)?;
        let mut response = handle_relationship_list_for_account(
            request,
            env,
            input["method"] == "getBlocks",
            Some(&user.account.id),
        )
        .await
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "graph"
        && matches!(
            input["method"].as_str(),
            Some(
                "app.bsky.notification.listActivitySubscriptions"
                    | "app.bsky.notification.putActivitySubscription"
            )
        )
    {
        let put = input["method"] == "app.bsky.notification.putActivitySubscription";
        let auth = request_for(
            identity,
            "/social/activity",
            if put { Method::Post } else { Method::Get },
            None,
        )?;
        let user = authenticated_user(&auth, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if put && !csrf_is_valid(&auth, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let mut params = input["input"].clone();
        resolve_social_ids(env, &mut params).await?;
        let mut url = url::Url::parse("https://api.baudeberries.com/social/activity")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        if !put {
            for key in ["limit", "cursor"] {
                if let Some(v) = params.get(key).filter(|v| !v.is_null()) {
                    url.query_pairs_mut().append_pair(
                        key,
                        &v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string()),
                    );
                }
            }
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let request = request_for(
            identity,
            &path,
            if put { Method::Post } else { Method::Get },
            if put { Some(params) } else { None },
        )?;
        let mut response =
            social_notifications::activity_for_account(request, env, put, &user.account.id)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "graph" && input["method"] == "com.atproto.moderation.createReport" {
        let request = request_for(identity, "/social/reports", Method::Post, None)?;
        let user = authenticated_user(&request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|u| u.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        if !authorize_user(&user, AuthorizationAction::CreateReport, None, None) {
            return Err(graphql_error("FORBIDDEN"));
        }
        if !is_local(env) && !rate_limit_allowed(&request, env).await {
            return Err(graphql_error("RATE_LIMITED"));
        }
        let report = &input["input"];
        let reason_type = report["reasonType"]
            .as_str()
            .filter(|s| {
                (s.starts_with("com.atproto.moderation.defs#reason")
                    || s.starts_with("tools.ozone.report.defs#reason"))
                    && s.len() <= 128
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'#'))
            })
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let reason = report["reason"].as_str().unwrap_or("");
        if reason.chars().count() > 2000 {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let subject = &report["subject"];
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let account_id = &user.account.id;
        let (stored_subject, post_id) = if let Some(did) = subject["did"]
            .as_str()
            .filter(|_| subject.get("uri").is_none())
        {
            let id = did
                .strip_prefix("did:web:social.baudeberries.com:accounts:")
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let found = db
                .prepare("SELECT id FROM forum_accounts WHERE id=?1 AND status='active'")
                .bind_refs([&worker::D1Type::Text(id)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .first::<String>(Some("id"))
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if found.is_none() {
                return Err(graphql_error("NOT_FOUND"));
            }
            (subject.clone(), None)
        } else if let Some(uri) = subject["uri"].as_str() {
            let key = uri
                .rsplit_once("/app.bsky.feed.post/")
                .map(|(_, key)| key)
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            if let Some(rest) = key.strip_prefix("c_") {
                let (post, comment) = rest
                    .split_once('_')
                    .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
                if uuid::Uuid::parse_str(post).is_err() || uuid::Uuid::parse_str(comment).is_err() {
                    return Err(graphql_error("INVALID_INPUT"));
                }
                let found = db
                    .prepare("SELECT id FROM forum_comments WHERE id=?1 AND post_id=?2")
                    .bind_refs([&worker::D1Type::Text(comment), &worker::D1Type::Text(post)])
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                    .first::<String>(Some("id"))
                    .await
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
                if found.is_none() {
                    return Err(graphql_error("NOT_FOUND"));
                }
                (subject.clone(), Some(post.to_owned()))
            } else {
                if uuid::Uuid::parse_str(key).is_err() {
                    return Err(graphql_error("INVALID_INPUT"));
                }
                let found = db
                    .prepare("SELECT id FROM forum_posts WHERE id=?1 AND status='published'")
                    .bind_refs([&worker::D1Type::Text(key)])
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                    .first::<String>(Some("id"))
                    .await
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
                if found.is_none() {
                    return Err(graphql_error("NOT_FOUND"));
                }
                (subject.clone(), Some(key.to_owned()))
            }
        } else if subject["$type"] == "chat.bsky.convo.defs#messageRef" {
            let message = subject["messageId"]
                .as_str()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let convo = subject["convoId"]
                .as_str()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let found = db.prepare("SELECT m.id FROM atproto_chat_messages m JOIN atproto_chat_members v ON v.convo_id=m.convo_id WHERE m.id=?1 AND m.convo_id=?2 AND v.account_id=?3 AND v.status<>'left'")
                .bind_refs([&worker::D1Type::Text(message), &worker::D1Type::Text(convo), &worker::D1Type::Text(account_id)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?.first::<String>(Some("id")).await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if found.is_none() {
                return Err(graphql_error("FORBIDDEN"));
            }
            (subject.clone(), None)
        } else {
            return Err(graphql_error("INVALID_INPUT"));
        };
        let id = uuid::Uuid::new_v4().to_string();
        db.prepare("INSERT INTO forum_reports(id,post_id,reporter_account_id,subject_json,reason_type,reason) VALUES (?1,?2,?3,?4,?5,NULLIF(?6,''))")
            .bind_refs(&[worker::D1Type::Text(&id), post_id.as_deref().map_or(worker::D1Type::Null, worker::D1Type::Text),
                worker::D1Type::Text(account_id), worker::D1Type::Text(&stored_subject.to_string()),
                worker::D1Type::Text(reason_type), worker::D1Type::Text(reason)])
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?.run().await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        return Ok(json!({"id":id,"reasonType":reason_type,"subject":stored_subject}));
    }
    if name == "graph" {
        let method = input["method"]
            .as_str()
            .filter(|m| {
                matches!(
                    *m,
                    "getList"
                        | "getLists"
                        | "getActorStarterPacks"
                        | "getStarterPack"
                        | "getStarterPacks"
                        | "searchStarterPacks"
                        | "searchStarterPacksV2"
                        | "getListsWithMembership"
                        | "getStarterPacksWithMembership"
                        | "getListMutes"
                        | "getListBlocks"
                )
            })
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let auth_request = request_for(identity, "/social/graph", Method::Get, None)?;
        let user = authenticated_user(&auth_request, env)
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .filter(|user| user.active);
        if matches!(
            method,
            "getListsWithMembership"
                | "getStarterPacksWithMembership"
                | "getListMutes"
                | "getListBlocks"
        ) && user.is_none()
        {
            return Err(graphql_error("UNAUTHENTICATED"));
        }
        let mut normalized_input = input["input"].clone();
        resolve_social_ids(env, &mut normalized_input).await?;
        let params = normalized_input
            .as_object()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let mut url = url::Url::parse("https://api.baudeberries.com/social/graph")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        for (key, value) in params {
            let values: Vec<&Value> = value
                .as_array()
                .map(|a| a.iter().collect())
                .unwrap_or_else(|| vec![value]);
            for value in values {
                if value.is_null() {
                    continue;
                }
                let raw = value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string());
                if raw.len() > 2048 {
                    return Err(graphql_error("INVALID_INPUT"));
                }
                let normalized = if let Some(id) =
                    raw.strip_prefix("did:web:social.baudeberries.com:accounts:")
                {
                    db.prepare(
                        "SELECT atproto_did FROM forum_accounts WHERE id=?1 AND status='active'",
                    )
                    .bind_refs([&worker::D1Type::Text(id)])
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                    .first::<String>(Some("atproto_did"))
                    .await
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                    .ok_or_else(|| graphql_error("NOT_FOUND"))?
                } else {
                    raw
                };
                url.query_pairs_mut().append_pair(key, &normalized);
            }
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let request = request_for(identity, &path, Method::Get, None)?;
        let mut response = social_lists::handle_for_viewer(
            request,
            env,
            method,
            user.as_ref().map(|user| user.account.id.as_str()),
        )
        .await
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error(match response.status_code() {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                404 => "NOT_FOUND",
                _ => "INVALID_INPUT",
            }));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "chat" {
        let auth_request = request_for(identity, "/social/chat", Method::Post, None)?;
        let user = authenticated_user(&auth_request, env)
            .await
            .map_err(|_| graphql_error("UNAUTHENTICATED"))?
            .filter(|user| user.active)
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        if !csrf_is_valid(&auth_request, &user).map_err(|_| graphql_error("INVALID_REQUEST"))? {
            return Err(graphql_error("INVALID_CSRF"));
        }
        let method = input["method"]
            .as_str()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let read = matches!(
            method,
            "getConvo"
                | "getConvoAvailability"
                | "getConvoForMembers"
                | "getConvoMembers"
                | "getLog"
                | "getMessages"
                | "getUnreadCounts"
                | "listConvoRequests"
                | "listConvos"
                | "getJoinLinkPreviews"
                | "listJoinRequests"
                | "listMutualGroups"
        );
        let mut params = input["input"].clone();
        if !params.is_object() {
            return Err(graphql_error("INVALID_INPUT"));
        }
        // A interface usa identificadores locais para contas do Baú.
        if let Some(members) = params["members"].as_array_mut() {
            let db = env
                .d1("DB")
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            for member in members {
                if let Some(id) = member
                    .as_str()
                    .and_then(|s| s.strip_prefix("did:web:social.baudeberries.com:accounts:"))
                {
                    let id = worker::D1Type::Text(id);
                    let did = db.prepare("SELECT atproto_did FROM forum_accounts WHERE id = ?1 AND status = 'active'")
                        .bind_refs([&id]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                        .first::<String>(Some("atproto_did")).await.map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                        .ok_or_else(|| graphql_error("NOT_FOUND"))?;
                    *member = json!(did);
                }
            }
        }
        let mut url = url::Url::parse("https://api.baudeberries.com/social/chat")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        if read {
            if let Some(fields) = params.as_object() {
                for (key, value) in fields {
                    if let Some(values) = value.as_array() {
                        for item in values.iter().filter_map(Value::as_str) {
                            url.query_pairs_mut().append_pair(key, item);
                        }
                    } else if let Some(value) = value.as_str() {
                        url.query_pairs_mut().append_pair(key, value);
                    } else if !value.is_null() {
                        url.query_pairs_mut().append_pair(key, &value.to_string());
                    }
                }
            }
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let request = request_for(
            identity,
            &path,
            if read { Method::Get } else { Method::Post },
            if read { None } else { Some(params) },
        )?;
        let db = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let id = worker::D1Type::Text(&user.account.id);
        let did = db
            .prepare("SELECT atproto_did FROM forum_accounts WHERE id = ?1 AND status = 'active'")
            .bind_refs([&id])
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .first::<String>(Some("atproto_did"))
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .ok_or_else(|| graphql_error("UNAUTHENTICATED"))?;
        let group = matches!(
            method,
            "getJoinLinkPreviews"
                | "listJoinRequests"
                | "listMutualGroups"
                | "createGroup"
                | "editGroup"
                | "addMembers"
                | "removeMembers"
                | "createJoinLink"
                | "editJoinLink"
                | "enableJoinLink"
                | "disableJoinLink"
                | "requestJoin"
                | "withdrawJoinRequest"
                | "approveJoinRequest"
                | "rejectJoinRequest"
                | "updateJoinRequestsRead"
        );
        let mut response = if group {
            social_chat::handle_group_for_account(request, env, method, Some(&user.account.id))
                .await
        } else {
            social_chat::handle_for_account(request, env, method, &user.account.id, &did).await
        }
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error(match response.status_code() {
                401 => "UNAUTHENTICATED",
                403 => "FORBIDDEN",
                404 => "NOT_FOUND",
                429 => "RATE_LIMITED",
                _ => "INVALID_REQUEST",
            }));
        }
        let mut value = response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        normalize_chat_dids(env, &mut value).await?;
        return Ok(value);
    }
    if name == "sitemap" {
        let page = input["page"]
            .as_i64()
            .filter(|n| (0..=1_000_000).contains(n))
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        let database = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let count = database
            .prepare("SELECT COUNT(*) AS total FROM forum_posts WHERE status = 'published'")
            .first::<i64>(Some("total"))
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .unwrap_or(0);
        #[derive(serde::Deserialize)]
        struct Entry {
            id: String,
            published_at: String,
        }
        let offset = worker::D1Type::Integer((page * 1000) as i32);
        let rows = database.prepare("SELECT id, published_at FROM forum_posts WHERE status = 'published' ORDER BY published_at DESC, id DESC LIMIT 1000 OFFSET ?1")
            .bind_refs([&offset]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .all().await.map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .results::<Entry>().map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let entries = rows
            .into_iter()
            .map(|row| json!({"id": row.id, "publishedAt": row.published_at}))
            .collect::<Vec<_>>();
        return Ok(json!({"total": count, "entries": entries}));
    }
    if name == "posts" {
        let query: SocialQuery =
            serde_json::from_value(input).map_err(|_| graphql_error("INVALID_INPUT"))?;
        let request = request_for(identity, "/social/posts", Method::Get, None)?;
        let viewer = authenticated_user(&request, env)
            .await
            .ok()
            .flatten()
            .map(|user| user.account.id);
        if query.feed.as_deref() == Some("bookmarks") && viewer.is_none() {
            return Err(graphql_error("UNAUTHENTICATED"));
        }
        let page = load_social_posts(env, query, viewer.as_deref())
            .await
            .map_err(|error| match error {
                SocialLoadError::InvalidPagination => graphql_error("INVALID_PAGINATION"),
                SocialLoadError::Storage => graphql_error("INTERNAL_SERVER_ERROR"),
            })?;
        return serde_json::to_value(page).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    if name == "people" {
        let actor = input["actor"]
            .as_str()
            .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
        if matches!(input["kind"].as_str(), Some("likes" | "reposts")) {
            if uuid::Uuid::parse_str(actor).is_err() {
                return Err(graphql_error("INVALID_INPUT"));
            }
            let visible = handle_get_social_post(
                request_for(
                    identity,
                    &format!("/social/posts/{actor}"),
                    Method::Get,
                    None,
                )?,
                env,
                actor,
            )
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if visible.status_code() != 200 {
                return Err(graphql_error("NOT_FOUND"));
            }
            let first = input["first"].as_i64().unwrap_or(30).clamp(1, 50) as i32;
            let offset = match input["after"].as_str() {
                None | Some("") => 0,
                Some(value) => value
                    .parse::<i32>()
                    .ok()
                    .filter(|n| *n >= 0)
                    .ok_or_else(|| graphql_error("INVALID_PAGINATION"))?,
            };
            let viewer = authenticated_user(
                &request_for(identity, "/social/posts", Method::Get, None)?,
                env,
            )
            .await
            .ok()
            .flatten()
            .map(|user| user.account.id)
            .unwrap_or_default();
            let table = if input["kind"] == "likes" {
                "forum_reactions"
            } else {
                "forum_reposts"
            };
            let sql = format!(
                "SELECT a.id, a.handle, a.display_name, a.avatar_url, EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?2 AND f.followed_account_id = a.id) AS followed_by_viewer FROM {table} r JOIN forum_accounts a ON a.id = r.account_id WHERE r.post_id = ?1 AND a.status = 'active' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2)) ORDER BY r.created_at DESC, a.id DESC LIMIT ?3 OFFSET ?4"
            );
            let db = env
                .d1("DB")
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            let rows = db
                .prepare(&sql)
                .bind_refs([
                    &worker::D1Type::Text(actor),
                    &worker::D1Type::Text(&viewer),
                    &worker::D1Type::Integer(first + 1),
                    &worker::D1Type::Integer(offset),
                ])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .all()
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .results::<SocialAccountRow>()
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            let has_next = rows.len() > first as usize;
            let nodes = rows
                .into_iter()
                .take(first as usize)
                .map(|row| SocialAccountRecord {
                    id: row.id,
                    handle: row.handle,
                    display_name: row.display_name,
                    avatar_url: row.avatar_url,
                    followed_by_viewer: row.followed_by_viewer > 0,
                })
                .collect::<Vec<_>>();
            let end = i64::from(offset) + nodes.len() as i64;
            return Ok(
                json!({"nodes": nodes, "pageInfo": {"hasNextPage": has_next, "endCursor": end.to_string()}}),
            );
        }
        let kind = match input["kind"].as_str() {
            Some("followers") => "followers",
            Some("following") => "following",
            _ => return Err(graphql_error("INVALID_INPUT")),
        };
        let database = env
            .d1("DB")
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        let actor = worker::D1Type::Text(actor);
        let handle = database
            .prepare("SELECT handle FROM forum_accounts WHERE (id = ?1 OR handle = ?1) AND status = 'active'")
            .bind_refs([&actor]).map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .first::<String>(Some("handle")).await.map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
            .ok_or_else(|| graphql_error("NOT_FOUND"))?;
        if handle.is_empty()
            || handle.len() > 32
            || !handle
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(graphql_error("INVALID_INPUT"));
        }
        let mut url = url::Url::parse("https://api.baudeberries.com")
            .map_err(|_| graphql_error("INVALID_REQUEST"))?;
        url.set_path(&format!("/social/profiles/{handle}/{kind}"));
        if let Some(first) = input["first"].as_i64() {
            url.query_pairs_mut()
                .append_pair("first", &first.to_string());
        }
        if let Some(after) = input["after"].as_str() {
            url.query_pairs_mut().append_pair("after", after);
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        let response = handle_social_profile(
            request_for(identity, &path, Method::Get, None)?,
            env,
            &handle,
            Some(kind),
        )
        .await
        .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
        if response.status_code() != 200 {
            return Err(graphql_error("NOT_FOUND"));
        }
        let mut response = response;
        return response
            .json::<Value>()
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"));
    }
    let response = match name {
        "session" => {
            handle_auth_session(
                request_for(identity, "/auth/session", Method::Get, None)?,
                env,
            )
            .await
        }
        "profile" => {
            let supplied = input["handle"]
                .as_str()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let resolved;
            let handle = if uuid::Uuid::parse_str(supplied).is_ok() {
                let database = env
                    .d1("DB")
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
                let account = worker::D1Type::Text(supplied);
                resolved = database
                    .prepare(
                        "SELECT handle FROM forum_accounts WHERE id = ?1 AND status = 'active'",
                    )
                    .bind_refs([&account])
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                    .first::<String>(Some("handle"))
                    .await
                    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                    .ok_or_else(|| graphql_error("NOT_FOUND"))?;
                resolved.as_str()
            } else {
                supplied
            };
            if handle.is_empty()
                || handle.len() > 32
                || !handle
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
            {
                return Err(graphql_error("INVALID_INPUT"));
            }
            handle_social_profile(
                request_for(
                    identity,
                    &format!("/social/profiles/{handle}"),
                    Method::Get,
                    None,
                )?,
                env,
                handle,
                None,
            )
            .await
        }
        "search" | "notifications" => {
            let mut url = url::Url::parse("https://api.baudeberries.com")
                .map_err(|_| graphql_error("INVALID_REQUEST"))?;
            url.set_path(if name == "search" {
                "/social/search"
            } else {
                "/social/notifications"
            });
            if let Some(fields) = input.as_object() {
                for (key, value) in fields {
                    if let Some(value) = value.as_str() {
                        url.query_pairs_mut().append_pair(key, value);
                    } else if let Some(value) = value.as_i64() {
                        url.query_pairs_mut().append_pair(key, &value.to_string());
                    }
                }
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let request = request_for(identity, &path, Method::Get, None)?;
            if name == "search" {
                handle_social_search(request, env).await
            } else {
                handle_social_notifications(request, env, "/social/notifications").await
            }
        }
        "post" | "deletePost" => {
            let id = id(&input)?;
            let method = if name == "post" {
                Method::Get
            } else {
                Method::Delete
            };
            let request = request_for(identity, &format!("/social/posts/{id}"), method, None)?;
            if name == "post" {
                handle_get_social_post(request, env, id).await
            } else {
                handle_delete_post(request, env, id).await
            }
        }
        "comments" => {
            let id = id(&input)?;
            let visible = handle_get_social_post(
                request_for(identity, &format!("/social/posts/{id}"), Method::Get, None)?,
                env,
                id,
            )
            .await
            .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            if visible.status_code() != 200 {
                return Err(graphql_error("NOT_FOUND"));
            }
            handle_list_comments(
                request_for(
                    identity,
                    &format!("/social/posts/{id}/comments"),
                    Method::Get,
                    None,
                )?,
                env,
                id,
            )
            .await
        }
        "readNotifications" => {
            handle_social_notifications(
                request_for(
                    identity,
                    "/social/notifications/read-all",
                    Method::Post,
                    None,
                )?,
                env,
                "/social/notifications/read-all",
            )
            .await
        }
        "updateProfile" => {
            handle_update_account_profile(
                request_for(identity, "/auth/account", Method::Patch, Some(input))?,
                env,
            )
            .await
        }
        "reportPost" => {
            let id = id(&input)?;
            handle_create_report(
                request_for(
                    identity,
                    &format!("/social/posts/{id}/report"),
                    Method::Post,
                    Some(json!({"reason": input["reason"]})),
                )?,
                env,
                id,
            )
            .await
        }
        "createPost" => {
            handle_create_post(
                request_for(identity, "/social/posts", Method::Post, Some(input))?,
                env,
            )
            .await
        }
        "createComment" => {
            let id = id(&input)?;
            handle_create_comment(
                request_for(
                    identity,
                    &format!("/social/posts/{id}/comments"),
                    Method::Post,
                    Some(json!({"bodyMarkdown": input["bodyMarkdown"], "parentCommentId": input["parentCommentId"], "quotePostId": input["quotePostId"]})),
                )?,
                env,
                id,
            )
            .await
        }
        "interaction" | "relationship" => {
            let id = id(&input)?;
            let kind = input["kind"]
                .as_str()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let enabled = input["enabled"]
                .as_bool()
                .ok_or_else(|| graphql_error("INVALID_INPUT"))?;
            let method = if enabled {
                Method::Post
            } else {
                Method::Delete
            };
            if name == "interaction" {
                if !matches!(kind, "reaction" | "repost" | "bookmark") {
                    return Err(graphql_error("INVALID_INPUT"));
                }
                let body = (enabled && kind == "reaction").then(|| json!({"reaction": "like"}));
                handle_social_post_interaction(
                    request_for(
                        identity,
                        &format!("/social/posts/{id}/{kind}"),
                        method,
                        body,
                    )?,
                    env,
                    id,
                    kind,
                )
                .await
            } else {
                if !matches!(kind, "follow" | "block" | "mute") {
                    return Err(graphql_error("INVALID_INPUT"));
                }
                handle_social_relationship(
                    request_for(
                        identity,
                        &format!("/social/accounts/{id}/{kind}"),
                        method,
                        None,
                    )?,
                    env,
                    id,
                    kind,
                )
                .await
            }
        }
        _ => return Err(graphql_error("UNKNOWN_OPERATION")),
    }
    .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
    let mut response = response;
    if !(200..300).contains(&response.status_code()) {
        return Err(graphql_error(match response.status_code() {
            400 => "INVALID_INPUT",
            401 => "UNAUTHENTICATED",
            403 => "FORBIDDEN",
            404 => "NOT_FOUND",
            409 => "CONFLICT",
            429 => "RATE_LIMITED",
            _ => "INTERNAL_SERVER_ERROR",
        }));
    }
    if response.status_code() == 204 {
        return Ok(json!({"success": true}));
    }
    let mut body = response
        .json::<Value>()
        .await
        .map_err(|_| graphql_error("INVALID_RESPONSE"))?;
    if name == "session" {
        if let Some(id) = body["account"]["id"].as_str() {
            let db = env
                .d1("DB")
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            let row = db
                .prepare("SELECT email, email_verified_at FROM forum_accounts WHERE id=?1")
                .bind_refs([&worker::D1Type::Text(id)])
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?
                .first::<Value>(None)
                .await
                .map_err(|_| graphql_error("INTERNAL_SERVER_ERROR"))?;
            body["email"] = row.as_ref().map_or(Value::Null, |r| r["email"].clone());
            body["emailVerified"] = json!(
                row.as_ref()
                    .is_some_and(|r| !r["email_verified_at"].is_null())
            );
        }
    }
    Ok(body)
}

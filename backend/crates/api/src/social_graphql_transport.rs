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

async fn normalize_chat_dids(env: &Env, value: &mut Value) -> GraphqlResult<()> {
    fn collect(value: &Value, dids: &mut std::collections::BTreeSet<String>) {
        match value {
            Value::Object(fields) => {
                if let Some(did) = fields.get("did").and_then(Value::as_str) {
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
                if let Some(did) = fields.get_mut("did") {
                    if let Some(id) = did.as_str().and_then(|s| ids.get(s)) {
                        *did = json!(format!("did:web:social.baudeberries.com:accounts:{id}"));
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
        let mut response =
            social_chat::handle_for_account(request, env, method, &user.account.id, &did)
                .await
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
                    Some(json!({"bodyMarkdown": input["bodyMarkdown"], "parentCommentId": input["parentCommentId"]})),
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
    response
        .json::<Value>()
        .await
        .map_err(|_| graphql_error("INVALID_RESPONSE"))
}

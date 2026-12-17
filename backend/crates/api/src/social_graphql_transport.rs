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

pub(crate) async fn execute(
    env: &Env,
    identity: &crate::social_graphql::RequestIdentity,
    name: &str,
    input: Value,
) -> GraphqlResult<Value> {
    if !request_origin_allowed(identity.origin.as_deref(), env) {
        return Err(graphql_error("ORIGIN_NOT_ALLOWED"));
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
                    Some(json!({"bodyMarkdown": input["bodyMarkdown"]})),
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

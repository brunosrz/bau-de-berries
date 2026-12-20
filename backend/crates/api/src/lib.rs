//! Schema GraphQL e contratos públicos da API Rust.

use async_graphql::{EmptySubscription, ErrorExtensions, Object, Schema};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;

#[cfg(all(target_arch = "wasm32", feature = "wasm-coverage"))]
#[path = "../../../scripts/wasm-coverage.rs"]
mod wasm_coverage;

pub mod account_auth;
pub mod atproto_auth;
pub mod atproto_crypto;
pub mod atproto_data;
pub mod atproto_dpop;
#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
pub mod atproto_firehose;
#[cfg(all(test, not(feature = "worker-coverage")))]
#[path = "atproto_lexicons.rs"]
mod atproto_lexicons;
pub mod atproto_oauth;
pub mod atproto_plc;
#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub mod atproto_relay;
pub mod atproto_repo;
pub mod atproto_service_auth;
pub mod atproto_space_kem;
#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) mod atproto_star;
pub mod authorization;
pub mod d1_operations;
#[cfg(all(test, not(feature = "worker-coverage")))]
#[path = "feed_interactions.rs"]
mod feed_interactions;
#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
mod notification_grouping;
#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) mod ozone_fingerprint;
#[cfg(all(test, not(target_arch = "wasm32"), not(feature = "worker-coverage")))]
#[path = "plc_provisioning.rs"]
mod plc_provisioning;
pub mod social_domain;
pub mod social_graphql;
#[cfg(all(test, not(feature = "worker-coverage")))]
#[path = "social_handles.rs"]
mod social_handles;
pub mod social_media;
pub mod social_pagination;

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn resend_confirmation_payload(
    from: &str,
    recipient: &str,
    subject: &str,
    text: &str,
    html: &str,
) -> serde_json::Value {
    serde_json::json!({
        "from": from,
        "to": [recipient],
        "subject": subject,
        "text": text,
        "html": html,
    })
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn confirmation_email_html(body_template: &str, verify_url: &str) -> String {
    let body = escape_email_html(body_template);
    let url = escape_email_html(verify_url);
    let link = format!("<a href=\"{url}\">{url}</a>");
    let body = body
        .replace("{verificationUrl}", &link)
        .replace('\n', "<br>");

    format!(
        "<!doctype html><html lang=\"pt-BR\"><body style=\"margin:0;background:#090909;color:#f5f5f5;font-family:Arial,sans-serif\"><table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\"><tr><td align=\"center\" style=\"padding:32px 16px\"><table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"max-width:560px;background:#111;border:1px solid #292929;border-radius:16px\"><tr><td style=\"padding:28px\"><img src=\"https://www.baudeberries.com/favicon-192x192.png\" width=\"48\" height=\"48\" alt=\"Baú de Berries\" style=\"display:block;border:0;border-radius:12px\"><h1 style=\"font-size:22px;line-height:1.3;margin:20px 0 12px\">Baú de Berries</h1><p style=\"font-size:16px;line-height:1.7;margin:0\">{body}</p></td></tr></table></td></tr></table></body></html>"
    )
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
fn escape_email_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn resend_request_succeeded(status: u16) -> bool {
    (200..300).contains(&status)
}

#[cfg(test)]
mod resend_tests {
    use super::{confirmation_email_html, resend_confirmation_payload, resend_request_succeeded};

    #[test]
    fn confirmation_payload_targets_only_the_recipient_as_plain_text() {
        let payload = resend_confirmation_payload(
            "Baú de Berries <contato@baudeberries.com>",
            "person@example.com",
            "Confirme seu e-mail",
            "Acesse https://example.com/verify?token=opaque",
            "<p>Confirme: {verificationUrl}</p>",
        );

        assert_eq!(payload["from"], "Baú de Berries <contato@baudeberries.com>");
        assert_eq!(payload["to"][0], "person@example.com");
        assert_eq!(payload["subject"], "Confirme seu e-mail");
        assert_eq!(
            payload["text"],
            "Acesse https://example.com/verify?token=opaque"
        );
        assert_eq!(payload["html"], "<p>Confirme: {verificationUrl}</p>");
    }

    #[test]
    fn confirmation_email_html_brands_and_escapes_untrusted_content() {
        let html = confirmation_email_html(
            "Clique em {verificationUrl}\n<script>alert(1)</script>",
            "https://api-preview.baudeberries.com/pr-28/auth/email/verify?token=a&b",
        );

        assert!(html.contains("https://www.baudeberries.com/favicon-192x192.png"));
        assert!(html.contains("<a href=\"https://api-preview.baudeberries.com/pr-28/auth/email/verify?token=a&amp;b\">"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn accepts_only_success_status_codes() {
        assert!(resend_request_succeeded(200));
        assert!(resend_request_succeeded(202));
        assert!(!resend_request_succeeded(199));
        assert!(!resend_request_succeeded(400));
        assert!(!resend_request_succeeded(429));
        assert!(!resend_request_succeeded(500));
    }
}

pub fn normalize_preview_path<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let id = prefix.strip_prefix("/pr-")?;
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let suffix = path.strip_prefix(prefix)?;
    if !suffix.is_empty() && !suffix.starts_with('/') {
        return None;
    }
    Some(if suffix.is_empty() { "/" } else { suffix })
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn is_valid_oauth_return_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains(['\\', '?', '#'])
        && !path.chars().any(char::is_control)
}

#[cfg(test)]
mod oauth_return_path_tests {
    use super::is_valid_oauth_return_path;

    #[test]
    fn allows_only_local_path_only_redirect_targets() {
        assert!(is_valid_oauth_return_path("/login"));
        assert!(is_valid_oauth_return_path("/en/login"));
        assert!(!is_valid_oauth_return_path("https://attacker.example"));
        assert!(!is_valid_oauth_return_path("//attacker.example"));
        assert!(!is_valid_oauth_return_path(
            "/login?next=https://attacker.example"
        ));
        assert!(!is_valid_oauth_return_path("/\\\\attacker.example"));
    }
}

#[cfg(test)]
mod preview_path_tests {
    use super::normalize_preview_path;

    #[test]
    fn strips_only_the_matching_preview_prefix() {
        assert_eq!(
            normalize_preview_path("/pr-42/social/posts", "/pr-42"),
            Some("/social/posts")
        );
        assert_eq!(normalize_preview_path("/pr-42", "/pr-42"), Some("/"));
        assert_eq!(
            normalize_preview_path("/pr-420/social/posts", "/pr-42"),
            None
        );
        assert_eq!(
            normalize_preview_path("/pr-42/social/posts", "/pr-43"),
            None
        );
        assert_eq!(
            normalize_preview_path("/preview/social/posts", "/preview"),
            None
        );
    }
}

pub type ApiSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
mod worker_entry;

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn social_people(
        &self,
        ctx: &async_graphql::Context<'_>,
        actor: String,
        kind: String,
        first: Option<i32>,
        after: Option<String>,
    ) -> async_graphql::Result<social_graphql::SocialPeoplePage> {
        social_graphql::typed(
            ctx,
            "people",
            serde_json::json!({"actor": actor, "kind": kind, "first": first, "after": after}),
        )
        .await
    }
    async fn social_sitemap(
        &self,
        ctx: &async_graphql::Context<'_>,
        page: i32,
    ) -> async_graphql::Result<social_graphql::SocialSitemapPage> {
        social_graphql::typed(ctx, "sitemap", serde_json::json!({"page": page})).await
    }

    async fn social_posts(
        &self,
        ctx: &async_graphql::Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        search: Option<String>,
        feed: Option<String>,
        author: Option<String>,
    ) -> async_graphql::Result<social_graphql::SocialPostPage> {
        social_graphql::posts(
            ctx,
            serde_json::json!({
                "first": first, "after": after, "q": search, "feed": feed, "author": author
            }),
        )
        .await
    }

    async fn social_post(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
    ) -> async_graphql::Result<social_graphql::SocialPostView> {
        let value = social_graphql::operation(ctx, "post", serde_json::json!({"id": id}))
            .await?
            .0;
        serde_json::from_value(value)
            .map_err(|_| async_graphql::Error::new("Resposta social inválida"))
    }

    async fn social_profile(
        &self,
        ctx: &async_graphql::Context<'_>,
        handle: String,
    ) -> async_graphql::Result<social_graphql::SocialProfilePage> {
        social_graphql::typed(ctx, "profile", serde_json::json!({"handle": handle})).await
    }

    async fn social_search(
        &self,
        ctx: &async_graphql::Context<'_>,
        query: String,
    ) -> async_graphql::Result<social_graphql::SocialSearchPage> {
        social_graphql::typed(ctx, "search", serde_json::json!({"q": query, "first": 10})).await
    }

    async fn social_comments(
        &self,
        ctx: &async_graphql::Context<'_>,
        post_id: String,
    ) -> async_graphql::Result<Vec<social_graphql::SocialCommentView>> {
        social_graphql::typed(ctx, "comments", serde_json::json!({"id": post_id})).await
    }

    async fn social_notifications(
        &self,
        ctx: &async_graphql::Context<'_>,
        filter: Option<String>,
        after: Option<String>,
        feed: Option<String>,
    ) -> async_graphql::Result<social_graphql::SocialNotificationPage> {
        social_graphql::typed(
            ctx,
            "notifications",
            serde_json::json!({"filter": filter, "after": after, "feed": feed}),
        )
        .await
    }

    async fn account_session(
        &self,
        ctx: &async_graphql::Context<'_>,
    ) -> async_graphql::Result<social_graphql::AccountSessionView> {
        social_graphql::typed(ctx, "session", serde_json::json!({})).await
    }

    async fn foundation_status(&self) -> &'static str {
        "Baú de Berries API"
    }

    async fn backend_capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            api: "graphql",
            persistence: "cloudflare_d1",
            object_storage: "cloudflare_r2",
        }
    }

    async fn backend_modules(
        &self,
        first: Option<i32>,
        after: Option<String>,
    ) -> async_graphql::Result<BackendModulesPage> {
        let first = first.unwrap_or(3);
        if !(1..=25).contains(&first) {
            return Err(async_graphql::Error::new("limite de paginação inválido")
                .extend_with(|_, extensions| extensions.set("code", "INVALID_PAGINATION")));
        }
        let start = match after {
            Some(cursor) => decode_cursor(&cursor).ok_or_else(|| {
                async_graphql::Error::new("cursor de paginação inválido")
                    .extend_with(|_, extensions| extensions.set("code", "INVALID_PAGINATION"))
            })?,
            None => 0,
        };
        let modules = [
            "identity",
            "community",
            "catalog",
            "commerce",
            "editorial",
            "storage",
            "api",
        ];
        if start > modules.len() {
            return Err(async_graphql::Error::new("cursor de paginação inválido")
                .extend_with(|_, extensions| extensions.set("code", "INVALID_PAGINATION")));
        }
        let end = (start + first as usize).min(modules.len());
        let nodes = modules[start..end]
            .iter()
            .map(|name| BackendModule {
                name,
                state: "foundation_only",
            })
            .collect::<Vec<_>>();
        Ok(BackendModulesPage {
            nodes,
            page_info: PageInfo {
                has_next_page: end < modules.len(),
                end_cursor: (end > start).then(|| encode_cursor(end)),
            },
        })
    }
}

fn encode_cursor(index: usize) -> String {
    URL_SAFE_NO_PAD.encode(format!("v1:{index}"))
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn origin_is_allowed(origin: Option<&str>, allowed_origins: &str) -> bool {
    origin.is_none_or(|origin| {
        allowed_origins
            .split(',')
            .map(str::trim)
            .any(|allowed| origin_matches(origin, allowed))
    })
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn validate_site_return_origin(
    raw_origin: &str,
    allowed_origins: &str,
    app_environment: &str,
    production_site_url: &str,
) -> Option<String> {
    let url = worker::Url::parse(raw_origin).ok()?;
    let host = url.host_str()?;
    let local_http = app_environment == "local"
        && url.scheme() == "http"
        && matches!(host, "localhost" | "127.0.0.1");
    if (url.scheme() != "https" && !local_http)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }

    let origin = url.origin().ascii_serialization();
    if !origin_is_allowed(Some(&origin), allowed_origins) {
        return None;
    }
    match app_environment {
        "preview" if host.ends_with(".vercel.app") => {
            let production_origin = worker::Url::parse(production_site_url)
                .ok()?
                .origin()
                .ascii_serialization();
            (origin != production_origin).then_some(origin)
        }
        "production" => allowed_origins
            .split(',')
            .map(str::trim)
            .any(|allowed| allowed == origin)
            .then_some(origin),
        "local" if local_http => Some(origin),
        _ => None,
    }
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
pub(crate) fn scoped_cookie_path(
    app_environment: &str,
    preview_prefix: &str,
    cookie_suffix: &str,
) -> String {
    if app_environment == "preview"
        && normalize_preview_path(preview_prefix, preview_prefix) == Some("/")
        && cookie_suffix.starts_with('/')
    {
        format!("{preview_prefix}{cookie_suffix}")
    } else {
        cookie_suffix.to_owned()
    }
}

#[cfg(any(target_arch = "wasm32", test, feature = "worker-coverage"))]
fn origin_matches(origin: &str, allowed: &str) -> bool {
    if origin == allowed {
        return true;
    }

    let Some(host_pattern) = allowed.strip_prefix("https://") else {
        return false;
    };
    let Some((prefix, suffix)) = host_pattern.split_once('*') else {
        return false;
    };
    if suffix.contains('*') || suffix.is_empty() {
        return false;
    }

    let Some(host) = origin.strip_prefix("https://") else {
        return false;
    };
    if !host.starts_with(prefix) || !host.ends_with(suffix) {
        return false;
    }

    let wildcard_label = &host[prefix.len()..host.len() - suffix.len()];
    !wildcard_label.is_empty()
        && !wildcard_label.contains('.')
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'))
}

fn decode_cursor(cursor: &str) -> Option<usize> {
    let decoded = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    let decoded = std::str::from_utf8(&decoded).ok()?;
    let index = decoded.strip_prefix("v1:")?.parse::<usize>().ok()?;
    (index > 0).then_some(index)
}

#[derive(async_graphql::SimpleObject)]
pub struct BackendModule {
    name: &'static str,
    state: &'static str,
}

#[derive(async_graphql::SimpleObject)]
pub struct BackendModulesPage {
    nodes: Vec<BackendModule>,
    page_info: PageInfo,
}

#[derive(async_graphql::SimpleObject)]
pub struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(async_graphql::SimpleObject)]
pub struct BackendCapabilities {
    api: &'static str,
    persistence: &'static str,
    object_storage: &'static str,
}

pub struct MutationRoot;

#[Object]
impl MutationRoot {
    async fn social_preferences(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: Option<async_graphql::Json<serde_json::Value>>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "preferences",
            serde_json::json!({"input": input.map(|value| value.0)}),
        )
        .await
    }

    async fn social_notification_preferences(
        &self,
        ctx: &async_graphql::Context<'_>,
        scope: String,
        input: Option<async_graphql::Json<serde_json::Value>>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "notificationPreferences",
            serde_json::json!({"scope": scope, "patch": input.map(|value| value.0)}),
        )
        .await
    }

    async fn social_repository(
        &self,
        ctx: &async_graphql::Context<'_>,
        method: String,
        input: async_graphql::Json<serde_json::Value>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "repository",
            serde_json::json!({"method": method, "input": input.0}),
        )
        .await
    }

    async fn social_graph(
        &self,
        ctx: &async_graphql::Context<'_>,
        method: String,
        input: async_graphql::Json<serde_json::Value>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "graph",
            serde_json::json!({"method": method, "input": input.0}),
        )
        .await
    }

    async fn social_chat(
        &self,
        ctx: &async_graphql::Context<'_>,
        method: String,
        input: async_graphql::Json<serde_json::Value>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "chat",
            serde_json::json!({"method": method, "input": input.0}),
        )
        .await
    }
    async fn update_social_profile(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: social_graphql::UpdateSocialProfileInput,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        let input = serde_json::to_value(input)
            .map_err(|_| async_graphql::Error::new("Entrada inválida"))?;
        social_graphql::operation(ctx, "updateProfile", input).await
    }

    async fn report_social_post(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
        reason: String,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "reportPost",
            serde_json::json!({"id": id, "reason": reason}),
        )
        .await
    }

    async fn mark_social_notifications_read(
        &self,
        ctx: &async_graphql::Context<'_>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(ctx, "readNotifications", serde_json::json!({})).await
    }

    async fn delete_social_post(
        &self,
        ctx: &async_graphql::Context<'_>,
        id: String,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(ctx, "deletePost", serde_json::json!({"id": id})).await
    }

    async fn create_social_post(
        &self,
        ctx: &async_graphql::Context<'_>,
        input: social_graphql::CreateSocialPostInput,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        let value = serde_json::to_value(input)
            .map_err(|_| async_graphql::Error::new("Entrada inválida"))?;
        social_graphql::operation(ctx, "createPost", value).await
    }

    async fn create_social_comment(
        &self,
        ctx: &async_graphql::Context<'_>,
        post_id: String,
        body_markdown: String,
        parent_comment_id: Option<String>,
        quote_post_id: Option<String>,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "createComment",
            serde_json::json!({"id": post_id, "bodyMarkdown": body_markdown, "parentCommentId": parent_comment_id, "quotePostId": quote_post_id}),
        )
        .await
    }

    async fn set_social_interaction(
        &self,
        ctx: &async_graphql::Context<'_>,
        post_id: String,
        kind: String,
        enabled: bool,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "interaction",
            serde_json::json!({"id": post_id, "kind": kind, "enabled": enabled}),
        )
        .await
    }

    async fn set_social_relationship(
        &self,
        ctx: &async_graphql::Context<'_>,
        account_id: String,
        kind: String,
        enabled: bool,
    ) -> async_graphql::Result<async_graphql::Json<serde_json::Value>> {
        social_graphql::operation(
            ctx,
            "relationship",
            serde_json::json!({"id": account_id, "kind": kind, "enabled": enabled}),
        )
        .await
    }

    async fn echo(&self, value: String) -> async_graphql::Result<String> {
        if value.len() > 256 {
            return Err(async_graphql::Error::new("valor acima do limite permitido"));
        }
        Ok(value)
    }
}

#[derive(Serialize)]
pub struct LocalBindingProbe {
    d1_migration: bool,
    r2_round_trip: bool,
    relay_binding: bool,
}

pub fn build_schema() -> ApiSchema {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .limit_depth(8)
        .limit_complexity(100)
        .finish()
}

#[cfg(any(target_arch = "wasm32", feature = "worker-coverage"))]
async fn verify_local_bindings(env: &worker::Env) -> Result<LocalBindingProbe, &'static str> {
    use worker::D1Type;

    let mode = env
        .var("APP_ENV")
        .map(|value| value.to_string())
        .unwrap_or_default();
    if mode != "local" {
        return Err("operação disponível somente no ambiente local");
    }

    let database = env.d1("DB").map_err(|_| "D1 indisponível")?;
    let migration_name = D1Type::Text("operation_records");
    let query = database
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1")
        .bind_refs([&migration_name])
        .map_err(|_| "verificação D1 falhou")?;
    let d1_migration = query
        .first::<String>(Some("name"))
        .await
        .map_err(|_| "verificação D1 falhou")?
        .is_some();
    if !d1_migration {
        return Err("migração D1 não aplicada");
    }

    let bucket = env.bucket("OBJECTS").map_err(|_| "R2 indisponível")?;
    let key = format!("local-probes/{}", uuid::Uuid::new_v4());
    let payload = b"local binding probe".to_vec();
    bucket
        .put(&key, worker::Data::Bytes(payload.clone()))
        .execute()
        .await
        .map_err(|_| "gravação R2 falhou")?;

    let object = bucket
        .get(&key)
        .execute()
        .await
        .map_err(|_| "leitura R2 falhou")?
        .ok_or("objeto R2 não encontrado")?;
    let stored = object
        .body()
        .ok_or("objeto R2 sem conteúdo")?
        .bytes()
        .await
        .map_err(|_| "leitura R2 falhou")?;
    bucket.delete(&key).await.map_err(|_| "limpeza R2 falhou")?;
    if stored != payload {
        return Err("verificação R2 falhou");
    }

    let relay = env
        .durable_object("ATPROTO_RELAY")
        .map_err(|_| "binding do relay indisponível")?
        .get_by_name("local-probe")
        .map_err(|_| "objeto do relay indisponível")?;
    let probe = relay
        .fetch_with_request(
            worker::Request::new("https://relay.internal/probe", worker::Method::Get)
                .map_err(|_| "requisição do relay falhou")?,
        )
        .await
        .map_err(|_| "verificação do relay falhou")?;
    if probe.status_code() != 200 {
        return Err("verificação do relay falhou");
    }
    Ok(LocalBindingProbe {
        d1_migration,
        r2_round_trip: true,
        relay_binding: true,
    })
}

#[cfg(test)]
mod tests {
    use super::{build_schema, origin_is_allowed, scoped_cookie_path, validate_site_return_origin};
    use async_graphql::Request;

    #[test]
    fn origin_pattern_rejects_non_https_and_non_wildcard_mismatches() {
        assert!(!super::origin_matches(
            "https://other.example",
            "http://example"
        ));
        assert!(!super::origin_matches(
            "https://other.example",
            "https://example.com"
        ));
        assert!(!super::origin_matches(
            "http://app.example.com",
            "https://*.example.com"
        ));
    }

    #[tokio::test]
    async fn pagination_rejects_well_formed_cursors_past_the_last_module() {
        let cursor = super::encode_cursor(8);
        let response = build_schema()
            .execute(Request::new(format!(
                "{{ backendModules(after: \"{cursor}\") {{ nodes {{ name }} }} }}"
            )))
            .await;
        assert_eq!(response.errors.len(), 1);
        assert_eq!(
            response.errors[0]
                .extensions
                .as_ref()
                .unwrap()
                .get("code")
                .unwrap()
                .to_string(),
            "\"INVALID_PAGINATION\""
        );
    }

    #[test]
    fn preview_return_origin_accepts_allowed_vercel_preview_only() {
        let allowlist = "https://www.baudeberries.com,https://bau-de-berries-*-brunos-projects-3974b54d.vercel.app,https://bau-de-berries-social-*-brunos-projects-3974b54d.vercel.app";
        assert_eq!(
            validate_site_return_origin(
                "https://bau-de-berries-git-feat-social-i-c1f5ff-brunos-projects-3974b54d.vercel.app",
                allowlist,
                "preview",
                "https://www.baudeberries.com",
            ),
            Some("https://bau-de-berries-git-feat-social-i-c1f5ff-brunos-projects-3974b54d.vercel.app".to_owned())
        );
        assert_eq!(
            validate_site_return_origin(
                "https://bau-de-berries-social-git-feat-social-app-extraction-brunos-projects-3974b54d.vercel.app",
                allowlist,
                "preview",
                "https://www.baudeberries.com",
            ),
            Some("https://bau-de-berries-social-git-feat-social-app-extraction-brunos-projects-3974b54d.vercel.app".to_owned())
        );
        assert_eq!(
            validate_site_return_origin(
                "https://www.baudeberries.com",
                allowlist,
                "preview",
                "https://www.baudeberries.com",
            ),
            None
        );
        assert_eq!(
            validate_site_return_origin(
                "https://evil.example",
                allowlist,
                "preview",
                "https://www.baudeberries.com",
            ),
            None
        );
        assert_eq!(
            validate_site_return_origin(
                "https://bau-de-berries-social-git-feature-evil.vercel.app",
                allowlist,
                "preview",
                "https://www.baudeberries.com",
            ),
            None
        );
    }

    #[test]
    fn site_return_origin_rejects_paths_credentials_and_query_strings() {
        let allowlist = "https://www.baudeberries.com,https://*.vercel.app";
        for unsafe_origin in [
            "https://www.baudeberries.com.evil.example",
            "https://www.baudeberries.com/path",
            "https://user@www.baudeberries.com",
            "https://www.baudeberries.com?next=https://evil.example",
            "http://www.baudeberries.com",
        ] {
            assert_eq!(
                validate_site_return_origin(
                    unsafe_origin,
                    allowlist,
                    "production",
                    "https://www.baudeberries.com",
                ),
                None,
                "unsafe return origin accepted: {unsafe_origin}"
            );
        }
    }

    #[test]
    fn preview_auth_cookies_are_scoped_to_their_pr_path() {
        assert_eq!(scoped_cookie_path("preview", "/pr-35", "/"), "/pr-35/");
        assert_eq!(
            scoped_cookie_path("preview", "/pr-35", "/auth/"),
            "/pr-35/auth/"
        );
        assert_eq!(scoped_cookie_path("production", "", "/"), "/");
        assert_eq!(scoped_cookie_path("preview", "invalid", "/"), "/");
    }

    #[test]
    fn cors_allows_only_the_configured_vercel_project_subdomains() {
        let allowlist = "https://www.baudeberries.com,https://bau-de-berries-*-brunos-projects-3974b54d.vercel.app";
        assert!(origin_is_allowed(
            Some("https://www.baudeberries.com"),
            allowlist
        ));
        assert!(origin_is_allowed(
            Some("https://bau-de-berries-git-feat-social-brunos-projects-3974b54d.vercel.app"),
            allowlist
        ));
        assert!(!origin_is_allowed(
            Some("https://bau-de-berries-git-feat-social.vercel.app"),
            allowlist
        ));
        assert!(!origin_is_allowed(
            Some("https://bau-de-berries-git-feat-social.vercel.app"),
            allowlist
        ));
        assert!(origin_is_allowed(
            Some("https://bau-de-berries-git-feat-social-brunos-projects-3974b54d.vercel.app"),
            "https://*.vercel.app"
        ));
        assert!(!origin_is_allowed(
            Some("https://nested.bau-de-berries.vercel.app"),
            "https://*.vercel.app"
        ));
        assert!(!origin_is_allowed(
            Some(
                "https://bau-de-berries-git-feat-social-brunos-projects-3974b54d.vercel.app.evil.test"
            ),
            allowlist
        ));
        assert!(origin_is_allowed(None, allowlist));
    }

    #[tokio::test]
    async fn graph_ql_sample_query_and_mutation_are_executable() {
        let schema = build_schema();
        let query = schema.execute(Request::new("{ foundationStatus }")).await;
        assert!(query.errors.is_empty());
        assert_eq!(
            query.data.to_string(),
            "{foundationStatus: \"Baú de Berries API\"}"
        );

        let mutation = schema
            .execute(Request::new("mutation { echo(value: \"teste\") }"))
            .await;
        assert!(mutation.errors.is_empty());
        assert_eq!(mutation.data.to_string(), "{echo: \"teste\"}");
    }

    #[tokio::test]
    async fn backend_modules_use_stable_cursors_and_enforce_bounds() {
        let schema = build_schema();
        let first = schema.execute(Request::new("{ backendModules(first: 2) { nodes { name state } pageInfo { hasNextPage endCursor } } }")).await;
        assert!(first.errors.is_empty());
        let json = first.data.into_json().unwrap();
        let cursor = json["backendModules"]["pageInfo"]["endCursor"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(json["backendModules"]["nodes"][0]["name"], "identity");
        assert_eq!(json["backendModules"]["pageInfo"]["hasNextPage"], true);
        let next = schema.execute(Request::new(format!("{{ backendModules(first: 2, after: \"{cursor}\") {{ nodes {{ name }} pageInfo {{ hasNextPage }} }} }}"))).await;
        assert!(next.errors.is_empty());
        assert!(next.data.to_string().contains("catalog"));

        let invalid = schema
            .execute(Request::new(
                "{ backendModules(first: 0) { nodes { name } } }",
            ))
            .await;
        assert_eq!(
            invalid.errors[0]
                .extensions
                .as_ref()
                .unwrap()
                .get("code")
                .map(ToString::to_string)
                .as_deref(),
            Some("\"INVALID_PAGINATION\"")
        );
        let invalid_cursor = schema
            .execute(Request::new(
                "{ backendModules(after: \"invalid\") { nodes { name } } }",
            ))
            .await;
        assert_eq!(
            invalid_cursor.errors[0]
                .extensions
                .as_ref()
                .unwrap()
                .get("code")
                .map(ToString::to_string)
                .as_deref(),
            Some("\"INVALID_PAGINATION\"")
        );
    }

    #[tokio::test]
    async fn mutation_rejects_values_over_the_contract_limit() {
        let schema = build_schema();
        let value = "x".repeat(257);
        let query = format!("mutation {{ echo(value: {value:?}) }}");
        let response = schema.execute(Request::new(query)).await;
        assert_eq!(response.errors.len(), 1);
        assert_eq!(
            response.errors[0].message,
            "valor acima do limite permitido"
        );
    }

    #[tokio::test]
    async fn query_complexity_is_limited_at_the_configured_ceiling() {
        let schema = build_schema();
        let selections = (0..101)
            .map(|index| format!("field{index}: foundationStatus"))
            .collect::<Vec<_>>()
            .join("\n");
        let response = schema
            .execute(Request::new(format!("{{ {selections} }}")))
            .await;
        assert_eq!(response.errors.len(), 1);
        assert!(
            response.errors[0]
                .message
                .to_ascii_lowercase()
                .contains("complex")
        );
    }

    #[test]
    fn schema_matches_the_checked_in_frontend_contract() {
        let normalize = |schema: &str| {
            schema
                .chars()
                .filter(|c| !c.is_whitespace() && *c != ',')
                .collect::<String>()
        };
        assert_eq!(
            normalize(&build_schema().sdl()),
            normalize(include_str!("../../../schema.graphql"))
        );
    }
}

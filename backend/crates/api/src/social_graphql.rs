//! Contratos GraphQL da rede social do Baú.
use async_graphql::{Context, Error, Json, Result, SimpleObject};
use serde::Deserialize;
use serde_json::Value;

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialPostView {
    pub id: String,
    pub author_account_id: Option<String>,
    pub author_handle: Option<String>,
    pub title: String,
    pub body_markdown: String,
    pub author_display_name: String,
    pub author_avatar_url: Option<String>,
    pub project_url: Option<String>,
    pub quote_post_id: Option<String>,
    pub quote_post_title: Option<String>,
    pub quote_post_body_markdown: Option<String>,
    pub quote_post_author_account_id: Option<String>,
    pub quote_post_author_display_name: Option<String>,
    pub quote_post_author_avatar_url: Option<String>,
    pub published_at: String,
    pub reaction_count: i64,
    pub reply_count: i64,
    pub repost_count: i64,
    pub viewer_reaction: Option<String>,
    pub viewer_has_bookmarked: bool,
    pub viewer_has_reposted: bool,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialPageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialPostPage {
    pub nodes: Vec<SocialPostView>,
    pub page_info: SocialPageInfo,
}

#[derive(Clone, Default)]
pub struct RequestIdentity {
    pub origin: Option<String>,
    pub cookie: Option<String>,
    pub csrf: Option<String>,
    pub connecting_ip: Option<String>,
}

pub async fn operation(ctx: &Context<'_>, name: &str, input: Value) -> Result<Json<Value>> {
    #[cfg(target_arch = "wasm32")]
    {
        let env = ctx.data::<worker::Env>()?.clone();
        let identity = ctx.data::<RequestIdentity>()?.clone();
        let name = name.to_owned();
        let (sender, receiver) = futures_channel::oneshot::channel();
        // Workers' JavaScript futures run on the single-threaded JS event loop.
        wasm_bindgen_futures::spawn_local(async move {
            let result = crate::worker_entry::social_graphql_transport::execute(
                &env, &identity, &name, input,
            )
            .await;
            let _ = sender.send(result);
        });
        receiver
            .await
            .map_err(|_| Error::new("Operação interrompida"))?
            .map(Json)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (ctx, name, input);
        Err(Error::new("Operação disponível no Worker"))
    }
}

pub async fn posts(ctx: &Context<'_>, input: Value) -> Result<SocialPostPage> {
    let value = operation(ctx, "posts", input).await?.0;
    serde_json::from_value(value).map_err(|_| Error::new("Resposta social inválida"))
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialPersonView {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub followed_by_viewer: bool,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialProfileView {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub pronouns: String,
    pub bio: String,
    pub location: String,
    pub website_url: Option<String>,
    pub post_count: i64,
    pub follower_count: i64,
    pub following_count: i64,
    pub followed_by_viewer: bool,
    pub muted_by_viewer: bool,
    pub blocked_by_viewer: bool,
    pub blocked_by_target: bool,
    pub links: Vec<SocialProfileLink>,
}

#[derive(SimpleObject, serde::Serialize, Deserialize, Clone)]
pub struct SocialProfileLink {
    pub url: String,
    pub title: Option<String>,
}

#[derive(async_graphql::InputObject, serde::Serialize, serde::Deserialize)]
pub struct SocialProfileLinkInput {
    pub url: String,
    pub title: Option<String>,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialProfilePage {
    pub profile: SocialProfileView,
    pub posts: SocialPostPage,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialSearchPage {
    pub posts: SocialPostPage,
    pub people: Vec<SocialPersonView>,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialPeoplePage {
    pub nodes: Vec<SocialPersonView>,
    pub page_info: SocialPageInfo,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialCommentView {
    pub id: String,
    pub post_id: String,
    pub author_account_id: String,
    pub author_handle: String,
    pub parent_comment_id: Option<String>,
    pub quote_post_id: Option<String>,
    pub quote_post_title: Option<String>,
    pub quote_post_body_markdown: Option<String>,
    pub quote_post_author_account_id: Option<String>,
    pub quote_post_author_display_name: Option<String>,
    pub quote_post_author_avatar_url: Option<String>,
    pub body_markdown: String,
    pub author_display_name: String,
    pub author_avatar_url: Option<String>,
    pub created_at: String,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialNotificationView {
    pub id: String,
    pub kind: String,
    pub created_at: String,
    pub read_at: Option<String>,
    pub actor: Option<SocialPersonView>,
    pub post_id: Option<String>,
    pub comment_id: Option<String>,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialNotificationPage {
    pub nodes: Vec<SocialNotificationView>,
    pub unread_count: i64,
    pub page_info: SocialPageInfo,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub active: bool,
    pub roles: Vec<String>,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSessionView {
    pub account: Option<AccountView>,
    pub csrf_token: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
}

pub async fn typed<T: serde::de::DeserializeOwned>(
    ctx: &Context<'_>,
    name: &str,
    input: Value,
) -> Result<T> {
    let value = operation(ctx, name, input).await?.0;
    serde_json::from_value(value).map_err(|_| Error::new("Resposta social inválida"))
}

#[derive(async_graphql::InputObject, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSocialPostInput {
    pub title: String,
    pub body_markdown: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote_post_id: Option<String>,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialSitemapEntry {
    pub id: String,
    pub published_at: String,
}

#[derive(SimpleObject, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialSitemapPage {
    pub total: i64,
    pub entries: Vec<SocialSitemapEntry>,
}

#[derive(async_graphql::InputObject, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSocialProfileInput {
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub links: Option<Vec<SocialProfileLinkInput>>,
}

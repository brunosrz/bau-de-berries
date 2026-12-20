use crate::account_auth::{hash_password, normalize_email, verify_password};
use crate::atproto_crypto::{derive_repository_signing_key, repository_public_key_multibase};
use crate::authorization::{
    self, AccountAttributes, Action as AuthorizationAction, MediaAttributes, Permission,
    PostAttributes, SiteRole, SubjectAttributes,
};
use crate::origin_is_allowed;
#[cfg(target_arch = "wasm32")]
#[path = "social_graphql_transport.rs"]
pub(crate) mod social_graphql_transport;
use crate::{
    confirmation_email_html, is_valid_oauth_return_path, resend_confirmation_payload,
    resend_request_succeeded, validate_site_return_origin,
};
use async_graphql::Request as GraphqlRequest;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use worker::{Context, Env, Method, Request, Response, Result};
#[path = "age_assurance.rs"]
mod age_assurance;
#[path = "chat_moderation.rs"]
mod chat_moderation;
#[path = "external_records.rs"]
mod external_records;
#[cfg(target_arch = "wasm32")]
#[path = "social_discovery.rs"]
mod social_discovery;
#[path = "social_link_preview.rs"]
mod social_link_preview;
#[path = "tagged_suggestions.rs"]
mod tagged_suggestions;

const GRAPHQL_PATH: &str = "/graphql";
const SOCIAL_POSTS_PATH: &str = "/social/posts";
const SOCIAL_MEDIA_PATH: &str = "/social/media";
const AUTH_SESSION_PATH: &str = "/auth/session";
const LOCAL_TEST_SESSION_PATH: &str = "/__local/test-session";
// Shared account session used by the site, social app, store, and mobile app.
// Keep the historical cookie name so existing sessions remain valid.
const AUTH_COOKIE: &str = "forum_session";
const SESSION_SECONDS: usize = 2_592_000;
const MAX_SOCIAL_WRITE_BYTES: usize = 16 * 1024;
const MAX_SOCIAL_MEDIA_BYTES: usize = 5 * 1024 * 1024;
const MAX_SOCIAL_VIDEO_BYTES: usize = 50 * 1024 * 1024;
const LOCAL_BINDINGS_PATH: &str = "/__local/bindings";
const LOCAL_OPERATIONS_PATH: &str = "/__local/operations";
const MAX_GRAPHQL_BODY_BYTES: usize = 64 * 1024;
const CURRENT_TERMS_VERSION: &str = "2026-12-08";

#[path = "account_deletion.rs"]
mod account_deletion;
#[path = "account_email_challenges.rs"]
mod account_email_challenges;
#[path = "account_invites.rs"]
mod account_invites;
#[path = "account_lifecycle.rs"]
mod account_lifecycle;
#[path = "admin_account_deletion.rs"]
mod admin_account_deletion;
#[path = "admin_accounts.rs"]
mod admin_accounts;
#[path = "admin_credentials.rs"]
mod admin_credentials;
#[path = "admin_email.rs"]
mod admin_email;
#[path = "admin_handle.rs"]
mod admin_handle;
#[path = "atproto_blobs.rs"]
mod atproto_blobs;
#[path = "atproto_federation.rs"]
pub(crate) mod atproto_federation;
#[path = "atproto_lexicons.rs"]
mod atproto_lexicons;
#[path = "atproto_migration.rs"]
mod atproto_migration;
#[path = "atproto_missing_blobs.rs"]
mod atproto_missing_blobs;
#[path = "atproto_oauth_worker.rs"]
mod atproto_oauth_worker;
#[path = "atproto_records_worker.rs"]
mod atproto_records_worker;
#[path = "atproto_space_archive.rs"]
mod atproto_space_archive;
#[path = "atproto_space_records.rs"]
mod atproto_space_records;
#[path = "atproto_space_sync.rs"]
mod atproto_space_sync;
#[path = "atproto_spaces.rs"]
mod atproto_spaces;
#[path = "contact_discovery.rs"]
mod contact_discovery;
#[path = "feed_interactions.rs"]
mod feed_interactions;
#[path = "moderation_labelers.rs"]
mod moderation_labelers;
#[path = "moderation_labels.rs"]
mod moderation_labels;
#[path = "moderation_reports.rs"]
mod moderation_reports;
#[path = "moderation_subjects.rs"]
mod moderation_subjects;
#[path = "ozone_account_views.rs"]
mod ozone_account_views;
#[path = "ozone_appeal.rs"]
mod ozone_appeal;
#[path = "ozone_communication.rs"]
mod ozone_communication;
#[path = "ozone_events.rs"]
mod ozone_events;
#[path = "ozone_hosting.rs"]
mod ozone_hosting;
#[path = "ozone_inbox.rs"]
mod ozone_inbox;
#[path = "ozone_inbox_push.rs"]
mod ozone_inbox_push;
#[path = "ozone_inbox_views.rs"]
mod ozone_inbox_views;
#[path = "ozone_moderator_activity.rs"]
mod ozone_moderator_activity;
#[path = "ozone_queues.rs"]
mod ozone_queues;
#[path = "ozone_report_activity.rs"]
mod ozone_report_activity;
#[path = "ozone_report_stats.rs"]
mod ozone_report_stats;
#[path = "ozone_reports.rs"]
mod ozone_reports;
#[path = "ozone_safelink.rs"]
mod ozone_safelink;
#[path = "ozone_scheduled.rs"]
mod ozone_scheduled;
#[path = "ozone_server.rs"]
mod ozone_server;
#[path = "ozone_sets.rs"]
mod ozone_sets;
#[path = "ozone_settings.rs"]
mod ozone_settings;
#[path = "ozone_signatures.rs"]
mod ozone_signatures;
#[path = "ozone_subjects.rs"]
mod ozone_subjects;
#[path = "ozone_team.rs"]
mod ozone_team;
#[path = "ozone_verifications.rs"]
mod ozone_verifications;
#[path = "password_reset.rs"]
mod password_reset;
#[path = "pds_signup.rs"]
mod pds_signup;
#[path = "plc_provisioning.rs"]
mod plc_provisioning;
#[path = "push_notifications.rs"]
mod push_notifications;
#[path = "reserved_handles.rs"]
mod reserved_handles;
#[path = "social_chat.rs"]
mod social_chat;
#[path = "social_drafts.rs"]
mod social_drafts;
#[path = "social_feeds.rs"]
mod social_feeds;
#[path = "social_handles.rs"]
mod social_handles;
#[path = "social_lists.rs"]
mod social_lists;
#[path = "social_notifications.rs"]
mod social_notifications;
#[path = "social_suggestions.rs"]
mod social_suggestions;
#[path = "social_topic_search.rs"]
mod social_topic_search;
#[path = "social_trends.rs"]
mod social_trends;
#[path = "social_video.rs"]
mod social_video;
#[path = "social_views.rs"]
mod social_views;
#[path = "store.rs"]
mod store;

#[derive(Serialize)]
struct LocalOperationsProbe {
    passed: bool,
}

#[derive(Serialize)]
struct PublicError {
    error: &'static str,
}

#[derive(Deserialize)]
struct SocialQuery {
    first: Option<i32>,
    author: Option<String>,
    after: Option<String>,
    q: Option<String>,
    feed: Option<String>,
    topic: Option<String>,
    post_type: Option<String>,
    filter: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
struct SocialPostRecord {
    id: String,
    author_account_id: Option<String>,
    author_handle: Option<String>,
    title: String,
    body_markdown: String,
    author_display_name: String,
    author_avatar_url: Option<String>,
    project_url: Option<String>,
    published_at: String,
    quote_post_id: Option<String>,
    quote_post_title: Option<String>,
    quote_post_body_markdown: Option<String>,
    quote_post_author_account_id: Option<String>,
    quote_post_author_display_name: Option<String>,
    quote_post_author_avatar_url: Option<String>,
    reaction_count: i64,
    reply_count: i64,
    repost_count: i64,
    viewer_reaction: Option<String>,
    #[serde(serialize_with = "serialize_social_flag")]
    viewer_has_bookmarked: i64,
    #[serde(serialize_with = "serialize_social_flag")]
    viewer_has_reposted: i64,
}

fn serialize_social_flag<S>(value: &i64, serializer: S) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_bool(*value > 0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialPostsPage {
    nodes: Vec<SocialPostRecord>,
    page_info: SocialPageInfo,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialNotificationPageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Serialize)]
struct SocialPageError {
    error: &'static str,
    code: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialProfileRecord {
    id: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    banner_url: Option<String>,
    pronouns: String,
    bio: String,
    location: String,
    website_url: Option<String>,
    post_count: i64,
    follower_count: i64,
    following_count: i64,
    followed_by_viewer: bool,
    muted_by_viewer: bool,
    blocked_by_viewer: bool,
    blocked_by_target: bool,
    links: Vec<crate::social_graphql::SocialProfileLink>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialProfileResponse {
    profile: SocialProfileRecord,
    posts: SocialPostsPage,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialAccountRecord {
    id: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    followed_by_viewer: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialSearchResponse {
    posts: SocialPostsPage,
    people: Vec<SocialAccountRecord>,
}

#[derive(Deserialize)]
struct SocialReactionInput {
    reaction: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialNotificationRecord {
    id: String,
    kind: String,
    created_at: String,
    read_at: Option<String>,
    actor: Option<SocialAccountRecord>,
    post_id: Option<String>,
    comment_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialNotificationsResponse {
    nodes: Vec<SocialNotificationRecord>,
    unread_count: i64,
    page_info: SocialNotificationPageInfo,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialPageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
struct SocialNotificationReadInput {
    read: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialNotificationPreferencesInput {
    follows_enabled: bool,
    comments_enabled: bool,
    reactions_enabled: bool,
    reposts_enabled: bool,
    mentions_enabled: bool,
}

#[derive(Deserialize)]
struct SocialNotificationPreferencesRow {
    follows_enabled: i64,
    comments_enabled: i64,
    reactions_enabled: i64,
    reposts_enabled: i64,
    mentions_enabled: i64,
}

impl From<SocialNotificationPreferencesRow> for SocialNotificationPreferencesInput {
    fn from(row: SocialNotificationPreferencesRow) -> Self {
        Self {
            follows_enabled: row.follows_enabled > 0,
            comments_enabled: row.comments_enabled > 0,
            reactions_enabled: row.reactions_enabled > 0,
            reposts_enabled: row.reposts_enabled > 0,
            mentions_enabled: row.mentions_enabled > 0,
        }
    }
}

#[derive(Deserialize)]
struct LocalSessionInput {
    account: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EmailLoginInput {
    email: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateAccountProfileInput {
    display_name: String,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    bio: Option<String>,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    website_url: Option<String>,
    #[serde(default)]
    avatar_url: Option<String>,
    #[serde(default)]
    banner_url: Option<String>,
    #[serde(default)]
    pronouns: Option<String>,
    #[serde(default)]
    links: Option<Vec<crate::social_graphql::SocialProfileLinkInput>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EmailRegisterInput {
    email: String,
    password: String,
    display_name: String,
    confirmation_subject: String,
    confirmation_body: String,
    #[serde(default)]
    terms_accepted: bool,
    #[serde(default)]
    terms_version: String,
    #[serde(rename = "ageConfirmed")]
    age_confirmed: bool,
    #[serde(default)]
    mobile: bool,
    #[serde(default)]
    mobile_app: Option<String>,
    #[serde(default)]
    return_to: Option<String>,
}

#[derive(Deserialize)]
struct AtprotoCreateAppPasswordInput {
    name: String,
    privileged: Option<bool>,
}

#[derive(Deserialize)]
struct AtprotoRevokeAppPasswordInput {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtprotoCreateSessionInput {
    identifier: String,
    password: String,
    auth_factor_token: Option<String>,
    allow_takendown: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtprotoActorPreferencesInput {
    preferences: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AtprotoNotificationSeenInput {
    seen_at: String,
}

#[derive(Deserialize)]
struct AtprotoNotificationPriorityInput {
    priority: bool,
}

#[derive(Deserialize)]
struct AtprotoNotificationCountQuery {
    #[serde(rename = "seenAt")]
    seen_at: Option<String>,
    #[allow(dead_code)]
    priority: Option<bool>,
}

#[derive(Deserialize)]
struct AtprotoGraphQuery {
    actor: String,
    limit: Option<i32>,
    cursor: Option<String>,
    sort: Option<String>,
}

#[derive(Deserialize)]
struct AtprotoKnownFollowersQuery {
    actor: String,
    limit: Option<i32>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
struct AtprotoIdentityQuery {
    identifier: Option<String>,
    did: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct AtprotoActorQuery {
    actor: String,
}

fn deserialize_optional_bool<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<bool>, D::Error> {
    let value = Option::<String>::deserialize(d)?;
    value
        .map(|v| match v.as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(serde::de::Error::custom("invalid boolean")),
        })
        .transpose()
}

#[derive(Deserialize)]
struct AtprotoActorSearchQuery {
    #[serde(default, deserialize_with = "deserialize_optional_bool")]
    typeahead: Option<bool>,
    q: Option<String>,
    term: Option<String>,
    limit: Option<i32>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
struct AtprotoSuggestionsQuery {
    limit: Option<i32>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
struct AtprotoRelationshipListQuery {
    limit: Option<i32>,
    cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AtprotoAppPasswordRecord {
    name: String,
    created_at: String,
    privileged: bool,
}

#[derive(Deserialize)]
struct AtprotoAppPasswordRow {
    name: String,
    created_at: String,
    privileged: i64,
}

#[derive(Deserialize)]
struct AtprotoAccountRow {
    id: String,
    atproto_did: String,
    handle: String,
    email: Option<String>,
    email_verified_at: Option<String>,
    password_hash: Option<String>,
    status: String,
}

#[derive(Deserialize)]
struct AtprotoDidDocumentAccount {
    atproto_did: String,
    handle: String,
}

#[derive(Deserialize)]
struct AtprotoGraphSubjectRow {
    atproto_did: String,
    handle: String,
}

#[derive(Deserialize)]
struct AtprotoGraphAccountRow {
    id: String,
    atproto_did: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    bio: String,
    created_at: String,
    relationship_created_at: String,
}

#[derive(Deserialize, Serialize)]
struct AtprotoGraphCursor {
    rank: i64,
    created_at: String,
    account_id: String,
}

#[derive(Deserialize, Serialize)]
struct AtprotoActorSearchCursor {
    match_rank: i64,
    handle: String,
    account_id: String,
}

#[derive(Deserialize)]
struct AtprotoProfileRow {
    id: String,
    atproto_did: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    bio: String,
    website_url: Option<String>,
    created_at: String,
    posts_count: i64,
    follows_count: i64,
    followers_count: i64,
}

#[derive(Deserialize)]
struct AtprotoSessionRecord {
    id: String,
    account_id: String,
    atproto_did: String,
    handle: String,
    email: Option<String>,
    email_verified_at: Option<String>,
    status: String,
    app_password_id: Option<String>,
    privileged: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AtprotoSessionResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    access_jwt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refresh_jwt: Option<String>,
    did: String,
    did_doc: serde_json::Value,
    handle: String,
    email: Option<String>,
    email_confirmed: bool,
    email_auth_factor: bool,
    active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
}

#[derive(Deserialize)]
struct EmailVerifyQuery {
    token: Option<String>,
    #[serde(rename = "returnTo")]
    return_to: Option<String>,
}

#[derive(Deserialize)]
struct MobileAuthExchangeInput {
    code: String,
}

#[derive(Deserialize)]
struct EmailVerificationRecord {
    email: String,
    return_origin: String,
    client_type: String,
    mobile_app: Option<String>,
}

#[derive(Deserialize)]
struct VerifiedEmailAccountRecord {
    id: String,
    status: String,
}

#[derive(Deserialize)]
struct EmailCredentialRecord {
    id: String,
    display_name: String,
    avatar_url: Option<String>,
    password_hash: Option<String>,
    email_verified_at: Option<String>,
    status: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionResponse {
    account: Option<SessionAccount>,
    csrf_token: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionAccount {
    pub(super) id: String,
    pub(super) display_name: String,
    pub(super) avatar_url: Option<String>,
    pub(super) active: bool,
    pub(super) roles: Vec<SiteRole>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SiteAccountRecord {
    id: String,
    email: Option<String>,
    display_name: String,
    roles: Vec<SiteRole>,
}

pub(super) struct AuthenticatedUser {
    pub(super) account: SessionAccount,
    pub(super) csrf_token: String,
    pub(super) active: bool,
    pub(super) permissions: HashSet<Permission>,
}

fn authorization_subject(user: &AuthenticatedUser) -> SubjectAttributes {
    SubjectAttributes {
        account_id: user.account.id.clone(),
        active: user.active,
        roles: user.account.roles.iter().copied().collect(),
        permissions: user.permissions.clone(),
    }
}

fn authorize_user(
    user: &AuthenticatedUser,
    action: AuthorizationAction,
    post: Option<PostAttributes<'_>>,
    account: Option<AccountAttributes<'_>>,
) -> bool {
    authorization::authorize(&authorization_subject(user), action, post, account).allowed
}

async fn account_roles_and_permissions(
    database: &worker::D1Database,
    account_id: &str,
) -> Result<(Vec<SiteRole>, HashSet<Permission>)> {
    let account = worker::D1Type::Text(account_id);
    let rows = database
        .prepare("SELECT role_key FROM site_account_roles WHERE account_id = ?1 AND (expires_at IS NULL OR expires_at > CURRENT_TIMESTAMP) ORDER BY role_key")
        .bind_refs([&account])?
        .all()
        .await?
        .results::<AuthorizationRoleRecord>()?;
    let mut roles = Vec::with_capacity(rows.len());
    for row in rows {
        let role = SiteRole::from_database(&row.role_key)
            .ok_or_else(|| worker::Error::RustError("papel de site inválido".to_owned()))?;
        roles.push(role);
    }
    let rows = database
        .prepare("WITH RECURSIVE role_tree(role_key) AS (SELECT role_key FROM site_account_roles WHERE account_id = ?1 AND (expires_at IS NULL OR expires_at > CURRENT_TIMESTAMP) UNION SELECT inheritance.inherited_role_key FROM site_role_inheritance inheritance JOIN role_tree ON inheritance.role_key = role_tree.role_key) SELECT DISTINCT permission.permission_key FROM site_role_permissions assignment JOIN site_permissions permission ON permission.permission_key = assignment.permission_key WHERE assignment.role_key IN (SELECT role_key FROM role_tree)")
        .bind_refs([&account])?
        .all()
        .await?
        .results::<AuthorizationPermissionRecord>()?;
    let permissions = rows
        .into_iter()
        .filter_map(|row| Permission::from_database(&row.permission_key))
        .collect();
    if roles.is_empty() {
        return Err(worker::Error::RustError(
            "conta sem papel de site".to_owned(),
        ));
    }
    Ok((roles, permissions))
}

async fn assign_site_role(
    database: &worker::D1Database,
    account_id: &str,
    role: SiteRole,
    source: &str,
) -> Result<()> {
    let account = worker::D1Type::Text(account_id);
    let role_key = worker::D1Type::Text(role.as_str());
    let source = worker::D1Type::Text(source);
    let result = database
        .prepare("INSERT OR IGNORE INTO site_account_roles (account_id, role_key, grant_source) SELECT ?1, role_key, ?3 FROM site_roles WHERE role_key = ?2")
        .bind_refs([&account, &role_key, &source])?
        .run()
        .await?;
    if result
        .meta()?
        .and_then(|meta| meta.changes)
        .is_some_and(|changes| changes > 0)
    {
        let audit_id = worker::D1Type::Text(&uuid::Uuid::new_v4().to_string());
        let action = worker::D1Type::Text("grant");
        database
            .prepare("INSERT INTO site_role_assignment_audit (id, target_account_id, role_key, action, grant_source) VALUES (?1, ?2, ?3, ?4, ?5)")
            .bind_refs([&audit_id, &account, &role_key, &action, &source])?
            .run()
            .await?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct AuthorizationRoleRecord {
    role_key: String,
}

#[derive(Deserialize)]
struct AuthorizationPermissionRecord {
    permission_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePostInput {
    title: String,
    body_markdown: String,
    project_url: Option<String>,
    #[serde(default = "default_post_type")]
    post_type: String,
    #[serde(default = "default_post_topic")]
    topic: String,
    quote_post_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdatePostInput {
    title: String,
    body_markdown: String,
    project_url: Option<String>,
    post_type: String,
    topic: String,
    quote_post_id: Option<String>,
}

fn default_post_type() -> String {
    "discussion".to_owned()
}
fn default_post_topic() -> String {
    "games".to_owned()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateCommentInput {
    body_markdown: String,
    parent_comment_id: Option<String>,
    quote_post_id: Option<String>,
}

#[derive(Deserialize)]
struct CreateReportInput {
    reason: String,
}

#[derive(Serialize)]
struct CreatedId {
    id: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
struct SocialCommentRecord {
    id: String,
    post_id: String,
    author_account_id: String,
    author_handle: String,
    parent_comment_id: Option<String>,
    quote_post_id: Option<String>,
    quote_post_title: Option<String>,
    quote_post_body_markdown: Option<String>,
    quote_post_author_account_id: Option<String>,
    quote_post_author_display_name: Option<String>,
    quote_post_author_avatar_url: Option<String>,
    body_markdown: String,
    author_display_name: String,
    author_avatar_url: Option<String>,
    created_at: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialMediaRecord {
    id: String,
    original_name: String,
    content_type: String,
    byte_size: i64,
    sha256: String,
    url: String,
    created_at: String,
}

#[derive(Deserialize)]
struct SocialMediaListRecord {
    id: String,
    original_name: String,
    content_type: String,
    byte_size: i64,
    sha256: String,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SocialMediaUploadResponse {
    id: String,
    original_name: String,
    content_type: String,
    byte_size: usize,
    sha256: String,
    url: String,
}

#[derive(Deserialize)]
struct SocialMediaObjectRecord {
    owner_account_id: String,
    object_key: String,
    content_type: String,
    byte_size: u64,
    sha256: String,
    published_at: Option<String>,
}

#[derive(Serialize)]
struct ApiErrorBody {
    error: &'static str,
    code: &'static str,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum OAuthProvider {
    Google,
    Github,
}

impl OAuthProvider {
    fn name(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Github => "github",
        }
    }

    fn from_path(path: &str, suffix: &str) -> Option<Self> {
        match path {
            "/auth/google/start" if suffix == "start" => Some(Self::Google),
            "/auth/github/start" if suffix == "start" => Some(Self::Github),
            "/auth/google/callback" if suffix == "callback" => Some(Self::Google),
            "/auth/github/callback" if suffix == "callback" => Some(Self::Github),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct OAuthCallback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct OAuthStateRecord {
    provider: String,
    code_verifier: String,
    terms_version: String,
    return_origin: String,
    return_path: String,
    client_type: String,
    mobile_app: Option<String>,
    link_account_id: Option<String>,
}

#[derive(Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GoogleProfile {
    sub: String,
    name: Option<String>,
    picture: Option<String>,
}

#[derive(Deserialize)]
struct GithubProfile {
    id: i64,
    login: String,
    name: Option<String>,
    avatar_url: Option<String>,
}

#[worker::event(scheduled)]
pub async fn scheduled(
    _event: worker::ScheduledEvent,
    env: Env,
    _context: worker::ScheduleContext,
) {
    if let Err(error) = atproto_space_sync::deliver_notifications(&env).await {
        worker::console_error!("Space notification delivery failed: {}", error);
    }
    if let Err(error) = ozone_signatures::maintain(&env).await {
        worker::console_error!("Threat signature cleanup failed: {}", error);
    }
    if let Err(error) = ozone_scheduled::maintain(&env).await {
        worker::console_error!("Scheduled moderation failed: {}", error);
    }
    if let Err(error) = ozone_events::maintain(&env).await {
        worker::console_error!("Moderation maintenance failed: {}", error);
    }
    if let Err(error) = social_handles::process_updates(&env).await {
        worker::console_error!("PLC handle update failed: {}", error);
    }
    if let Err(error) = plc_provisioning::process(&env).await {
        worker::console_error!("PLC provisioning failed: {}", error);
    }
    if let Err(error) = crate::atproto_relay::ensure_running(&env).await {
        worker::console_error!("Relay coordinator startup failed: {}", error);
    }
    if let Err(error) = atproto_federation::discover(&env).await {
        worker::console_error!("Repository discovery failed: {}", error);
    }
    if let Err(error) = crate::atproto_relay::crawl_next(&env).await {
        worker::console_error!("Relay host crawl failed: {}", error);
    }
    if let Err(error) = atproto_federation::import_discovered(&env).await {
        worker::console_error!("Repository import failed: {}", error);
    }
    if let Err(error) = atproto_federation::refresh_next(&env).await {
        worker::console_error!("Remote repository refresh failed: {}", error);
    }
    if let Ok(db) = env.d1("DB")
        && let Err(error) = db.prepare("DELETE FROM atproto_feed_interactions WHERE updated_at < datetime('now','-30 days')").run().await {
            worker::console_error!("Feed feedback cleanup failed: {}", error);
        }
    if let Err(error) = push_notifications::deliver(&env).await {
        worker::console_error!("Push delivery failed: {}", error);
    }
    if let Err(error) = social_video::maintain(&env).await {
        worker::console_error!("Video maintenance failed: {}", error);
    }
}

#[worker::event(fetch)]
pub async fn main(mut request: Request, env: Env, _context: Context) -> Result<Response> {
    let request_path = request.url()?.path().to_owned();
    #[cfg(all(target_arch = "wasm32", feature = "wasm-coverage"))]
    if request_path == "/__local/coverage" {
        if !is_local(&env) || request.method() != Method::Get {
            return Ok(Response::error("Not found", 404)?);
        }
        let mut response = Response::from_bytes(crate::wasm_coverage::snapshot())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    if request_path == "/.well-known/atproto-did"
        && request
            .url()?
            .host_str()
            .is_some_and(|host| host.ends_with(".social.baudeberries.com"))
    {
        return social_handles::resolve_host(request, &env).await;
    }
    if request_path == "/xrpc/com.atproto.identity.updateHandle" {
        return social_handles::update(request, &env).await;
    }
    let path = if env
        .var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "preview")
    {
        let prefix = env
            .var("PREVIEW_PATH_PREFIX")
            .map(|value| value.to_string())
            .unwrap_or_default();
        match crate::normalize_preview_path(&request_path, &prefix) {
            Some(path) => path.to_owned(),
            None => return Response::error("not found", 404),
        }
    } else {
        request_path
    };
    if path == "/.well-known/oauth-authorization-server"
        || path == "/.well-known/oauth-protected-resource"
    {
        if request.method() != Method::Get {
            return Response::error("Method not allowed", 405);
        }
        return atproto_oauth_worker::metadata(&request, path.ends_with("protected-resource"));
    }
    if let Some(response) = atproto_oauth_worker::resource(&request, &env, &path).await? {
        return Ok(response);
    }
    if path == LOCAL_OPERATIONS_PATH {
        if !is_local(&env) {
            return Response::error("not found", 404);
        }
        if request.method() != Method::Get {
            return Response::error("method not allowed", 405);
        }
        return match crate::d1_operations::verify_local_storage(&env).await {
            Ok(()) => Response::from_json(&LocalOperationsProbe { passed: true }),
            Err(_) => Response::from_json(&PublicError {
                error: "verificação local de D1 falhou",
            })
            .map(|response| response.with_status(500)),
        };
    }
    if path == LOCAL_BINDINGS_PATH {
        if !is_local(&env) {
            return Response::error("not found", 404);
        }
        if request.method() != Method::Get {
            return Response::error("method not allowed", 405);
        }
        return match crate::verify_local_bindings(&env).await {
            Ok(probe) => Response::from_json(&probe),
            Err(error) => Response::from_json(&PublicError { error })
                .map(|response| response.with_status(500)),
        };
    }
    if let Some(provider) = OAuthProvider::from_path(&path, "start") {
        return start_oauth(request, &env, provider, None).await;
    }
    if let Some(provider) = match path.as_str() {
        "/auth/google/link" => Some(OAuthProvider::Google),
        "/auth/github/link" => Some(OAuthProvider::Github),
        _ => None,
    } {
        return link_oauth(request, &env, provider).await;
    }
    if let Some(provider) = OAuthProvider::from_path(&path, "callback") {
        return finish_oauth(request, &env, provider).await;
    }
    if path == "/oauth/token" {
        return atproto_oauth_worker::token(request, &env).await;
    }
    if path == "/oauth/authorize" {
        return atproto_oauth_worker::authorize(request, &env).await;
    }
    if path == "/oauth/par" {
        return atproto_oauth_worker::par(request, &env).await;
    }
    if path == "/auth/email/register" {
        return register_email_account(request, &env).await;
    }
    if path == "/auth/email/login" {
        return login_email_account(request, &env).await;
    }
    if path == "/auth/email/verify" {
        return verify_email_login(request, &env).await;
    }
    if path == "/auth/mobile/authorize" {
        return authorize_mobile_social(request, &env).await;
    }
    if path == "/auth/mobile/exchange" {
        return handle_mobile_auth_exchange(request, &env).await;
    }
    if path == AUTH_SESSION_PATH {
        return handle_auth_session(request, &env).await;
    }
    if let Some(
        method @ ("getSuggestedUsers"
        | "getSuggestedOnboardingUsers"
        | "getSuggestedUsersForDiscover"
        | "getSuggestedUsersForExplore"
        | "getSuggestedUsersForSeeMore"
        | "getSuggestedUsersSkeleton"
        | "getOnboardingSuggestedUsersSkeleton"
        | "getSuggestedUsersForDiscoverSkeleton"
        | "getSuggestedUsersForExploreSkeleton"
        | "getSuggestedUsersForSeeMoreSkeleton"),
    ) = path.strip_prefix("/xrpc/app.bsky.unspecced.")
    {
        return social_suggestions::unspecced_users(request, &env, method.ends_with("Skeleton"))
            .await;
    }
    if let Some(
        method @ ("getSuggestedStarterPacks"
        | "getSuggestedStarterPacksSkeleton"
        | "getOnboardingSuggestedStarterPacks"
        | "getOnboardingSuggestedStarterPacksSkeleton"),
    ) = path.strip_prefix("/xrpc/app.bsky.unspecced.")
    {
        return social_lists::suggested_packs(request, &env, method.ends_with("Skeleton")).await;
    }
    if let Some(method @ ("getSuggestedFeeds" | "getSuggestedFeedsSkeleton")) =
        path.strip_prefix("/xrpc/app.bsky.unspecced.")
    {
        return social_feeds::handle(request, &env, method).await;
    }
    if path == "/xrpc/app.bsky.unspecced.getSuggestionsSkeleton" {
        return social_suggestions::suggestions_skeleton(request, &env).await;
    }
    if path == "/xrpc/app.bsky.unspecced.getPostThreadV2" {
        return social_views::thread_v2(request, &env, false).await;
    }
    if path == "/xrpc/app.bsky.unspecced.getPostThreadOtherV2" {
        return social_views::thread_v2(request, &env, true).await;
    }
    if path == "/xrpc/app.bsky.feed.searchTopics" {
        return social_topic_search::handle(request, &env).await;
    }
    if path == "/xrpc/app.bsky.unspecced.getPopularFeedGenerators" {
        return social_feeds::handle(request, &env, "getPopularFeedGenerators").await;
    }
    if let Some(method @ ("getTrends" | "getTrendsSkeleton" | "getTrendingTopics")) =
        path.strip_prefix("/xrpc/app.bsky.unspecced.")
    {
        return social_trends::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("startPhoneVerification"
        | "verifyPhone"
        | "importContacts"
        | "getMatches"
        | "getSyncStatus"
        | "dismissMatch"
        | "removeData"),
    ) = path.strip_prefix("/xrpc/app.bsky.contact.")
    {
        return contact_discovery::handle(request, &env, method).await;
    }
    if path == "/xrpc/chat.bsky.actor.getStatus" {
        return social_chat::actor_status(request, &env).await;
    }
    if path == "/xrpc/chat.bsky.actor.exportAccountData" {
        return social_chat::export_account_data(request, &env).await;
    }
    if path == "/xrpc/chat.bsky.actor.deleteAccount" {
        return social_chat::delete_account(request, &env).await;
    }
    if path == "/xrpc/chat.bsky.notification.getPreferences"
        || path == "/xrpc/chat.bsky.notification.putPreferences"
    {
        return social_chat::notification_preferences(
            request,
            &env,
            path.ends_with(".putPreferences"),
        )
        .await;
    }
    if let Some(method) = path.strip_prefix("/xrpc/chat.bsky.group.") {
        return social_chat::handle_group(request, &env, method).await;
    }
    if let Some(method) = path.strip_prefix("/xrpc/chat.bsky.convo.") {
        return social_chat::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.lexicon.resolveLexicon" {
        return atproto_lexicons::resolve(request, &env).await;
    }
    if path == "/xrpc/app.bsky.labeler.getServices" {
        return moderation_labelers::services(request, &env).await;
    }
    if path == "/xrpc/app.bsky.feed.sendInteractions" {
        return feed_interactions::handle(request, &env).await;
    }
    if let Some(
        method @ ("describeFeedGenerator"
        | "getFeedGenerator"
        | "getFeedGenerators"
        | "getActorFeeds"
        | "getSuggestedFeeds"
        | "getFeedSkeleton"
        | "getFeed"),
    ) = path.strip_prefix("/xrpc/app.bsky.feed.")
    {
        return social_feeds::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("getPosts" | "getPostThread" | "getAuthorFeed" | "getTimeline" | "searchPosts"
        | "getLikes" | "getRepostedBy" | "getActorLikes" | "getListFeed" | "getQuotes"
        | "getPostVersions" | "searchPostsV2"),
    ) = path.strip_prefix("/xrpc/app.bsky.feed.")
    {
        return social_views::handle(request, &env, method).await;
    }
    if path == "/xrpc/app.bsky.graph.muteActor" || path == "/xrpc/app.bsky.graph.unmuteActor" {
        return social_lists::mute_actor(request, &env, path.ends_with(".muteActor")).await;
    }
    if path == "/xrpc/app.bsky.graph.muteThread" || path == "/xrpc/app.bsky.graph.unmuteThread" {
        return social_drafts::mute_thread(request, &env, path.ends_with(".muteThread")).await;
    }
    if path == "/xrpc/app.bsky.graph.muteActorList"
        || path == "/xrpc/app.bsky.graph.unmuteActorList"
    {
        return social_lists::mute(request, &env, path.ends_with(".muteActorList")).await;
    }
    if let Some(
        method @ ("getList"
        | "getListsWithMembership"
        | "getStarterPacksWithMembership"
        | "getListMutes"
        | "getListBlocks"
        | "getLists"
        | "getStarterPack"
        | "getStarterPacks"
        | "searchStarterPacks"
        | "searchStarterPacksV2"
        | "getActorStarterPacks"),
    ) = path.strip_prefix("/xrpc/app.bsky.graph.")
    {
        return social_lists::handle(request, &env, method).await;
    }
    if path == "/xrpc/app.bsky.unspecced.searchStarterPacksSkeleton" {
        return social_lists::handle(request, &env, "searchStarterPacksSkeleton").await;
    }
    if let Some(method) = path.strip_prefix("/xrpc/app.bsky.bookmark.")
        && matches!(method, "createBookmark" | "deleteBookmark" | "getBookmarks")
    {
        return social_drafts::handle(request, &env, method).await;
    }
    if let Some(method) = path.strip_prefix("/xrpc/app.bsky.draft.")
        && matches!(
            method,
            "createDraft" | "deleteDraft" | "getDrafts" | "updateDraft"
        )
    {
        return social_drafts::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.label.subscribeLabels" {
        return crate::atproto_firehose::subscribe_labels(request, &env).await;
    }
    if path == "/xrpc/com.atproto.label.queryLabels" {
        return moderation_labels::query(request, &env).await;
    }
    if path == "/site/admin/federation/sync" {
        return atproto_federation::sync(request, &env).await;
    }
    if path == "/site/admin/moderation/labels" {
        return moderation_labels::issue(request, &env).await;
    }
    if path == "/xrpc/com.atproto.moderation.createReport" {
        return moderation_reports::create(request, &env).await;
    }
    if path == "/social/link-preview" {
        return social_link_preview::handle(request, &env).await;
    }
    if matches!(
        path.as_str(),
        "/social/config" | "/social/live-events/config" | "/social/geolocation"
    ) {
        let origin = request.headers().get("Origin")?;
        if origin.is_some() && !request_origin_allowed(origin.as_deref(), &env) {
            return api_error(
                origin.as_deref(),
                403,
                "ORIGIN_NOT_ALLOWED",
                "origem não permitida",
            );
        }
        if request.method() == Method::Options {
            return api_preflight(origin.as_deref(), "GET, OPTIONS");
        }
        if request.method() != Method::Get {
            return api_error(
                origin.as_deref(),
                405,
                "METHOD_NOT_ALLOWED",
                "método não permitido",
            );
        }
        let data = match path.as_str() {
            "/social/geolocation" => {
                let country = request.headers().get("CF-IPCountry")?.filter(|v| {
                    v.len() == 2
                        && v.bytes().all(|b| b.is_ascii_uppercase())
                        && v != "XX"
                        && v != "T1"
                });
                serde_json::json!({"countryCode":country,"regionCode":null})
            }
            "/social/live-events/config" => env
                .var("SOCIAL_LIVE_EVENTS_JSON")
                .ok()
                .and_then(|v| serde_json::from_str::<serde_json::Value>(&v.to_string()).ok())
                .filter(|v| v["feeds"].is_array())
                .unwrap_or_else(|| serde_json::json!({"feeds":[]})),
            _ => env
                .var("SOCIAL_APP_CONFIG_JSON")
                .ok()
                .and_then(|v| serde_json::from_str::<serde_json::Value>(&v.to_string()).ok())
                .filter(|v| {
                    v["liveNow"]["allow"].is_array() && v["liveNow"]["exceptions"].is_array()
                })
                .unwrap_or_else(|| serde_json::json!({"liveNow":{"allow":[],"exceptions":[]}})),
        };
        let mut response = api_cors_response(Response::from_json(&data)?, origin.as_deref())?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        return Ok(response);
    }
    if path == "/social/blob" {
        let origin = request.headers().get("Origin")?;
        if !request_origin_allowed(origin.as_deref(), &env) {
            return api_error(
                origin.as_deref(),
                403,
                "ORIGIN_NOT_ALLOWED",
                "origem não permitida",
            );
        }
        if request.method() == Method::Options {
            return api_preflight(origin.as_deref(), "POST, OPTIONS");
        }
        if request.method() != Method::Post {
            return api_error(
                origin.as_deref(),
                405,
                "METHOD_NOT_ALLOWED",
                "método não permitido",
            );
        }
        let Some(user) = authenticated_user(&request, &env).await? else {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "sessão necessária",
            );
        };
        if !user.active
            || !csrf_is_valid(&request, &user)?
            || !authorize_user(&user, AuthorizationAction::UploadMedia, None, None)
        {
            return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
        }
        if !is_local(&env) && !rate_limit_allowed(&request, &env).await {
            return api_error(origin.as_deref(), 429, "RATE_LIMITED", "limite excedido");
        }
        if request
            .headers()
            .get("Content-Length")?
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|size| size > 50 * 1024 * 1024)
        {
            return api_error(
                origin.as_deref(),
                413,
                "PAYLOAD_TOO_LARGE",
                "arquivo muito grande",
            );
        }
        let mime = request
            .headers()
            .get("Content-Type")?
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let response =
            atproto_blobs::upload_for_account(request, &env, &user.account.id, &mime).await?;
        return api_cors_response(response, origin.as_deref());
    }
    if path == "/xrpc/com.atproto.repo.uploadBlob" {
        return atproto_blobs::upload(request, &env).await;
    }
    if let Some(method @ ("getUploadLimits" | "uploadVideo" | "getJobStatus")) =
        path.strip_prefix("/xrpc/app.bsky.video.")
    {
        return social_video::handle(request, &env, method).await;
    }
    if let Some(
        method
        @ ("startUpload" | "uploadPart" | "finishUpload" | "abortUpload" | "getUploadStatus"),
    ) = path.strip_prefix("/xrpc/app.bsky.video.")
    {
        return social_video::multipart(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.sync.getBlob" || path == "/xrpc/com.atproto.sync.listBlobs" {
        return atproto_blobs::get(request, &env, path.ends_with("listBlobs")).await;
    }
    if path == "/xrpc/com.atproto.repo.listMissingBlobs" {
        return atproto_missing_blobs::handle(request, &env).await;
    }
    if path == "/xrpc/com.atproto.repo.importRepo" {
        return atproto_records_worker::import_repo(request, &env).await;
    }
    if path == "/xrpc/com.atproto.repo.describeRepo" {
        return atproto_records_worker::describe_repo(request, &env).await;
    }
    if path == "/xrpc/com.atproto.sync.getRecord" {
        return atproto_records_worker::sync_record(request, &env).await;
    }
    if path == "/xrpc/com.atproto.sync.getRepo" || path == "/xrpc/com.atproto.sync.getCheckout" {
        return atproto_records_worker::get_repo(request, &env).await;
    }
    if path == "/xrpc/com.atproto.sync.subscribeRepos" {
        return crate::atproto_firehose::subscribe(request, &env).await;
    }
    if matches!(
        path.as_str(),
        "/xrpc/com.atproto.sync.requestCrawl" | "/xrpc/com.atproto.sync.notifyOfUpdate"
    ) {
        return crate::atproto_relay::request_crawl(request, &env).await;
    }
    if let Some(
        method @ ("getHead"
        | "listHosts"
        | "getHostStatus"
        | "getBlocks"
        | "getLatestCommit"
        | "getRepoStatus"
        | "listRepos"
        | "listReposByCollection"),
    ) = path.strip_prefix("/xrpc/com.atproto.sync.")
    {
        return atproto_records_worker::sync_query(request, &env, method).await;
    }
    if let Some(
        method @ ("getRecord" | "listRecords" | "createRecord" | "putRecord" | "deleteRecord"
        | "applyWrites"),
    ) = path.strip_prefix("/xrpc/com.atproto.repo.")
    {
        return atproto_records_worker::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.server.getServiceAuth" {
        return handle_atproto_service_auth(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.createAppPassword" {
        return handle_atproto_create_app_password(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.listAppPasswords" {
        return handle_atproto_list_app_passwords(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.revokeAppPassword" {
        return handle_atproto_revoke_app_password(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.createAccount" {
        return pds_signup::create(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.createSession" {
        return handle_atproto_create_session(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.describeServer" {
        return handle_atproto_describe_server(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.getSession" {
        return handle_atproto_get_session(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.refreshSession" {
        return handle_atproto_refresh_session(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.deleteSession" {
        return handle_atproto_delete_session(request, &env).await;
    }
    if path == "/xrpc/app.bsky.actor.getPreferences" {
        return handle_atproto_get_preferences(request, &env).await;
    }
    if path == "/xrpc/app.bsky.actor.getProfile" {
        return handle_atproto_get_profile(request, &env).await;
    }
    if path == "/xrpc/app.bsky.actor.getProfiles" {
        return handle_atproto_get_profiles(request, &env).await;
    }
    if path == "/xrpc/app.bsky.actor.searchActors" {
        return handle_atproto_search_actors(request, &env, false, false).await;
    }
    if path == "/xrpc/app.bsky.unspecced.searchActorsSkeleton" {
        return handle_atproto_search_actors(request, &env, false, true).await;
    }
    if path == "/xrpc/app.bsky.actor.searchActorsTypeahead" {
        return handle_atproto_search_actors_typeahead(request, &env).await;
    }
    if path == "/xrpc/app.bsky.graph.getSuggestedFollowsByActor" {
        return social_suggestions::follows(request, &env).await;
    }
    if path == "/xrpc/app.bsky.actor.getSuggestions" {
        return handle_atproto_actor_suggestions(request, &env).await;
    }
    if path == "/xrpc/app.bsky.actor.putPreferences" {
        return handle_atproto_put_preferences(request, &env).await;
    }
    if path == "/xrpc/app.bsky.graph.getRelationships" {
        return handle_atproto_relationships(request, &env).await;
    }
    if path == "/xrpc/app.bsky.graph.getFollows" {
        return handle_atproto_graph_list(request, &env, false).await;
    }
    if path == "/xrpc/app.bsky.graph.getFollowers" {
        return handle_atproto_graph_list(request, &env, true).await;
    }
    if path == "/xrpc/app.bsky.graph.getBlocks" {
        return handle_atproto_relationship_list(request, &env, true).await;
    }
    if path == "/xrpc/app.bsky.graph.getMutes" {
        return handle_atproto_relationship_list(request, &env, false).await;
    }
    if path == "/xrpc/app.bsky.graph.getKnownFollowers" {
        return handle_atproto_known_followers(request, &env).await;
    }
    for method in [
        "requestPlcOperationSignature",
        "signPlcOperation",
        "submitPlcOperation",
    ] {
        if path == format!("/xrpc/com.atproto.identity.{method}") {
            return plc_provisioning::identity_operation(request, &env, method).await;
        }
    }
    if path == "/internal/atproto/plc/provision" {
        return plc_provisioning::enqueue(request, &env).await;
    }
    if path == "/xrpc/com.atproto.server.reserveSigningKey" {
        return atproto_migration::reserve(request, &env, false).await;
    }
    if path == "/xrpc/com.atproto.server.reserveKemKey" {
        return atproto_migration::reserve(request, &env, true).await;
    }
    if path == "/xrpc/com.atproto.identity.getRecommendedDidCredentials" {
        return social_handles::recommended_credentials(request, &env).await;
    }
    if path == "/xrpc/com.atproto.identity.refreshIdentity" {
        return handle_atproto_refresh_identity(request, &env).await;
    }
    if path == "/xrpc/com.atproto.identity.resolveHandle" {
        return handle_atproto_resolve_identity(request, &env, "handle").await;
    }
    if path == "/xrpc/com.atproto.temp.checkHandleAvailability" {
        return social_handles::availability(request, &env).await;
    }
    if path == "/xrpc/com.atproto.identity.resolveDid" {
        return handle_atproto_resolve_identity(request, &env, "did").await;
    }
    if path == "/xrpc/com.atproto.identity.resolveIdentity" {
        return handle_atproto_resolve_identity(request, &env, "identity").await;
    }
    if path == "/xrpc/app.bsky.unspecced.searchPostsSkeleton" {
        return social_views::handle(request, &env, "searchPostsSkeleton").await;
    }
    if path == "/xrpc/app.bsky.embed.getEmbedExternalView" {
        return external_records::embed(request, &env).await;
    }
    if let Some(method @ ("getAtmosphereRecordView" | "getAtmosphereRecordViews")) =
        path.strip_prefix("/xrpc/app.bsky.unspecced.")
    {
        return external_records::handle(request, &env, method).await;
    }
    if path == "/xrpc/app.bsky.unspecced.getTaggedSuggestions" {
        return tagged_suggestions::handle(request, &env, false).await;
    }
    if path == "/xrpc/com.baudeberries.admin.putTaggedSuggestions" {
        return tagged_suggestions::handle(request, &env, true).await;
    }
    if let Some(method @ ("getConfig" | "getState" | "begin")) =
        path.strip_prefix("/xrpc/app.bsky.ageassurance.")
    {
        return age_assurance::handle(request, &env, method).await;
    }
    if let Some(method @ ("getAgeAssuranceState" | "initAgeAssurance" | "getConfig")) =
        path.strip_prefix("/xrpc/app.bsky.unspecced.")
    {
        return age_assurance::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("getActorMetadata" | "getConvo" | "getConvos" | "getConvoMembers"
        | "getMessageContext" | "updateActorAccess"),
    ) = path.strip_prefix("/xrpc/chat.bsky.moderation.")
    {
        return chat_moderation::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.server.getAccountInviteCodes" {
        return account_invites::account_codes(request, &env).await;
    }
    if let Some(method @ ("createInviteCode" | "createInviteCodes")) =
        path.strip_prefix("/xrpc/com.atproto.server.")
    {
        return account_invites::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("getInviteCodes"
        | "disableInviteCodes"
        | "disableAccountInvites"
        | "enableAccountInvites"),
    ) = path.strip_prefix("/xrpc/com.atproto.admin.")
    {
        return account_invites::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.server.deactivateAccount"
        || path == "/xrpc/com.atproto.server.activateAccount"
    {
        return account_lifecycle::handle(
            request,
            &env,
            path == "/xrpc/com.atproto.server.activateAccount",
        )
        .await;
    }
    if path == "/xrpc/com.atproto.server.requestAccountDelete"
        || path == "/xrpc/com.atproto.server.deleteAccount"
    {
        return account_deletion::handle(request, &env, path.ends_with("deleteAccount")).await;
    }
    if path == "/xrpc/com.atproto.admin.getSubjectStatus"
        || path == "/xrpc/com.atproto.admin.updateSubjectStatus"
    {
        return moderation_subjects::handle(request, &env, path.ends_with("updateSubjectStatus"))
            .await;
    }
    if let Some(method @ ("getAccountPreferences" | "getAccountTimeline" | "getReporterStats")) =
        path.strip_prefix("/xrpc/tools.ozone.moderation.")
    {
        return ozone_account_views::handle(request, &env, method).await;
    }
    if path == "/xrpc/tools.ozone.inbox.appealActionedSubject" {
        return ozone_appeal::handle(request, &env).await;
    }
    if let Some(
        method @ ("claimPushNotifications" | "ackPushNotifications" | "getPushPreference"),
    ) = path.strip_prefix("/xrpc/tools.ozone.inbox.")
    {
        return ozone_inbox_push::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("getUnreadCount"
        | "listNotifications"
        | "updateSeen"
        | "getNotificationPreferences"
        | "putNotificationPreferences"
        | "getReport"
        | "listReports"
        | "getAccountStatus"
        | "getActionedSubject"
        | "listActionedSubjects"),
    ) = path.strip_prefix("/xrpc/tools.ozone.inbox.")
    {
        return ozone_inbox::handle(request, &env, method).await;
    }
    if path.starts_with("/xrpc/tools.ozone.")
        && let Some(response) = ozone_team::guard(&request, &env, &path).await?
    {
        return Ok(response);
    }
    if let Some(method @ ("findCorrelation" | "findRelatedAccounts" | "searchAccounts")) =
        path.strip_prefix("/xrpc/tools.ozone.signature.")
    {
        return ozone_signatures::handle(request, &env, method).await;
    }
    if let Some(method @ ("listOptions" | "upsertOption" | "removeOptions")) =
        path.strip_prefix("/xrpc/tools.ozone.setting.")
    {
        return ozone_settings::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("addMember" | "updateMember" | "deleteMember" | "listMembers"
        | "listOnlineMembers"),
    ) = path.strip_prefix("/xrpc/tools.ozone.team.")
    {
        return ozone_team::handle(request, &env, method).await;
    }
    if let Some(method @ ("grantVerifications" | "revokeVerifications" | "listVerifications")) =
        path.strip_prefix("/xrpc/tools.ozone.verification.")
    {
        return ozone_verifications::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("addRule" | "updateRule" | "removeRule" | "queryRules" | "queryEvents"
        | "syncSource"),
    ) = path.strip_prefix("/xrpc/tools.ozone.safelink.")
    {
        return ozone_safelink::handle(request, &env, method).await;
    }
    if let Some(method @ ("getCapabilities" | "getConfig")) =
        path.strip_prefix("/xrpc/tools.ozone.server.")
    {
        return ozone_server::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("createTemplate" | "updateTemplate" | "deleteTemplate" | "listTemplates"),
    ) = path.strip_prefix("/xrpc/tools.ozone.communication.")
    {
        return ozone_communication::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("createQueue" | "updateQueue" | "deleteQueue" | "listQueues" | "getAssignments"
        | "assignModerator" | "unassignModerator" | "routeReports"),
    ) = path.strip_prefix("/xrpc/tools.ozone.queue.")
    {
        return ozone_queues::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("upsertSet" | "deleteSet" | "addValues" | "deleteValues" | "getValues"
        | "querySets"),
    ) = path.strip_prefix("/xrpc/tools.ozone.set.")
    {
        return ozone_sets::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("getRepo" | "getRepos" | "getRecord" | "getRecords" | "searchRepos"
        | "getSubjects" | "queryStatuses"),
    ) = path.strip_prefix("/xrpc/tools.ozone.moderation.")
    {
        return ozone_subjects::handle(request, &env, method).await;
    }
    if let Some(method @ ("scheduleAction" | "cancelScheduledActions" | "listScheduledActions")) =
        path.strip_prefix("/xrpc/tools.ozone.moderation.")
    {
        return ozone_scheduled::handle(request, &env, method).await;
    }
    if let Some(method @ ("emitEvent" | "emitEvents" | "getEvent" | "queryEvents")) =
        path.strip_prefix("/xrpc/tools.ozone.moderation.")
    {
        return ozone_events::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.space.listWriters" {
        return atproto_space_sync::read(request, &env, "listWriters").await;
    }
    if path == "/xrpc/com.atproto.space.getLatestCommit" {
        return atproto_space_sync::latest_commit(request, &env).await;
    }
    if let Some(method @ ("getBlob" | "listBlobs")) = path.strip_prefix("/xrpc/com.atproto.space.")
    {
        return atproto_space_archive::get_blob(request, &env, method == "listBlobs").await;
    }
    if path == "/xrpc/com.atproto.space.importRepo" {
        return atproto_space_archive::import_repo(request, &env).await;
    }
    if path == "/xrpc/com.atproto.space.listRepoOps" {
        return atproto_space_sync::list_repo_ops_owner(request, &env).await;
    }
    if path == "/xrpc/com.atproto.space.getRepo" {
        return atproto_space_archive::get_repo(request, &env).await;
    }
    if path == "/xrpc/com.atproto.space.exportSpaceMeta" {
        return atproto_space_archive::handle(request, &env, false).await;
    }
    if path == "/xrpc/com.atproto.space.importSpaceMeta" {
        return atproto_space_archive::handle(request, &env, true).await;
    }
    if path == "/xrpc/com.atproto.space.notifyCredentialsRevoked" {
        return atproto_space_sync::revoke_credentials(request, &env).await;
    }
    if path == "/xrpc/com.atproto.space.notifyRepoUpdate" {
        return atproto_space_sync::notify_repo(request, &env).await;
    }
    if path == "/xrpc/com.atproto.space.authorizeSpaceSync" {
        return atproto_space_sync::authorize(request, &env).await;
    }
    if let Some(
        method @ ("createRecord" | "putRecord" | "deleteRecord" | "getRecord" | "listRecords"
        | "applyWrites" | "clearRecords"),
    ) = path.strip_prefix("/xrpc/com.atproto.space.")
    {
        return atproto_space_records::handle(request, &env, method).await;
    }
    if let Some(
        method @ ("createSpace" | "getSpace" | "updateSpace" | "deleteSpace" | "listSpaces"
        | "getDelegationToken" | "removeWriter"),
    ) = path.strip_prefix("/xrpc/com.atproto.space.")
    {
        return atproto_spaces::handle(request, &env, method).await;
    }
    if let Some(method @ ("putMembers" | "removeMembers" | "listMembers")) =
        path.strip_prefix("/xrpc/com.atproto.memberspace.")
    {
        return atproto_spaces::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.temp.revokeAccountCredentials" {
        return admin_credentials::handle(request, &env).await;
    }
    if path == "/xrpc/com.atproto.temp.requestPhoneVerification" {
        return contact_discovery::request_phone_verification(request, &env).await;
    }
    if path == "/xrpc/com.atproto.temp.fetchLabels" {
        return moderation_labels::fetch_labels(request, &env).await;
    }
    if let Some(method @ ("addReservedHandle" | "checkSignupQueue")) =
        path.strip_prefix("/xrpc/com.atproto.temp.")
    {
        return reserved_handles::handle(request, &env, method).await;
    }
    if path == "/xrpc/tools.ozone.hosting.getAccountHistory" {
        return ozone_hosting::handle(request, &env).await;
    }
    if let Some(
        method @ ("getReport"
        | "getLatestReport"
        | "getLiveStats"
        | "getHistoricalStats"
        | "getStatGroupDetails"
        | "refreshStats"
        | "queryReports"
        | "assignModerator"
        | "unassignModerator"
        | "getAssignments"
        | "closeReports"
        | "reassignQueue"
        | "createActivity"
        | "listActivities"
        | "queryActivities"
        | "queryModeratorActivity"),
    ) = path.strip_prefix("/xrpc/tools.ozone.report.")
    {
        return ozone_reports::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.admin.updateAccountHandle" {
        return admin_handle::handle(request, &env).await;
    }
    if path == "/xrpc/com.atproto.admin.sendEmail" {
        return admin_email::handle(request, &env).await;
    }
    if path == "/xrpc/com.atproto.admin.updateAccountEmail" {
        return admin_accounts::update_email(request, &env).await;
    }
    if path == "/auth/email/confirm-admin-change" {
        return admin_accounts::confirm_email(request, &env).await;
    }
    if path == "/xrpc/com.atproto.admin.updateAccountPassword" {
        return admin_accounts::update_password(request, &env).await;
    }
    if path == "/xrpc/com.atproto.admin.deleteAccount" {
        return admin_account_deletion::handle(request, &env).await;
    }
    if let Some(method @ ("getAccountInfo" | "getAccountInfos" | "searchAccounts")) =
        path.strip_prefix("/xrpc/com.atproto.admin.")
    {
        return admin_accounts::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.server.checkAccountStatus" {
        return atproto_records_worker::account_status(request, &env).await;
    }
    if let Some(
        method @ ("requestEmailConfirmation"
        | "confirmEmail"
        | "requestEmailUpdate"
        | "updateEmail"),
    ) = path.strip_prefix("/xrpc/com.atproto.server.")
    {
        return account_email_challenges::handle(request, &env, method).await;
    }
    if path == "/xrpc/com.atproto.server.requestPasswordReset"
        || path == "/xrpc/com.atproto.server.resetPassword"
    {
        return password_reset::handle(request, &env, path.ends_with("resetPassword")).await;
    }
    if path == "/xrpc/app.bsky.notification.registerPush"
        || path == "/xrpc/app.bsky.notification.unregisterPush"
    {
        return push_notifications::register(request, &env, path.ends_with("unregisterPush")).await;
    }
    if path == "/xrpc/app.bsky.notification.getGroupedNotifications" {
        return social_notifications::grouped(request, &env).await;
    }
    if path == "/xrpc/app.bsky.notification.listNotifications" {
        return social_notifications::list(request, &env).await;
    }
    if path == "/xrpc/app.bsky.notification.putActivitySubscription"
        || path == "/xrpc/app.bsky.notification.listActivitySubscriptions"
    {
        return social_notifications::activity(
            request,
            &env,
            path.ends_with("putActivitySubscription"),
        )
        .await;
    }
    if path == "/xrpc/app.bsky.notification.getUnreadCount" {
        return handle_atproto_get_unread_count(request, &env).await;
    }
    if path == "/xrpc/app.bsky.notification.updateSeen" {
        return handle_atproto_update_seen(request, &env).await;
    }
    if path == "/xrpc/app.bsky.notification.getPreferences" {
        return handle_atproto_get_notification_preferences(request, &env).await;
    }
    if path == "/xrpc/app.bsky.notification.putPreferences" {
        return handle_atproto_put_notification_priority(request, &env).await;
    }
    if path == "/xrpc/app.bsky.notification.putPreferencesV2" {
        return handle_atproto_put_notification_preferences(request, &env).await;
    }
    if path == "/auth/account" {
        return handle_update_account_profile(request, &env).await;
    }
    if path == "/.well-known/did.json" {
        return handle_atproto_pds_did_document(request, &env).await;
    }
    if let Some(account_id) = path
        .strip_prefix("/users/")
        .and_then(|value| value.strip_suffix("/did.json"))
        .filter(|value| uuid::Uuid::parse_str(value).is_ok())
    {
        return handle_atproto_account_did_document(request, &env, account_id).await;
    }
    if path == LOCAL_TEST_SESSION_PATH {
        return handle_local_test_session(request, &env).await;
    }
    if path == "/auth/logout" {
        return handle_logout(request, &env).await;
    }
    if let Some(response) = store::handle(&mut request, &env, &path).await? {
        return Ok(response);
    }
    if path == SOCIAL_MEDIA_PATH {
        return match request.method() {
            Method::Get => handle_list_social_media(request, &env).await,
            Method::Post | Method::Options => handle_upload_social_media(request, &env).await,
            _ => Response::error("method not allowed", 405),
        };
    }
    if let Some(media_id) = path.strip_prefix("/social/media/")
        && !media_id.is_empty()
        && !media_id.contains('/')
    {
        return handle_get_social_media(request, &env, media_id).await;
    }
    if path == SOCIAL_POSTS_PATH && request.method() == Method::Post {
        return handle_create_post(request, &env).await;
    }
    if path == "/social/search" {
        return handle_social_search(request, &env).await;
    }
    if path == "/social/preferences" {
        return handle_social_preferences(request, &env).await;
    }
    if let Some((handle, section)) = parse_social_profile_path(&path) {
        return handle_social_profile(request, &env, &handle, section).await;
    }
    if path == "/social/notifications" || path.starts_with("/social/notifications/") {
        return handle_social_notifications(request, &env, &path).await;
    }
    if let Some((account_id, relationship)) = parse_social_relationship_path(&path) {
        return handle_social_relationship(request, &env, &account_id, relationship).await;
    }
    if let Some((post_id, action)) = parse_social_social_post_path(&path) {
        return handle_social_post_interaction(request, &env, &post_id, action).await;
    }
    if path == "/site/admin/moderation/reports"
        || path.starts_with("/site/admin/moderation/reports/")
    {
        return moderation_reports::review(request, &env, &path).await;
    }
    if path == "/site/admin/accounts" || path.starts_with("/site/admin/accounts/") {
        return handle_site_admin_accounts(request, &env, &path).await;
    }
    if let Some(post_id) = parse_social_post_path(&path) {
        return match request.method() {
            Method::Get => handle_get_social_post(request, &env, &post_id).await,
            Method::Patch => handle_update_social_post(request, &env, &post_id).await,
            Method::Delete => handle_delete_post(request, &env, &post_id).await,
            Method::Options => api_preflight(
                request.headers().get("Origin")?.as_deref(),
                "GET, PATCH, DELETE, OPTIONS",
            ),
            _ => Response::error("method not allowed", 405),
        };
    }
    if let Some((post_id, action)) = parse_social_subresource_path(&path) {
        return match action {
            "comments" if request.method() == Method::Get => {
                handle_list_comments(request, &env, &post_id).await
            }
            "comments" if request.method() == Method::Options => {
                handle_create_comment(request, &env, &post_id).await
            }
            "comments" if request.method() == Method::Post => {
                handle_create_comment(request, &env, &post_id).await
            }
            "report" if request.method() == Method::Options => {
                handle_create_report(request, &env, &post_id).await
            }
            "report" if request.method() == Method::Post => {
                handle_create_report(request, &env, &post_id).await
            }
            _ => Response::error("method not allowed", 405),
        };
    }
    if path == SOCIAL_POSTS_PATH {
        let allowed_origins = env
            .var("ALLOWED_ORIGINS")
            .map(|value| value.to_string())
            .unwrap_or_default();
        let origin = request.headers().get("Origin")?;
        if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
            return response_with_cors(
                Response::error("origin not allowed", 403)?,
                origin.as_deref(),
            );
        }
        if request.method() == Method::Options {
            return api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
        }
        if request.method() != Method::Get {
            return response_with_cors(
                Response::error("method not allowed", 405)?,
                origin.as_deref(),
            );
        }
        if !is_local(&env) && !rate_limit_allowed(&request, &env).await {
            return response_with_cors(
                Response::from_json(&PublicError {
                    error: "limite de requisições excedido",
                })?
                .with_status(429),
                origin.as_deref(),
            );
        }
        let query = match request.query::<SocialQuery>() {
            Ok(query) => query,
            Err(_) => {
                return response_with_cors(
                    Response::from_json(&SocialPageError {
                        error: "parâmetros inválidos",
                        code: "INVALID_PAGINATION",
                    })?
                    .with_status(400),
                    origin.as_deref(),
                );
            }
        };
        let viewer_id = authenticated_user(&request, &env)
            .await
            .ok()
            .flatten()
            .map(|user| user.account.id);
        if query.feed.as_deref() == Some("bookmarks") && viewer_id.is_none() {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para ver suas publicações salvas",
            );
        }
        let personalized =
            viewer_id.is_some() || matches!(query.feed.as_deref(), Some("bookmarks" | "following"));
        let mut response = match load_social_posts(&env, query, viewer_id.as_deref()).await {
            Ok(page) => Response::from_json(&page)?,
            Err(SocialLoadError::InvalidPagination) => Response::from_json(&SocialPageError {
                error: "parâmetros de paginação inválidos",
                code: "INVALID_PAGINATION",
            })?
            .with_status(400),
            Err(SocialLoadError::Storage) => Response::from_json(&PublicError {
                error: "não foi possível carregar as publicações",
            })?
            .with_status(500),
        };
        set_cors_headers(&mut response, origin.as_deref())?;
        let cache_control = if personalized {
            "private, no-store"
        } else if (200..300).contains(&response.status_code()) {
            "public, max-age=30, s-maxage=60"
        } else {
            "no-store"
        };
        response.headers_mut().set("Cache-Control", cache_control)?;
        response
            .headers_mut()
            .set("X-Content-Type-Options", "nosniff")?;
        return Ok(response);
    }
    if path != GRAPHQL_PATH {
        return Response::error("not found", 404);
    }

    let allowed_origins = env
        .var("ALLOWED_ORIGINS")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let origin = request.headers().get("Origin")?;
    if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
        return response_with_cors(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }

    if request.method() == Method::Options {
        let mut response = Response::empty()?.with_status(204);
        api_cors_headers(&mut response, origin.as_deref())?;
        response
            .headers_mut()
            .set("Access-Control-Allow-Methods", "POST, OPTIONS")?;
        response
            .headers_mut()
            .set("Access-Control-Allow-Headers", "Content-Type, X-CSRF-Token")?;
        response
            .headers_mut()
            .set("Access-Control-Max-Age", "600")?;
        return Ok(response);
    }

    if request.method() != Method::Post {
        return response_with_cors(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }

    let content_type = request.headers().get("Content-Type")?;
    if !content_type
        .as_deref()
        .is_some_and(|value| value.to_ascii_lowercase().starts_with("application/json"))
    {
        return response_with_cors(
            Response::error("unsupported media type", 415)?,
            origin.as_deref(),
        );
    }

    if let Some(content_length) = request.headers().get("Content-Length")? {
        match content_length.parse::<usize>() {
            Ok(length) if length > MAX_GRAPHQL_BODY_BYTES => {
                return response_with_cors(
                    Response::error("request body too large", 413)?,
                    origin.as_deref(),
                );
            }
            Err(_) => {
                return response_with_cors(
                    Response::error("invalid content length", 400)?,
                    origin.as_deref(),
                );
            }
            _ => {}
        }
    }

    let identity = crate::social_graphql::RequestIdentity {
        origin: request.headers().get("Origin")?,
        cookie: request.headers().get("Cookie")?,
        csrf: request.headers().get("X-CSRF-Token")?,
        connecting_ip: request.headers().get("CF-Connecting-IP")?,
    };
    let body = request.bytes().await?;
    if body.len() > MAX_GRAPHQL_BODY_BYTES {
        return response_with_cors(
            Response::error("request body too large", 413)?,
            origin.as_deref(),
        );
    }

    if !is_local(&env) && !rate_limit_allowed(&request, &env).await {
        return response_with_cors(
            Response::from_json(&PublicError {
                error: "limite de requisições excedido",
            })?
            .with_status(429),
            origin.as_deref(),
        );
    }

    let graphql_request = match serde_json::from_slice::<GraphqlRequest>(&body) {
        Ok(request) => request.data(env).data(identity),
        Err(_) => {
            return response_with_cors(
                Response::from_json(&PublicError {
                    error: "corpo GraphQL inválido",
                })?
                .with_status(400),
                origin.as_deref(),
            );
        }
    };

    let graphql_response = crate::build_schema().execute(graphql_request).await;
    let mut response = Response::from_json(&graphql_response)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    response
        .headers_mut()
        .set("X-Content-Type-Options", "nosniff")?;
    Ok(response)
}

fn parse_social_subresource_path(path: &str) -> Option<(String, &'static str)> {
    let tail = path.strip_prefix("/social/posts/")?;
    let mut parts = tail.split('/');
    let id = parts.next()?;
    let action = parts.next()?;
    if parts.next().is_some() || uuid::Uuid::parse_str(id).ok()?.to_string() != id {
        return None;
    }
    let action = match action {
        "comments" => "comments",
        "report" => "report",
        _ => return None,
    };
    Some((id.to_owned(), action))
}

fn parse_social_profile_path(path: &str) -> Option<(String, Option<&'static str>)> {
    let tail = path.strip_prefix("/social/profiles/")?;
    let mut parts = tail.split('/');
    let handle = parts.next()?;
    if handle.is_empty()
        || handle.len() > 32
        || !handle
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return None;
    }
    let section = match parts.next() {
        None => None,
        Some("followers") => Some("followers"),
        Some("following") => Some("following"),
        _ => return None,
    };
    parts.next().is_none().then(|| (handle.to_owned(), section))
}

fn parse_social_relationship_path(path: &str) -> Option<(String, &'static str)> {
    let tail = path.strip_prefix("/social/accounts/")?;
    let mut parts = tail.split('/');
    let account_id = parts.next()?;
    let relationship = parts.next()?;
    if parts.next().is_some() || uuid::Uuid::parse_str(account_id).is_err() {
        return None;
    }
    let relationship = match relationship {
        "follow" => "follow",
        "block" => "block",
        "mute" => "mute",
        _ => return None,
    };
    Some((account_id.to_owned(), relationship))
}

fn parse_social_social_post_path(path: &str) -> Option<(String, &'static str)> {
    let tail = path.strip_prefix("/social/posts/")?;
    let mut parts = tail.split('/');
    let post_id = parts.next()?;
    let action = parts.next()?;
    if parts.next().is_some() || uuid::Uuid::parse_str(post_id).is_err() {
        return None;
    }
    let action = match action {
        "reaction" => "reaction",
        "bookmark" => "bookmark",
        "repost" => "repost",
        _ => return None,
    };
    Some((post_id.to_owned(), action))
}

fn parse_social_post_path(path: &str) -> Option<String> {
    let id = path.strip_prefix("/social/posts/")?;
    (uuid::Uuid::parse_str(id).ok()?.to_string() == id).then(|| id.to_owned())
}

#[derive(Deserialize)]
struct OAuthStartQuery {
    #[serde(rename = "ageConfirmed")]
    age_confirmed: Option<String>,
    #[serde(rename = "termsVersion")]
    terms_version: Option<String>,
    #[serde(rename = "returnTo")]
    return_to: Option<String>,
    #[serde(rename = "returnPath")]
    return_path: Option<String>,
    mobile: Option<String>,
    #[serde(rename = "mobileApp")]
    mobile_app: Option<String>,
}

async fn link_oauth(request: Request, env: &Env, provider: OAuthProvider) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre na sua conta",
        );
    };
    if !user.active || !csrf_is_valid(&request, &user)? {
        return api_error(origin.as_deref(), 403, "CSRF_INVALID", "sessão inválida");
    }
    let response = start_oauth(request, env, provider, Some(&user.account.id)).await?;
    let Some(location) = response.headers().get("Location")? else {
        let mut response = response;
        api_cors_headers(&mut response, origin.as_deref())?;
        return Ok(response);
    };
    if response.status_code() != 302 {
        return api_error(
            origin.as_deref(),
            400,
            "OAUTH_START_FAILED",
            "não foi possível iniciar o vínculo",
        );
    }
    let mut result = Response::from_json(&serde_json::json!({"authorizationUrl": location}))?;
    if let Some(cookie) = response.headers().get("Set-Cookie")? {
        result.headers_mut().append("Set-Cookie", &cookie)?;
    }
    api_cors_headers(&mut result, origin.as_deref())?;
    result.headers_mut().set("Cache-Control", "no-store")?;
    Ok(result)
}

async fn start_oauth(
    request: Request,
    env: &Env,
    provider: OAuthProvider,
    link_account: Option<&str>,
) -> Result<Response> {
    if (link_account.is_none() && request.method() != Method::Get)
        || (link_account.is_some() && request.method() != Method::Post)
    {
        return Response::error("method not allowed", 405);
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return Response::error("limite de requisições excedido", 429);
    }
    let query = match request.query::<OAuthStartQuery>() {
        Ok(query) => query,
        Err(_) => return oauth_failure_redirect(env, None),
    };
    let consent_version = match (
        query.age_confirmed.as_deref(),
        query.terms_version.as_deref(),
    ) {
        (None, None) => "",
        (Some("1"), Some(version)) if version == CURRENT_TERMS_VERSION => version,
        _ => return oauth_failure_redirect(env, None),
    };
    let return_path = query.return_path.as_deref().unwrap_or("/");
    if !is_valid_oauth_return_path(return_path) {
        return oauth_failure_redirect(env, None);
    }
    let Some(return_origin) = site_return_origin(env, query.return_to.as_deref()) else {
        return oauth_failure_redirect(env, None);
    };
    let mobile_app = match query.mobile_app.as_deref() {
        Some("site") => Some("site"),
        Some("store") => Some("store"),
        Some("social") => Some("social"),
        Some(_) => return oauth_failure_redirect(env, Some(&return_origin)),
        None => None,
    };
    let (client_id_name, client_secret_name) = match provider {
        OAuthProvider::Google => ("GOOGLE_OAUTH_CLIENT_ID", "GOOGLE_OAUTH_CLIENT_SECRET"),
        OAuthProvider::Github => ("GITHUB_OAUTH_CLIENT_ID", "GITHUB_OAUTH_CLIENT_SECRET"),
    };
    if !env
        .secret(client_secret_name)
        .is_ok_and(|value| !value.to_string().trim().is_empty())
    {
        return Response::error("autenticação não configurada", 503);
    }
    let client_id = match env.var(client_id_name) {
        Ok(value) if !value.to_string().trim().is_empty() => value.to_string(),
        _ => return Response::error("autenticação não configurada", 503),
    };
    let api_base = match configured_base_url(env, "PUBLIC_API_URL") {
        Ok(value) => value,
        Err(_) => return Response::error("autenticação não configurada", 503),
    };
    let redirect_uri = format!("{api_base}/auth/{}/callback", provider.name());
    let state = new_token();
    let verifier = new_token();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state_hash = hash_token(&state);
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => return Response::error("serviço indisponível", 503),
    };
    let hash = worker::D1Type::Text(&state_hash);
    let provider_name = worker::D1Type::Text(provider.name());
    let code_verifier = worker::D1Type::Text(&verifier);
    let terms_version = worker::D1Type::Text(consent_version);
    let return_origin_value = worker::D1Type::Text(&return_origin);
    let return_path_value = worker::D1Type::Text(return_path);
    let client_type = worker::D1Type::Text(
        if mobile_app.is_some() || query.mobile.as_deref() == Some("1") {
            "mobile"
        } else {
            "web"
        },
    );
    let mobile_app = worker::D1Type::Text(mobile_app.unwrap_or(""));
    let link_account = worker::D1Type::Text(link_account.unwrap_or(""));
    if database
        .prepare("INSERT INTO forum_oauth_states (state_hash, provider, code_verifier, terms_version, return_origin, return_path, expires_at, client_type, mobile_app, link_account_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now', '+10 minutes'), ?7, NULLIF(?8, ''), NULLIF(?9, ''))")
        .bind_refs([&hash, &provider_name, &code_verifier, &terms_version, &return_origin_value, &return_path_value, &client_type, &mobile_app, &link_account])?
        .run()
        .await
        .is_err()
    {
        return Response::error("serviço indisponível", 503);
    }

    let authorization_endpoint = match provider {
        OAuthProvider::Google => "https://accounts.google.com/o/oauth2/v2/auth",
        OAuthProvider::Github => "https://github.com/login/oauth/authorize",
    };
    let mut authorization_url = match worker::Url::parse(authorization_endpoint) {
        Ok(url) => url,
        Err(_) => return Response::error("autenticação indisponível", 503),
    };
    {
        let mut parameters = authorization_url.query_pairs_mut();
        parameters
            .append_pair("client_id", &client_id)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        match provider {
            OAuthProvider::Google => {
                parameters
                    .append_pair("scope", "openid profile")
                    .append_pair("prompt", "select_account");
            }
            OAuthProvider::Github => {
                parameters.append_pair("scope", "read:user");
            }
        }
    }
    let mut response = redirect_response(&authorization_url)?;
    let cookie_name = oauth_state_cookie(provider);
    let cookie_path = oauth_cookie_path(env);
    response.headers_mut().append(
        "Set-Cookie",
        &format!(
            "{cookie_name}={state}; HttpOnly; Secure; SameSite={}; Path={cookie_path}; Max-Age=600",
            session_cookie_same_site(env),
        ),
    )?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn finish_oauth(request: Request, env: &Env, provider: OAuthProvider) -> Result<Response> {
    if request.method() != Method::Get {
        return Response::error("method not allowed", 405);
    }
    let callback = match request.query::<OAuthCallback>() {
        Ok(callback) => callback,
        Err(_) => return oauth_failure_redirect(env, None),
    };
    let Some(state) = callback.state.as_deref() else {
        return oauth_failure_redirect(env, None);
    };
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => return oauth_failure_redirect(env, None),
    };
    let state_hash = hash_token(state);
    let hash = worker::D1Type::Text(&state_hash);
    let provider_name = worker::D1Type::Text(provider.name());
    let state_record = match database
        .prepare("SELECT provider, code_verifier, coalesce(terms_version, '') AS terms_version, return_origin, return_path, client_type, mobile_app, link_account_id FROM forum_oauth_states WHERE state_hash = ?1 AND provider = ?2 AND expires_at > CURRENT_TIMESTAMP")
        .bind_refs([&hash, &provider_name])?
        .first::<OAuthStateRecord>(None)
        .await
    {
        Ok(record) => record,
        Err(_) => return oauth_failure_redirect(env, None),
    };
    let Some(state_record) = state_record else {
        return oauth_failure_redirect(env, None);
    };
    if callback.error.is_some() {
        worker::console_warn!("OAuth {} authorization declined or failed", provider.name());
        return oauth_state_failure(env, &state_record);
    }
    let Some(code) = callback.code.as_deref() else {
        return oauth_state_failure(env, &state_record);
    };
    let cookie_name = oauth_state_cookie(provider);
    let Some(cookie_state) = cookie_value(&request, cookie_name)? else {
        return oauth_state_failure(env, &state_record);
    };
    if !constant_time_eq(state.as_bytes(), cookie_state.as_bytes()) {
        return oauth_state_failure(env, &state_record);
    }
    if state_record.provider != provider.name() {
        return oauth_state_failure(env, &state_record);
    }
    if !state_record.terms_version.is_empty() && state_record.terms_version != CURRENT_TERMS_VERSION
    {
        return oauth_state_failure(env, &state_record);
    }
    if database
        .prepare("DELETE FROM forum_oauth_states WHERE state_hash = ?1")
        .bind_refs([&hash])?
        .run()
        .await
        .is_err()
    {
        return oauth_state_failure(env, &state_record);
    }

    let profile = match exchange_oauth_code(env, provider, code, &state_record.code_verifier).await
    {
        Ok(profile) => profile,
        Err(_) => {
            worker::console_warn!("OAuth {} exchange or profile failed", provider.name());
            return oauth_state_failure(env, &state_record);
        }
    };
    let provider_name = worker::D1Type::Text(provider.name());
    let subject = worker::D1Type::Text(&profile.0);
    let existing = database
        .prepare(
            "SELECT account_id FROM account_oauth_identities WHERE provider = ?1 AND subject = ?2",
        )
        .bind_refs([&provider_name, &subject])?
        .first::<String>(Some("account_id"))
        .await?;
    let account_id = if let Some(link_id) = state_record.link_account_id.as_deref() {
        let Some(user) = authenticated_user(&request, env).await? else {
            return oauth_state_failure(env, &state_record);
        };
        if !user.active
            || user.account.id != link_id
            || existing.as_deref().is_some_and(|id| id != link_id)
        {
            return oauth_state_failure(env, &state_record);
        }
        let account = worker::D1Type::Text(link_id);
        if database.prepare("INSERT OR IGNORE INTO account_oauth_identities (provider, subject, account_id) VALUES (?1, ?2, ?3)")
            .bind_refs([&provider_name, &subject, &account])?.run().await.is_err() {
            return oauth_state_failure(env, &state_record);
        }
        let owner = database.prepare("SELECT account_id FROM account_oauth_identities WHERE provider = ?1 AND subject = ?2")
            .bind_refs([&provider_name, &subject])?.first::<String>(Some("account_id")).await?;
        if owner.as_deref() != Some(link_id) {
            return oauth_state_failure(env, &state_record);
        }
        link_id.to_owned()
    } else if let Some(id) = existing {
        let account = worker::D1Type::Text(&id);
        // O provedor confirmou a identidade. Reative apenas a suspensão voluntária.
        account_lifecycle::reactivate_after_login(env, &id).await?;
        let active = database
            .prepare("SELECT id FROM forum_accounts WHERE id = ?1 AND status = 'active'")
            .bind_refs([&account])?
            .first::<String>(Some("id"))
            .await?;
        if active.is_none() {
            return oauth_state_failure(env, &state_record);
        }
        id
    } else if state_record.terms_version.is_empty() {
        return oauth_failure_redirect_reason(env, Some(&state_record.return_origin), "unlinked");
    } else {
        let id = match persist_provider_account(
            &database,
            provider,
            profile.clone(),
            &state_record.terms_version,
        )
        .await
        {
            Ok(id) => id,
            Err(_) => return oauth_state_failure(env, &state_record),
        };
        let account = worker::D1Type::Text(&id);
        database.prepare("INSERT OR IGNORE INTO account_oauth_identities (provider, subject, account_id) VALUES (?1, ?2, ?3)")
            .bind_refs([&provider_name, &subject, &account])?.run().await?;
        let owner = database.prepare("SELECT account_id FROM account_oauth_identities WHERE provider = ?1 AND subject = ?2")
            .bind_refs([&provider_name, &subject])?.first::<String>(Some("account_id")).await?;
        if owner.as_deref() != Some(&id) {
            return oauth_state_failure(env, &state_record);
        }
        id
    };
    let mut response = if state_record.client_type == "mobile" {
        let code = new_token();
        let code_hash = hash_token(&code);
        let hash = worker::D1Type::Text(&code_hash);
        let account = worker::D1Type::Text(&account_id);
        if database
            .prepare("INSERT INTO forum_mobile_auth_codes (code_hash, account_id, expires_at) VALUES (?1, ?2, datetime('now', '+2 minutes'))")
            .bind_refs([&hash, &account])?
            .run()
            .await
            .is_err()
        {
            return oauth_failure_redirect(env, Some(&state_record.return_origin));
        }
        let scheme = mobile_auth_scheme(state_record.mobile_app.as_deref());
        let mut redirect =
            match worker::Url::parse(&format!("{scheme}://auth/callback?code={code}")) {
                Ok(url) => url,
                Err(_) => return Response::error("autenticação móvel indisponível", 503),
            };
        redirect.set_fragment(None);
        redirect_response(&redirect)?
    } else {
        let session_token = new_token();
        let csrf_token = new_token();
        if create_session(&database, &account_id, &session_token, &csrf_token)
            .await
            .is_err()
        {
            return oauth_failure_redirect(env, Some(&state_record.return_origin));
        }
        let mut redirect = match worker::Url::parse(&state_record.return_origin) {
            Ok(mut url) => {
                url.set_path(&state_record.return_path);
                url.query_pairs_mut().append_pair(
                    "auth",
                    if state_record.link_account_id.is_some() {
                        "linked"
                    } else {
                        "success"
                    },
                );
                url
            }
            Err(_) => return Response::error("autenticação não configurada", 503),
        };
        redirect.set_fragment(None);
        let mut response = redirect_response(&redirect)?;
        set_session_cookie(&mut response, env, &session_token, SESSION_SECONDS)?;
        response
    };
    let oauth_cookie_path = oauth_cookie_path(env);
    response.headers_mut().append(
        "Set-Cookie",
        &format!(
            "{cookie_name}=; HttpOnly; Secure; SameSite={}; Path={oauth_cookie_path}; Max-Age=0",
            session_cookie_same_site(env),
        ),
    )?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

// Emite um código de uso único para a sessão autenticada no navegador do aplicativo.
async fn authorize_mobile_social(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) if user.active => user,
        _ => return api_error(origin.as_deref(), 401, "UNAUTHENTICATED", "entre na conta"),
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(origin.as_deref(), 403, "CSRF_INVALID", "sessão inválida");
    }
    let code = new_token();
    let hash = hash_token(&code);
    env.d1("DB")?.prepare("INSERT INTO forum_mobile_auth_codes (code_hash, account_id, expires_at) VALUES (?1, ?2, datetime('now', '+2 minutes'))")
        .bind_refs([&worker::D1Type::Text(&hash), &worker::D1Type::Text(&user.account.id)])?.run().await?;
    let mut response = Response::from_json(&serde_json::json!({"code": code}))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_mobile_auth_exchange(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 1024 {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_INPUT",
            "código de autenticação inválido",
        );
    }
    let input = match serde_json::from_slice::<MobileAuthExchangeInput>(&body) {
        Ok(input) if (32..=128).contains(&input.code.len()) => input,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "código de autenticação inválido",
            );
        }
    };
    let database = env.d1("DB")?;
    let hashed_code = hash_token(&input.code);
    let code_hash = worker::D1Type::Text(&hashed_code);
    let account_id = database
        .prepare("DELETE FROM forum_mobile_auth_codes WHERE code_hash = ?1 AND expires_at > CURRENT_TIMESTAMP RETURNING account_id")
        .bind_refs([&code_hash])?
        .first::<String>(Some("account_id"))
        .await?;
    let Some(account_id) = account_id else {
        return api_error(
            origin.as_deref(),
            401,
            "MOBILE_CODE_INVALID",
            "código expirado ou já utilizado",
        );
    };
    let account_param = worker::D1Type::Text(&account_id);
    let Some(account) = database
        .prepare("SELECT id, display_name, avatar_url, status FROM forum_accounts WHERE id = ?1")
        .bind_refs([&account_param])?
        .first::<MobileAccountRow>(None)
        .await?
        .filter(|account| account.status == "active")
    else {
        return api_error(
            origin.as_deref(),
            401,
            "ACCOUNT_INACTIVE",
            "conta indisponível",
        );
    };
    let (roles, _) = account_roles_and_permissions(&database, &account.id).await?;
    let session_token = new_token();
    let csrf_token = new_token();
    create_session(&database, &account.id, &session_token, &csrf_token).await?;
    let mut response = Response::from_json(&SessionResponse {
        account: Some(SessionAccount {
            id: account.id,
            display_name: account.display_name,
            avatar_url: account.avatar_url,
            active: true,
            roles,
        }),
        csrf_token: Some(csrf_token),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    set_session_cookie(&mut response, env, &session_token, SESSION_SECONDS)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn exchange_oauth_code(
    env: &Env,
    provider: OAuthProvider,
    code: &str,
    verifier: &str,
) -> Result<(String, String, Option<String>)> {
    let (client_id_key, secret_key) = match provider {
        OAuthProvider::Google => ("GOOGLE_OAUTH_CLIENT_ID", "GOOGLE_OAUTH_CLIENT_SECRET"),
        OAuthProvider::Github => ("GITHUB_OAUTH_CLIENT_ID", "GITHUB_OAUTH_CLIENT_SECRET"),
    };
    let client_id = env.var(client_id_key)?.to_string();
    let client_secret = env.secret(secret_key)?.to_string();
    let api_base = configured_base_url(env, "PUBLIC_API_URL")?;
    let redirect_uri = format!("{api_base}/auth/{}/callback", provider.name());
    let token_endpoint = match provider {
        OAuthProvider::Google => "https://oauth2.googleapis.com/token",
        OAuthProvider::Github => "https://github.com/login/oauth/access_token",
    };
    let mut form_url = worker::Url::parse("https://localhost")
        .map_err(|_| worker::Error::RustError("OAuth URL inválida".to_owned()))?;
    {
        let mut form = form_url.query_pairs_mut();
        form.append_pair("client_id", &client_id)
            .append_pair("client_secret", &client_secret)
            .append_pair("code", code)
            .append_pair("code_verifier", verifier)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("grant_type", "authorization_code");
    }
    let body = form_url.query().unwrap_or_default().to_owned();
    let headers = worker::Headers::new();
    headers.set("Accept", "application/json")?;
    headers.set("Content-Type", "application/x-www-form-urlencoded")?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(worker::wasm_bindgen::JsValue::from_str(&body)));
    let token_request = Request::new_with_init(token_endpoint, &init)?;
    let mut token_response = worker::Fetch::Request(token_request).send().await?;
    if !(200..300).contains(&token_response.status_code()) {
        worker::console_warn!(
            "OAuth {} token endpoint status {}",
            provider.name(),
            token_response.status_code()
        );
        return Err(worker::Error::RustError(
            "OAuth token exchange failed".to_owned(),
        ));
    }
    let token = token_response.json::<OAuthTokenResponse>().await?;
    let (profile_endpoint, user_agent) = match provider {
        OAuthProvider::Google => ("https://openidconnect.googleapis.com/v1/userinfo", None),
        OAuthProvider::Github => (
            "https://api.github.com/user",
            Some("BaudeDeBerriesSocial/1.0"),
        ),
    };
    let profile_headers = worker::Headers::new();
    profile_headers.set("Accept", "application/json")?;
    profile_headers.set("Authorization", &format!("Bearer {}", token.access_token))?;
    if let Some(user_agent) = user_agent {
        profile_headers.set("User-Agent", user_agent)?;
    }
    let mut profile_init = worker::RequestInit::new();
    profile_init.with_headers(profile_headers);
    let profile_request = Request::new_with_init(profile_endpoint, &profile_init)?;
    let mut profile_response = worker::Fetch::Request(profile_request).send().await?;
    if !(200..300).contains(&profile_response.status_code()) {
        worker::console_warn!(
            "OAuth {} profile endpoint status {}",
            provider.name(),
            profile_response.status_code()
        );
        return Err(worker::Error::RustError(
            "OAuth user profile request failed".to_owned(),
        ));
    }
    match provider {
        OAuthProvider::Google => {
            let profile = profile_response.json::<GoogleProfile>().await?;
            let name = profile.name.unwrap_or_else(|| "Google member".to_owned());
            Ok((profile.sub, name, profile.picture))
        }
        OAuthProvider::Github => {
            let profile = profile_response.json::<GithubProfile>().await?;
            let name = profile.name.unwrap_or(profile.login);
            Ok((profile.id.to_string(), name, profile.avatar_url))
        }
    }
}

async fn persist_provider_account(
    database: &worker::D1Database,
    provider: OAuthProvider,
    identity: (String, String, Option<String>),
    terms_version: &str,
) -> Result<String> {
    let (subject, display_name, avatar_url) = identity;
    let subject = if subject.len() <= 255 && !subject.is_empty() {
        subject
    } else {
        return Err(worker::Error::RustError(
            "OAuth subject inválido".to_owned(),
        ));
    };
    let display_name = normalize_display_name(&display_name)
        .ok_or_else(|| worker::Error::RustError("OAuth display name inválido".to_owned()))?;
    let avatar_url = avatar_url.and_then(|value| normalize_avatar_url(&value));
    let account_id = uuid::Uuid::new_v4().to_string();
    let id = worker::D1Type::Text(&account_id);
    let provider_name = worker::D1Type::Text(provider.name());
    let provider_subject = worker::D1Type::Text(&subject);
    let name = worker::D1Type::Text(&display_name);
    let avatar = worker::D1Type::Text(avatar_url.as_deref().unwrap_or(""));
    let terms_version = worker::D1Type::Text(terms_version);
    database
        .prepare("INSERT INTO forum_accounts (id, provider, provider_subject, display_name, avatar_url, age_attested_at, terms_version, terms_accepted_at, handle) VALUES (?1, ?2, ?3, ?4, NULLIF(?5, ''), CURRENT_TIMESTAMP, ?6, CURRENT_TIMESTAMP, 'member-' || substr(replace(?1, '-', ''), -12)) ON CONFLICT(provider, provider_subject) DO UPDATE SET display_name = excluded.display_name, avatar_url = excluded.avatar_url, terms_version = excluded.terms_version, terms_accepted_at = CURRENT_TIMESTAMP WHERE forum_accounts.status = 'active'")
        .bind_refs([&id, &provider_name, &provider_subject, &name, &avatar, &terms_version])?
        .run()
        .await?;
    let account = database
        .prepare("SELECT id FROM forum_accounts WHERE provider = ?1 AND provider_subject = ?2 AND status = 'active'")
        .bind_refs([&provider_name, &provider_subject])?
        .first::<String>(Some("id"))
        .await?
        .ok_or_else(|| worker::Error::RustError("OAuth account missing".to_owned()))?;
    assign_site_role(database, &account, SiteRole::Member, "system").await?;
    Ok(account)
}

fn normalize_display_name(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        return None;
    }
    Some(value.chars().take(80).collect())
}

fn normalize_avatar_url(value: &str) -> Option<String> {
    let url = worker::Url::parse(value).ok()?;
    if url.scheme() != "https" || url.username() != "" || url.password().is_some() {
        return None;
    }
    let host = url.host_str()?;
    let allowed = host == "lh3.googleusercontent.com"
        || host == "avatars.githubusercontent.com"
        || host == "github.com";
    allowed.then(|| url.to_string())
}

fn configured_base_url(env: &Env, variable: &str) -> Result<String> {
    let raw = env.var(variable)?.to_string();
    let url = worker::Url::parse(raw.trim())
        .map_err(|_| worker::Error::RustError("OAuth URL inválida".to_owned()))?;
    let preview_prefix = env
        .var("PREVIEW_PATH_PREFIX")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let is_preview = env
        .var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "preview");
    let local = is_local(env)
        && (url.host_str() == Some("localhost") || url.host_str() == Some("127.0.0.1"));
    let preview_path = is_preview
        && variable == "PUBLIC_API_URL"
        && crate::normalize_preview_path(&preview_prefix, &preview_prefix) == Some("/")
        && url.path() == preview_prefix;
    if (url.scheme() != "https" && !(local && url.scheme() == "http"))
        || url.host_str().is_none()
        || url.username() != ""
        || url.password().is_some()
        || (url.path() != "/" && !preview_path)
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(worker::Error::RustError("OAuth URL inválida".to_owned()));
    }
    let origin = url.origin().ascii_serialization();
    Ok(if preview_path {
        format!("{origin}{preview_prefix}")
    } else {
        origin
    })
}

fn site_return_origin(env: &Env, raw_origin: Option<&str>) -> Option<String> {
    let allowed_origins = env.var("ALLOWED_ORIGINS").ok()?.to_string();
    let app_environment = env.var("APP_ENV").ok()?.to_string();
    let production_site_url = env.var("PUBLIC_SITE_URL").ok()?.to_string();
    validate_site_return_origin(
        raw_origin?,
        &allowed_origins,
        &app_environment,
        &production_site_url,
    )
}

fn mobile_auth_scheme(mobile_app: Option<&str>) -> &'static str {
    match mobile_app {
        Some("store") => "baudeberries-store",
        Some("social") => "baudeberries-social",
        _ => "baudeberries",
    }
}

fn session_cookie_same_site(env: &Env) -> &'static str {
    if session_cookie_domain(env).is_some() {
        return "None";
    }
    if env
        .var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "preview")
    {
        "None"
    } else {
        "Lax"
    }
}

fn session_cookie_path(env: &Env) -> String {
    let app_environment = env
        .var("APP_ENV")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let preview_prefix = env
        .var("PREVIEW_PATH_PREFIX")
        .map(|value| value.to_string())
        .unwrap_or_default();
    crate::scoped_cookie_path(&app_environment, &preview_prefix, "/")
}

fn normalized_session_cookie_domain(configured: Option<&str>) -> Option<&'static str> {
    let configured = configured?.trim();
    let normalized = configured.strip_prefix('.').unwrap_or(configured);
    (normalized.eq_ignore_ascii_case("baudeberries.com")
        && !normalized.starts_with('.')
        && !normalized.ends_with('.'))
    .then_some("; Domain=baudeberries.com")
}

fn session_cookie_domain(env: &Env) -> Option<&'static str> {
    let configured = env.var("AUTH_COOKIE_DOMAIN").ok()?;
    normalized_session_cookie_domain(Some(&configured.to_string()))
}

fn session_cookie_header(env: &Env, token: &str, max_age: usize, shared: bool) -> String {
    let path = session_cookie_path(env);
    let domain = if shared {
        session_cookie_domain(env).unwrap_or("")
    } else {
        ""
    };
    format!(
        "{AUTH_COOKIE}={token}; HttpOnly; Secure; SameSite={}; Path={path}; Max-Age={max_age}{domain}",
        session_cookie_same_site(env),
    )
}

fn set_session_cookie(
    response: &mut Response,
    env: &Env,
    token: &str,
    max_age: usize,
) -> Result<()> {
    let shared = session_cookie_domain(env).is_some();
    response.headers_mut().append(
        "Set-Cookie",
        &session_cookie_header(env, token, max_age, shared),
    )?;
    if shared {
        // Remove the previous host-only cookie before the browser stores the parent-domain one.
        response
            .headers_mut()
            .append("Set-Cookie", &session_cookie_header(env, "", 0, false))?;
    }
    Ok(())
}

fn oauth_cookie_path(env: &Env) -> String {
    let app_environment = env
        .var("APP_ENV")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let preview_prefix = env
        .var("PREVIEW_PATH_PREFIX")
        .map(|value| value.to_string())
        .unwrap_or_default();
    crate::scoped_cookie_path(&app_environment, &preview_prefix, "/auth/")
}

fn oauth_state_cookie(provider: OAuthProvider) -> &'static str {
    match provider {
        OAuthProvider::Google => "oauth_google_state",
        OAuthProvider::Github => "oauth_github_state",
    }
}

fn oauth_state_failure(env: &Env, state: &OAuthStateRecord) -> Result<Response> {
    if state.link_account_id.is_some() {
        let origin = site_return_origin(env, Some(&state.return_origin))
            .ok_or_else(|| worker::Error::RustError("Origem OAuth inválida".to_owned()))?;
        let target = worker::Url::parse(&format!("{origin}/dashboard?auth=link_failed"))
            .map_err(|_| worker::Error::RustError("OAuth redirect inválido".to_owned()))?;
        let mut response = redirect_response(&target)?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    oauth_failure_redirect(env, Some(&state.return_origin))
}

fn oauth_failure_redirect(env: &Env, return_origin: Option<&str>) -> Result<Response> {
    oauth_failure_redirect_reason(env, return_origin, "failed")
}

fn oauth_failure_redirect_reason(
    env: &Env,
    return_origin: Option<&str>,
    reason: &str,
) -> Result<Response> {
    let site_base = match return_origin
        .and_then(|origin| site_return_origin(env, Some(origin)))
        .or_else(|| configured_base_url(env, "PUBLIC_SITE_URL").ok())
    {
        Some(url) => url,
        None => return Response::error("autenticação indisponível", 503),
    };
    let target = worker::Url::parse(&format!("{site_base}/login?auth={reason}"))
        .map_err(|_| worker::Error::RustError("OAuth redirect inválido".to_owned()))?;
    let mut response = redirect_response(&target)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn register_email_account(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let allowed = env.var("ALLOWED_ORIGINS")?.to_string();
    if !origin_is_allowed(origin.as_deref(), &allowed) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_cors_response(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 2048 {
        return api_cors_response(
            Response::error("request body too large", 413)?,
            origin.as_deref(),
        );
    }
    let input = match serde_json::from_slice::<EmailRegisterInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_cors_response(Response::error("invalid request", 400)?, origin.as_deref());
        }
    };
    let mobile_app = match input.mobile_app.as_deref() {
        Some("site") => Some("site"),
        Some("store") => Some("store"),
        Some("social") => Some("social"),
        Some(_) => {
            return api_cors_response(
                Response::error("invalid mobile app", 400)?,
                origin.as_deref(),
            );
        }
        None => None,
    };
    let is_mobile = input.mobile || mobile_app.is_some();
    let return_origin = if is_mobile {
        site_return_origin(env, input.return_to.as_deref())
            .or_else(|| configured_base_url(env, "PUBLIC_SITE_URL").ok())
    } else {
        site_return_origin(env, origin.as_deref())
    };
    let Some(return_origin) = return_origin else {
        return api_cors_response(
            Response::error("site origin inválida", 400)?,
            origin.as_deref(),
        );
    };
    if !input.age_confirmed {
        return api_error(
            origin.as_deref(),
            400,
            "AGE_CONFIRMATION_REQUIRED",
            "confirmação de idade necessária",
        );
    }
    if !input.terms_accepted || input.terms_version != CURRENT_TERMS_VERSION {
        return api_error(
            origin.as_deref(),
            400,
            "TERMS_REQUIRED",
            "aceite dos termos necessário",
        );
    }
    let email = match normalize_email(&input.email) {
        Some(email) => email,
        None => {
            return api_cors_response(Response::error("invalid email", 400)?, origin.as_deref());
        }
    };
    let display_name = match normalize_display_name(&input.display_name) {
        Some(name) => name,
        None => return api_cors_response(Response::error("invalid name", 400)?, origin.as_deref()),
    };
    if !(12..=1024).contains(&input.password.len()) || input.password.chars().any(char::is_control)
    {
        return api_cors_response(Response::error("invalid password", 400)?, origin.as_deref());
    }
    if input.confirmation_subject.is_empty()
        || input.confirmation_subject.len() > 160
        || input.confirmation_subject.chars().any(char::is_control)
        || input.confirmation_body.len() > 1000
        || !input.confirmation_body.contains("{verificationUrl}")
    {
        return api_cors_response(
            Response::error("invalid confirmation message", 400)?,
            origin.as_deref(),
        );
    }
    let database = env.d1("DB")?;
    let account_id = uuid::Uuid::new_v4().to_string();
    let id = worker::D1Type::Text(&account_id);
    let provider = worker::D1Type::Text("email");
    let subject = worker::D1Type::Text(&email);
    let public_email = worker::D1Type::Text(&email);
    let name = worker::D1Type::Text(&display_name);
    let password_hash = hash_password(&input.password, &new_token());
    let encoded_hash = worker::D1Type::Text(&password_hash);
    let terms_version = worker::D1Type::Text(&input.terms_version);
    let insert = database.prepare("INSERT INTO forum_accounts (id, provider, provider_subject, email, password_hash, email_verified_at, display_name, avatar_url, age_attested_at, terms_version, terms_accepted_at, handle) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, NULL, CURRENT_TIMESTAMP, ?7, CURRENT_TIMESTAMP, 'member-' || substr(replace(?1, '-', ''), -12)) ON CONFLICT(provider, provider_subject) DO UPDATE SET password_hash = excluded.password_hash, display_name = excluded.display_name, terms_version = excluded.terms_version, terms_accepted_at = CURRENT_TIMESTAMP WHERE forum_accounts.email_verified_at IS NULL")
        .bind_refs([&id, &provider, &subject, &public_email, &encoded_hash, &name, &terms_version])?;
    let insert_result = match insert.run().await {
        Ok(result) => result,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                503,
                "UNAVAILABLE",
                "cadastro indisponível",
            );
        }
    };
    let account_changed = insert_result
        .meta()?
        .and_then(|meta| meta.changes)
        .is_some_and(|changes| changes > 0);
    if !account_changed {
        // Keep the response generic for verified addresses to prevent account enumeration.
        let mut response =
            Response::from_json(&serde_json::json!({"ok": true, "localVerifyUrl": null}))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    assign_site_role(&database, &account_id, SiteRole::Member, "system").await?;
    let token = new_token();
    let token_hash = hash_token(&token);
    let hash = worker::D1Type::Text(&token_hash);
    let address = worker::D1Type::Text(&email);
    database
        .prepare(
            "DELETE FROM forum_email_tokens WHERE email = ?1 OR expires_at <= CURRENT_TIMESTAMP",
        )
        .bind_refs([&address])?
        .run()
        .await?;
    let return_origin_value = worker::D1Type::Text(&return_origin);
    let client_type = worker::D1Type::Text(if is_mobile { "mobile" } else { "web" });
    let mobile_app = worker::D1Type::Text(mobile_app.unwrap_or(""));
    database.prepare("INSERT INTO forum_email_tokens (token_hash, email, display_name, return_origin, expires_at, client_type, mobile_app) VALUES (?1, ?2, ?3, ?4, datetime('now', '+15 minutes'), ?5, NULLIF(?6, ''))")
        .bind_refs([&hash, &address, &name, &return_origin_value, &client_type, &mobile_app])?.run().await?;
    let api_base = configured_base_url(env, "PUBLIC_API_URL")?;
    let mut verify_url = worker::Url::parse(&format!("{api_base}/auth/email/verify"))
        .map_err(|_| worker::Error::RustError("URL de confirmação inválida".to_owned()))?;
    verify_url
        .query_pairs_mut()
        .append_pair("token", &token)
        .append_pair("returnTo", &return_origin);
    let verify_url = verify_url.to_string();
    if is_local(env) {
        let mut response =
            Response::from_json(&serde_json::json!({"ok": true, "localVerifyUrl": verify_url}))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    if send_email_confirmation(
        env,
        &email,
        &verify_url,
        &input.confirmation_subject,
        &input.confirmation_body,
    )
    .await
    .is_err()
    {
        return api_error(
            origin.as_deref(),
            503,
            "EMAIL_DELIVERY_UNAVAILABLE",
            "não foi possível entregar o e-mail de confirmação",
        );
    }
    let mut response =
        Response::from_json(&serde_json::json!({"ok": true, "localVerifyUrl": null}))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn send_email_confirmation(
    env: &Env,
    recipient: &str,
    verify_url: &str,
    subject: &str,
    body_template: &str,
) -> Result<()> {
    let from = env.var("EMAIL_FROM")?.to_string();
    let api_key = env.secret("RESEND_API_KEY")?.to_string();
    let text = body_template.replace("{verificationUrl}", verify_url);
    let html = confirmation_email_html(body_template, verify_url);
    let body = resend_confirmation_payload(&from, recipient, subject, &text, &html);
    send_resend_email(&api_key, &hash_token(verify_url), body).await
}

async fn send_resend_email(
    api_key: &str,
    idempotency_key: &str,
    body: serde_json::Value,
) -> Result<()> {
    let headers = worker::Headers::new();
    headers.set("Accept", "application/json")?;
    headers.set("Authorization", &format!("Bearer {api_key}"))?;
    headers.set("Content-Type", "application/json")?;
    headers.set("Idempotency-Key", idempotency_key)?;
    let mut init = worker::RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(worker::wasm_bindgen::JsValue::from_str(
            &body.to_string(),
        )));
    let request = Request::new_with_init("https://api.resend.com/emails", &init)?;
    let response = worker::Fetch::Request(request).send().await?;
    if !resend_request_succeeded(response.status_code()) {
        return Err(worker::Error::RustError(format!(
            "Resend rejected confirmation with status {}",
            response.status_code()
        )));
    }
    Ok(())
}

async fn login_email_account(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let allowed = env.var("ALLOWED_ORIGINS")?.to_string();
    if !origin_is_allowed(origin.as_deref(), &allowed) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_cors_response(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 2048 {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "corpo acima do limite",
        );
    }
    let input = match serde_json::from_slice::<EmailLoginInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "credenciais inválidas",
            );
        }
    };
    let Some(email) = normalize_email(&input.email) else {
        return api_error(
            origin.as_deref(),
            401,
            "INVALID_CREDENTIALS",
            "e-mail ou senha inválidos",
        );
    };
    if !(12..=1024).contains(&input.password.len()) {
        return api_error(
            origin.as_deref(),
            401,
            "INVALID_CREDENTIALS",
            "e-mail ou senha inválidos",
        );
    }
    let database = env.d1("DB")?;
    let provider = worker::D1Type::Text("email");
    let subject = worker::D1Type::Text(&email);
    let account = database.prepare("SELECT id, display_name, avatar_url, password_hash, email_verified_at, status FROM forum_accounts WHERE provider = ?1 AND provider_subject = ?2")
        .bind_refs([&provider, &subject])?.first::<EmailCredentialRecord>(None).await?;
    let Some(account) = account else {
        return api_error(
            origin.as_deref(),
            401,
            "INVALID_CREDENTIALS",
            "e-mail ou senha inválidos",
        );
    };
    if (account.status != "active" && account.status != "suspended")
        || account.email_verified_at.is_none()
        || !account
            .password_hash
            .as_deref()
            .is_some_and(|hash| verify_password(&input.password, hash))
    {
        return api_error(
            origin.as_deref(),
            401,
            "INVALID_CREDENTIALS",
            "e-mail ou senha inválidos",
        );
    }
    if account.status == "suspended"
        && !account_lifecycle::reactivate_after_login(env, &account.id).await?
    {
        return api_error(
            origin.as_deref(),
            401,
            "INVALID_CREDENTIALS",
            "e-mail ou senha inválidos",
        );
    }
    ozone_signatures::record(&request, env, &account.id).await;
    let (roles, _permissions) = account_roles_and_permissions(&database, &account.id).await?;
    let session_token = new_token();
    let csrf_token = new_token();
    create_session(&database, &account.id, &session_token, &csrf_token).await?;
    let mut response = Response::from_json(&SessionResponse {
        account: Some(SessionAccount {
            id: account.id,
            display_name: account.display_name,
            avatar_url: account.avatar_url,
            active: true,
            roles,
        }),
        csrf_token: Some(csrf_token),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    set_session_cookie(&mut response, env, &session_token, SESSION_SECONDS)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn verify_email_login(request: Request, env: &Env) -> Result<Response> {
    if request.method() != Method::Get {
        return Response::error("method not allowed", 405);
    }
    let query = request
        .query::<EmailVerifyQuery>()
        .unwrap_or(EmailVerifyQuery {
            token: None,
            return_to: None,
        });
    let requested_return_origin = site_return_origin(env, query.return_to.as_deref());
    let Some(token) = query
        .token
        .filter(|value| value.len() >= 32 && value.len() <= 128)
    else {
        return oauth_failure_redirect(env, None);
    };
    let database = env.d1("DB")?;
    let token_hash = hash_token(&token);
    let hash = worker::D1Type::Text(&token_hash);
    let verification = database.prepare("SELECT email, return_origin, client_type, mobile_app FROM forum_email_tokens WHERE token_hash = ?1 AND expires_at > CURRENT_TIMESTAMP")
        .bind_refs([&hash])?.first::<EmailVerificationRecord>(None).await?;
    let Some(verification) = verification else {
        return oauth_failure_redirect(env, requested_return_origin.as_deref());
    };
    let delete_result = database
        .prepare("DELETE FROM forum_email_tokens WHERE token_hash = ?1 AND expires_at > CURRENT_TIMESTAMP")
        .bind_refs([&hash])?
        .run()
        .await?;
    if !delete_result
        .meta()?
        .and_then(|meta| meta.changes)
        .is_some_and(|changes| changes == 1)
    {
        return oauth_failure_redirect(env, Some(&verification.return_origin));
    }
    let email = verification.email;
    let email_value = worker::D1Type::Text(&email);
    database.prepare("UPDATE forum_accounts SET email_verified_at = CURRENT_TIMESTAMP WHERE provider = 'email' AND provider_subject = ?1 AND email_verified_at IS NULL")
        .bind_refs([&email_value])?.run().await?;
    if let Some(admin_email) = configured_site_admin_email(env)
        && email.eq_ignore_ascii_case(&admin_email)
    {
        let account_id = database
                .prepare("SELECT id FROM forum_accounts WHERE provider = 'email' AND provider_subject = ?1 AND email_verified_at IS NOT NULL")
                .bind_refs([&email_value])?
                .first::<String>(Some("id"))
                .await?;
        if let Some(account_id) = account_id {
            assign_site_role(
                &database,
                &account_id,
                SiteRole::SiteAdmin,
                "bootstrap_secret",
            )
            .await?;
        }
    }
    let account = database
        .prepare("SELECT id, status FROM forum_accounts WHERE provider = 'email' AND provider_subject = ?1 AND email_verified_at IS NOT NULL")
        .bind_refs([&email_value])?
        .first::<VerifiedEmailAccountRecord>(None)
        .await?;
    let Some(account) = account.filter(|account| account.status == "active") else {
        return oauth_failure_redirect(env, Some(&verification.return_origin));
    };
    if account_roles_and_permissions(&database, &account.id)
        .await
        .is_err()
    {
        return oauth_failure_redirect(env, Some(&verification.return_origin));
    }
    if verification.client_type == "mobile" {
        let code = new_token();
        let code_hash = hash_token(&code);
        let account_id = worker::D1Type::Text(&account.id);
        let hashed_code = worker::D1Type::Text(&code_hash);
        if database.prepare("INSERT INTO forum_mobile_auth_codes (code_hash, account_id, expires_at) VALUES (?1, ?2, datetime('now', '+2 minutes'))")
            .bind_refs([&hashed_code, &account_id])?.run().await.is_err()
        {
            return oauth_failure_redirect(env, Some(&verification.return_origin));
        }
        let scheme = mobile_auth_scheme(verification.mobile_app.as_deref());
        let target =
            worker::Url::parse(&format!("{scheme}://auth/callback?code={code}")).map_err(|_| {
                worker::Error::RustError("URL de autenticação móvel inválida".to_owned())
            })?;
        let mut response = redirect_response(&target)?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    let session_token = new_token();
    let csrf_token = new_token();
    if create_session(&database, &account.id, &session_token, &csrf_token)
        .await
        .is_err()
    {
        return oauth_failure_redirect(env, Some(&verification.return_origin));
    }
    let site_base = site_return_origin(env, Some(&verification.return_origin))
        .or_else(|| configured_base_url(env, "PUBLIC_SITE_URL").ok())
        .ok_or_else(|| worker::Error::RustError("URL de site inválida".to_owned()))?;
    let target = worker::Url::parse(&format!("{site_base}/login?email=verified"))
        .map_err(|_| worker::Error::RustError("URL inválida".to_owned()))?;
    let mut response = redirect_response(&target)?;
    set_session_cookie(&mut response, env, &session_token, SESSION_SECONDS)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

fn configured_site_admin_email(env: &Env) -> Option<String> {
    env.secret("SITE_ADMIN_EMAIL")
        .map(|secret| secret.to_string())
        .ok()
        .or_else(|| {
            env.var("SITE_ADMIN_EMAIL")
                .map(|value| value.to_string())
                .ok()
        })
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty())
}

async fn handle_local_test_session(mut request: Request, env: &Env) -> Result<Response> {
    if !is_local(env) {
        return Response::error("not found", 404);
    }
    let origin = request.headers().get("Origin")?;
    let allowed_origins = env
        .var("ALLOWED_ORIGINS")
        .map(|value| value.to_string())
        .unwrap_or_default();
    if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_cors_response(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }
    let body = request.bytes().await?;
    if body.len() > 256 {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "corpo acima do limite",
        );
    }
    let input = match serde_json::from_slice::<LocalSessionInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "conta de teste inválida",
            );
        }
    };
    let (subject, account_id, display_name, role) = match input.account.as_str() {
        "alice" => (
            "local:alice",
            "00000000-0000-4000-8000-000000000101",
            "Alice Teste",
            SiteRole::Member,
        ),
        "bob" => (
            "local:bob",
            "00000000-0000-4000-8000-000000000102",
            "Beto Teste",
            SiteRole::Member,
        ),
        "admin" => (
            "local:admin",
            "00000000-0000-4000-8000-000000000103",
            "Admin Teste",
            SiteRole::SiteAdmin,
        ),
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "conta de teste inválida",
            );
        }
    };
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let values = [
        worker::D1Type::Text(account_id),
        worker::D1Type::Text(subject),
        worker::D1Type::Text(display_name),
    ];
    let statement = database
        .prepare("INSERT INTO forum_accounts (id, provider, provider_subject, display_name, age_attested_at, handle) VALUES (?1, 'local', ?2, ?3, CURRENT_TIMESTAMP, 'member-' || substr(replace(?1, '-', ''), -12)) ON CONFLICT(provider, provider_subject) DO UPDATE SET display_name = excluded.display_name")
        .bind_refs(values.iter());
    let Ok(statement) = statement else {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "serviço indisponível",
        );
    };
    if statement.run().await.is_err() {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "serviço indisponível",
        );
    }
    if assign_site_role(&database, account_id, SiteRole::Member, "system")
        .await
        .is_err()
        || (role != SiteRole::Member
            && assign_site_role(&database, account_id, role, "system")
                .await
                .is_err())
    {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "serviço indisponível",
        );
    }
    let (roles, _permissions) = match account_roles_and_permissions(&database, account_id).await {
        Ok(authority) => authority,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let session_token = new_token();
    let csrf_token = new_token();
    if create_session(&database, account_id, &session_token, &csrf_token)
        .await
        .is_err()
    {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "serviço indisponível",
        );
    }
    let mut response = Response::from_json(&SessionResponse {
        account: Some(SessionAccount {
            id: account_id.to_owned(),
            display_name: display_name.to_owned(),
            avatar_url: None,
            active: true,
            roles,
        }),
        csrf_token: Some(csrf_token),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    set_session_cookie(&mut response, env, &session_token, SESSION_SECONDS)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_auth_session(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let allowed_origins = env
        .var("ALLOWED_ORIGINS")
        .map(|value| value.to_string())
        .unwrap_or_default();
    if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_cors_response(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = authenticated_user(&request, env).await.unwrap_or_default();
    let mut response = Response::from_json(&SessionResponse {
        account: user.as_ref().map(|value| value.account.clone()),
        csrf_token: user.map(|value| value.csrf_token),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_create_app_password(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "entre na sua conta",
        );
    };
    if !user.active {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 2048 {
        return api_error(
            origin.as_deref(),
            413,
            "InvalidRequest",
            "requisição acima do limite",
        );
    }
    let input = match serde_json::from_slice::<AtprotoCreateAppPasswordInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "senha de aplicativo inválida",
            );
        }
    };
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "o nome deve ter de 1 a 100 caracteres",
        );
    }
    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&user.account.id);
    let name_value = worker::D1Type::Text(name);
    let already_exists = database
        .prepare("SELECT id FROM atproto_app_passwords WHERE account_id = ?1 AND name = ?2 AND revoked_at IS NULL")
        .bind_refs([&account, &name_value])?
        .first::<String>(Some("id"))
        .await?
        .is_some();
    if already_exists {
        return api_error(
            origin.as_deref(),
            409,
            "AppPasswordAlreadyExists",
            "já existe uma senha ativa com esse nome",
        );
    }
    let password = new_token();
    let password_hash = hash_token(&password);
    let password_hash_value = worker::D1Type::Text(&password_hash);
    let id = worker::D1Type::Text(&uuid::Uuid::new_v4().to_string());
    let privileged = worker::D1Type::Integer(i32::from(input.privileged.unwrap_or(false)));
    if database
        .prepare("INSERT INTO atproto_app_passwords (id, account_id, name, password_hash, privileged) VALUES (?1, ?2, ?3, ?4, ?5)")
        .bind_refs([&id, &account, &name_value, &password_hash_value, &privileged])?
        .run()
        .await
        .is_err()
    {
        return api_error(origin.as_deref(), 409, "AppPasswordAlreadyExists", "não foi possível criar a senha de aplicativo");
    }
    let created_at = database
        .prepare("SELECT created_at FROM atproto_app_passwords WHERE id = ?1")
        .bind_refs([&id])?
        .first::<String>(Some("created_at"))
        .await?
        .unwrap_or_default();
    let mut response = Response::from_json(&serde_json::json!({
        "name": name,
        "password": password,
        "createdAt": created_at,
        "privileged": input.privileged.unwrap_or(false),
    }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_list_app_passwords(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "entre na sua conta",
        );
    };
    if !user.active {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&user.account.id);
    let passwords = database
        .prepare("SELECT name, created_at, privileged FROM atproto_app_passwords WHERE account_id = ?1 AND revoked_at IS NULL ORDER BY created_at DESC, id")
        .bind_refs([&account])?
        .all()
        .await?
        .results::<AtprotoAppPasswordRow>()?
        .into_iter()
        .map(|row| AtprotoAppPasswordRecord {
            name: row.name,
            created_at: row.created_at,
            privileged: row.privileged > 0,
        })
        .collect::<Vec<_>>();
    let mut response = Response::from_json(&serde_json::json!({ "passwords": passwords }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_revoke_app_password(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "entre na sua conta",
        );
    };
    if !user.active {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 1024 {
        return api_error(
            origin.as_deref(),
            413,
            "InvalidRequest",
            "requisição acima do limite",
        );
    }
    let input = match serde_json::from_slice::<AtprotoRevokeAppPasswordInput>(&body) {
        Ok(input) => input,
        Err(_) => return api_error(origin.as_deref(), 400, "InvalidRequest", "nome inválido"),
    };
    let name = worker::D1Type::Text(input.name.trim());
    let account = worker::D1Type::Text(&user.account.id);
    let database = env.d1("DB")?;
    let result = database
        .prepare("UPDATE atproto_app_passwords SET revoked_at = CURRENT_TIMESTAMP WHERE account_id = ?1 AND name = ?2 AND revoked_at IS NULL")
        .bind_refs([&account, &name])?
        .run()
        .await?;
    if result.meta()?.and_then(|meta| meta.changes).unwrap_or(0) == 0 {
        return api_error(
            origin.as_deref(),
            404,
            "AppPasswordNotFound",
            "senha de aplicativo não encontrada",
        );
    }
    let mut response = Response::empty()?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_describe_server(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let mut response = Response::from_json(&serde_json::json!({
        "did": "did:web:api.baudeberries.com",
        "availableUserDomains": [".social.baudeberries.com"],
        "inviteCodeRequired": false,
        "phoneVerificationRequired": false,
        "blobUploadLimit": MAX_SOCIAL_MEDIA_BYTES,
        "links": {
            "privacyPolicy": "https://www.baudeberries.com/privacy",
            "termsOfService": "https://www.baudeberries.com/terms",
        },
        "contact": { "email": "contato@baudeberries.com" },
    }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "public, max-age=300")?;
    Ok(response)
}

async fn handle_atproto_resolve_identity(
    request: Request,
    env: &Env,
    operation: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoIdentityQuery>() {
        Ok(query) => query,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "identificador obrigatório",
            );
        }
    };
    let identifier = match operation {
        "handle" => query.handle,
        "did" => query.did,
        _ => query.identifier,
    }
    .filter(|value| !value.trim().is_empty() && value.len() <= 320)
    .ok_or_else(|| worker::Error::RustError("missing identity query parameter".to_owned()));
    let identifier = match identifier {
        Ok(value) => value,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "identificador obrigatório",
            );
        }
    };
    resolve_atproto_identity(env, origin.as_deref(), operation, &identifier).await
}

async fn handle_atproto_refresh_identity(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let o = origin.as_deref();
    if !request_origin_allowed(o, env) {
        return api_error(o, 403, "ORIGIN_NOT_ALLOWED", "origem não permitida");
    }
    if request.method() == Method::Options {
        return api_preflight(o, "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(o, 405, "METHOD_NOT_ALLOWED", "método não permitido");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(o, 429, "RateLimitExceeded", "limite excedido");
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 2048 {
        return api_error(o, 400, "InvalidRequest", "requisição inválida");
    }
    let Ok(input): std::result::Result<serde_json::Value, _> = serde_json::from_slice(&bytes)
    else {
        return api_error(o, 400, "InvalidRequest", "requisição inválida");
    };
    let Some(identifier) = input["identifier"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 320 && !s.contains(char::is_whitespace))
    else {
        return api_error(o, 400, "InvalidRequest", "identificador inválido");
    };
    resolve_atproto_identity(env, o, "identity", identifier).await
}

async fn resolve_atproto_identity(
    env: &Env,
    origin: Option<&str>,
    operation: &str,
    identifier: &str,
) -> Result<Response> {
    if operation == "did" && identifier == "did:web:api.baudeberries.com" {
        let mut response =
            Response::from_json(&serde_json::json!({ "didDoc": atproto_pds_did_document(env)? }))?;
        api_cors_headers(&mut response, origin)?;
        response
            .headers_mut()
            .set("Cache-Control", "public, max-age=300")?;
        return Ok(response);
    }
    let lookup = if operation == "did" || identifier.starts_with("did:") {
        identifier.trim().to_owned()
    } else {
        protocol_handle_identifier(identifier)
    };
    let lookup_param = worker::D1Type::Text(&lookup);
    let account = env
        .d1("DB")?
        .prepare("SELECT id, atproto_did, handle, display_name, avatar_url, bio, strftime('%Y-%m-%dT%H:%M:%fZ', created_at) AS created_at FROM forum_accounts WHERE (id = ?1 OR atproto_did = ?1 OR handle = ?1) AND status = 'active' LIMIT 1")
        .bind_refs([&lookup_param])?
        .first::<AtprotoGraphSubjectRow>(None)
        .await?;
    if account.is_none()
        && let Some((did, handle, doc)) =
            atproto_federation::resolve_identity(identifier.trim()).await
    {
        let body = match operation {
            "handle" if handle == "handle.invalid" => {
                return api_error(origin, 400, "HandleNotFound", "handle não encontrado");
            }
            "handle" => serde_json::json!({ "did": did }),
            "did" => serde_json::json!({ "didDoc": doc }),
            _ => serde_json::json!({ "did": did, "handle": handle, "didDoc": doc }),
        };
        return api_cors_response(Response::from_json(&body)?, origin);
    }
    let Some(account) = account else {
        let (code, message) = if operation == "did" {
            ("DidNotFound", "DID não encontrado")
        } else {
            ("HandleNotFound", "handle não encontrado")
        };
        return api_error(origin, 400, code, message);
    };
    let handle = format!("{}.social.baudeberries.com", account.handle);
    let did_doc = match atproto_account_did_document(env, &account.atproto_did, &handle) {
        Ok(document) => document,
        Err(_) => {
            return api_error(
                origin,
                503,
                "ServerUnavailable",
                "identidade AT Protocol indisponível",
            );
        }
    };
    let body = match operation {
        "handle" => serde_json::json!({ "did": account.atproto_did }),
        "did" => serde_json::json!({ "didDoc": did_doc }),
        _ => serde_json::json!({ "did": account.atproto_did, "handle": handle, "didDoc": did_doc }),
    };
    let mut response = Response::from_json(&body)?;
    api_cors_headers(&mut response, origin)?;
    response
        .headers_mut()
        .set("Cache-Control", "public, max-age=300")?;
    Ok(response)
}

fn atproto_pds_did_document(env: &Env) -> Result<serde_json::Value> {
    let key = moderation_labels::key(env)?;
    Ok(serde_json::json!({
        "@context": ["https://www.w3.org/ns/did/v1"],
        "id": "did:web:api.baudeberries.com",
        "verificationMethod": [{
          "id":"did:web:api.baudeberries.com#atproto_label", "type":"Multikey",
          "controller":"did:web:api.baudeberries.com", "publicKeyMultibase":repository_public_key_multibase(&key)
        }],
        "service": [{
            "id": "#atproto_pds",
            "type": "AtprotoPersonalDataServer",
            "serviceEndpoint": "https://api.baudeberries.com",
        },{
            "id":"#atproto_labeler","type":"AtprotoLabeler","serviceEndpoint":"https://api.baudeberries.com"
        }]
    }))
}

fn atproto_account_did_document(env: &Env, did: &str, handle: &str) -> Result<serde_json::Value> {
    let key = atproto_repository_signing_key(env, did)?;
    let public_key = repository_public_key_multibase(&key);
    let kem = crate::atproto_space_kem::public_did(&atproto_space_kem_key(env, did)?.public_key());
    let kem_multibase = kem.strip_prefix("did:key:").unwrap_or(&kem);
    Ok(serde_json::json!({
        "@context": ["https://www.w3.org/ns/did/v1"],
        "id": did,
        "alsoKnownAs": [format!("at://{handle}")],
        "verificationMethod": [{
            "id": format!("{did}#atproto"),
            "type": "Multikey",
            "controller": did,
            "publicKeyMultibase": public_key,
        }, {
            "id": format!("{did}#atproto_kem"),
            "type": "Multikey",
            "controller": did,
            "publicKeyMultibase": kem_multibase,
        }],
        "service": [{
            "id": "#atproto_pds",
            "type": "AtprotoPersonalDataServer",
            "serviceEndpoint": "https://api.baudeberries.com",
        }],
    }))
}

async fn handle_atproto_create_session(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RateLimitExceeded",
            "limite de requisições excedido",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 4096 {
        return api_error(
            origin.as_deref(),
            413,
            "InvalidRequest",
            "requisição acima do limite",
        );
    }
    let input = match serde_json::from_slice::<AtprotoCreateSessionInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "credenciais inválidas",
            );
        }
    };
    if input
        .auth_factor_token
        .as_ref()
        .is_some_and(|token| token.len() > 256)
        || input.allow_takendown.unwrap_or(false)
    {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "não foi possível autenticar a conta",
        );
    }
    let identifier = input.identifier.trim();
    let identifier_handle = protocol_handle_identifier(identifier);
    let normalized_email = normalize_email(identifier);
    let database = env.d1("DB")?;
    let identifier_id = worker::D1Type::Text(identifier);
    let handle = worker::D1Type::Text(&identifier_handle);
    let email = worker::D1Type::Text(normalized_email.as_deref().unwrap_or(""));
    let Some(account) = database
        .prepare("SELECT id, atproto_did, handle, email, email_verified_at, password_hash, status FROM forum_accounts WHERE id = ?1 OR atproto_did = ?1 OR handle = ?2 OR email = NULLIF(?3, '') LIMIT 1")
        .bind_refs([&identifier_id, &handle, &email])?
        .first::<AtprotoAccountRow>(None)
        .await?
    else {
        return api_error(origin.as_deref(), 401, "AuthenticationRequired", "identificador ou senha inválidos");
    };
    if account.email.is_some() && account.email_verified_at.is_none() {
        return api_error(
            origin.as_deref(),
            403,
            "EmailNotConfirmed",
            "confirme seu e-mail antes de entrar",
        );
    }
    let self_deactivated = if account.status == "suspended" {
        database.prepare("SELECT 1 AS found FROM atproto_account_deactivations WHERE account_id=?1 AND NOT EXISTS(SELECT 1 FROM atproto_subject_status WHERE subject_key=?2 AND (takedown=1 OR deactivated=1))")
          .bind_refs([&worker::D1Type::Text(&account.id), &worker::D1Type::Text(&account.atproto_did)])?.first::<serde_json::Value>(None).await?.is_some()
    } else {
        false
    };
    if account.status != "active" && !self_deactivated {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let account_id = worker::D1Type::Text(&account.id);
    let password_hash = worker::D1Type::Text(&hash_token(&input.password));
    let password = database
        .prepare("SELECT id, privileged FROM atproto_app_passwords WHERE account_id = ?1 AND password_hash = ?2 AND revoked_at IS NULL")
        .bind_refs([&account_id, &password_hash])?
        .first::<AtprotoAppPasswordSessionRow>(None)
        .await?;
    let primary_password_valid = account
        .password_hash
        .as_deref()
        .is_some_and(|hash| verify_password(&input.password, hash));
    if self_deactivated && !primary_password_valid {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "identificador ou senha inválidos",
        );
    }
    let (app_password_id, privileged) = if self_deactivated {
        (None, true)
    } else if let Some(password) = password {
        (Some(password.id), password.privileged > 0)
    } else if primary_password_valid {
        (None, true)
    } else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "identificador ou senha inválidos",
        );
    };
    let session_id = uuid::Uuid::new_v4().to_string();
    let now = unix_timestamp();
    let (access_jwt, refresh_jwt) = match issue_atproto_token_pair(
        env,
        &session_id,
        &account.atproto_did,
        app_password_id.as_deref(),
        privileged,
        now,
    ) {
        Ok(tokens) => tokens,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                503,
                "ServerUnavailable",
                "autenticação AT Protocol indisponível",
            );
        }
    };
    let session = worker::D1Type::Text(&session_id);
    let refresh_hash = worker::D1Type::Text(&hash_token(&refresh_jwt));
    let password_id = if let Some(password_id) = app_password_id.as_deref() {
        worker::D1Type::Text(password_id)
    } else {
        worker::D1Type::Null
    };
    database
        .prepare("INSERT INTO atproto_sessions (id, account_id, app_password_id, refresh_token_hash, expires_at) VALUES (?1, ?2, ?3, ?4, datetime('now', '+90 days'))")
        .bind_refs([&session, &account_id, &password_id, &refresh_hash])?
        .run()
        .await?;
    if primary_password_valid && app_password_id.is_none() && !self_deactivated {
        ozone_signatures::record(&request, env, &account.id).await;
    }
    let mut response = Response::from_json(&atproto_session_response(
        env,
        account,
        Some(access_jwt),
        Some(refresh_jwt),
    )?)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_service_auth(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "MethodNotAllowed",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token obrigatório",
        );
    };
    let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(origin.as_deref(), 401, "InvalidToken", "token inválido");
    };
    if session.status != "active" || (session.privileged == 0 && !token.starts_with("bdbat_")) {
        return api_error(
            origin.as_deref(),
            403,
            "InsufficientScope",
            "acesso insuficiente",
        );
    }
    let url = request.url()?;
    let params: Vec<_> = url.query_pairs().into_owned().collect();
    let get = |name: &str| {
        params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    let aud = get("aud").unwrap_or("");
    let lxm = get("lxm");
    if !valid_service_audience(aud)
        || lxm.is_some_and(|value| {
            !valid_service_method(value)
                || value.starts_with("com.atproto.admin.")
                || value.starts_with("com.atproto.server.")
        })
    {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "audiência ou método inválido",
        );
    }
    if token.starts_with("bdbat_") {
        let hash = hash_token(&token);
        let grant = env.d1("DB")?.prepare("SELECT coalesce(effective_scope,scope) AS scope FROM atproto_oauth_sessions WHERE access_hash=?1 AND revoked=0 AND access_expires_at>?2")
            .bind_refs([&worker::D1Type::Text(&hash), &worker::D1Type::Integer(unix_timestamp() as i32)])?
            .first::<atproto_oauth_worker::ResourceGrant>(None).await?;
        if !lxm.is_some_and(|method| {
            grant
                .as_ref()
                .is_some_and(|g| crate::atproto_oauth::permits_rpc(&g.scope, method, aud))
        }) {
            return api_error(
                origin.as_deref(),
                403,
                "InsufficientScope",
                "acesso insuficiente",
            );
        }
    }

    let now = unix_timestamp();
    let exp = match get("exp").map(str::parse::<u64>).transpose() {
        Ok(value) => value.unwrap_or(now + 60),
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "BadExpiration",
                "expiração inválida",
            );
        }
    };
    if exp <= now || exp > now + if lxm.is_some() { 3600 } else { 60 } {
        return api_error(
            origin.as_deref(),
            400,
            "BadExpiration",
            "expiração inválida",
        );
    }
    let key = atproto_repository_signing_key(env, &session.atproto_did)?;
    let mut claims = serde_json::json!({"iss": session.atproto_did, "aud": aud, "iat": now, "exp": exp, "jti": uuid::Uuid::new_v4().to_string()});
    if let Some(method) = lxm {
        claims["lxm"] = method.into();
    }
    let header = URL_SAFE_NO_PAD.encode(br##"{"alg":"ES256K","typ":"JWT","kid":"#atproto"}"##);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).expect("JSON claims"));
    let input = format!("{header}.{payload}");
    let signature = crate::atproto_crypto::sign_commit(&key, input.as_bytes());
    let token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature));
    let mut response = Response::from_json(&serde_json::json!({"token": token}))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

fn valid_service_audience(value: &str) -> bool {
    let (did, fragment) = value
        .split_once('#')
        .map_or((value, None), |(did, fragment)| (did, Some(fragment)));
    let Some((method, id)) = did
        .strip_prefix("did:")
        .and_then(|rest| rest.split_once(':'))
    else {
        return false;
    };
    !method.is_empty()
        && method
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && !id.is_empty()
        && did.len() <= 2048
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_:%%".contains(&c))
        && fragment.is_none_or(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        })
}

fn valid_service_method(value: &str) -> bool {
    let parts: Vec<_> = value.split('.').collect();
    value.len() <= 317
        && parts.len() >= 3
        && parts.iter().all(|part| {
            !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
        && parts
            .last()
            .is_some_and(|part| part.as_bytes()[0].is_ascii_alphabetic())
}

async fn handle_atproto_get_session(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let mut response =
        Response::from_json(&atproto_session_response(env, record.into(), None, None)?)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_refresh_session(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de renovação obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.refresh").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token de renovação inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let now = unix_timestamp();
    let (access_jwt, refresh_jwt) = match issue_atproto_token_pair(
        env,
        &record.id,
        &record.atproto_did,
        record.app_password_id.as_deref(),
        record.privileged > 0,
        now,
    ) {
        Ok(tokens) => tokens,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                503,
                "ServerUnavailable",
                "autenticação AT Protocol indisponível",
            );
        }
    };
    let database = env.d1("DB")?;
    let session = worker::D1Type::Text(&record.id);
    let old_hash = worker::D1Type::Text(&hash_token(&token));
    let new_hash = worker::D1Type::Text(&hash_token(&refresh_jwt));
    let update = database
        .prepare("UPDATE atproto_sessions SET refresh_token_hash = ?1, expires_at = datetime('now', '+90 days') WHERE id = ?2 AND refresh_token_hash = ?3 AND revoked_at IS NULL AND expires_at > CURRENT_TIMESTAMP")
        .bind_refs([&new_hash, &session, &old_hash])?
        .run()
        .await?;
    if update.meta()?.and_then(|meta| meta.changes).unwrap_or(0) == 0 {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token de renovação já utilizado ou revogado",
        );
    }
    let account = AtprotoAccountRow {
        id: record.id,
        atproto_did: record.atproto_did,
        handle: record.handle,
        email: record.email,
        email_verified_at: record.email_verified_at,
        password_hash: None,
        status: record.status,
    };
    let mut response = Response::from_json(&atproto_session_response(
        env,
        account,
        Some(access_jwt),
        Some(refresh_jwt),
    )?)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_delete_session(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de renovação obrigatório",
        );
    };
    let Some(claims) = verify_atproto_token(&token, env, "com.atproto.refresh") else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token de renovação inválido ou expirado",
        );
    };
    let session = worker::D1Type::Text(&claims.session_id);
    let token_hash = worker::D1Type::Text(&hash_token(&token));
    let database = env.d1("DB")?;
    let update = database
        .prepare("UPDATE atproto_sessions SET revoked_at = CURRENT_TIMESTAMP WHERE id = ?1 AND refresh_token_hash = ?2 AND revoked_at IS NULL AND expires_at > CURRENT_TIMESTAMP")
        .bind_refs([&session, &token_hash])?
        .run()
        .await?;
    if update.meta()?.and_then(|meta| meta.changes).unwrap_or(0) == 0 {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token de renovação inválido ou já revogado",
        );
    }
    let mut response = Response::empty()?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_get_preferences(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let database = env.d1("DB")?;
    let preferences = load_social_actor_preferences(&database, &record.account_id).await?;
    let mut response = Response::from_json(&serde_json::json!({ "preferences": preferences }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_put_preferences(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    if body.len() > MAX_SOCIAL_WRITE_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "InvalidRequest",
            "preferências acima do limite",
        );
    }
    let input = match serde_json::from_slice::<AtprotoActorPreferencesInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "preferências inválidas",
            );
        }
    };
    if !valid_atproto_preferences(&input.preferences) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "preferências Lexicon inválidas",
        );
    }
    let database = env.d1("DB")?;
    store_social_actor_preferences(&database, &record.account_id, &input.preferences).await?;
    let mut response = Response::empty()?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn load_social_actor_preferences(
    database: &worker::D1Database,
    account_id: &str,
) -> Result<serde_json::Value> {
    let account = worker::D1Type::Text(account_id);
    let stored = database
        .prepare("SELECT preferences_json FROM forum_social_preferences WHERE account_id = ?1")
        .bind_refs([&account])?
        .first::<String>(Some("preferences_json"))
        .await?;
    Ok(stored
        .and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok())
        .and_then(|v| v.get("atprotoPreferences").cloned())
        .filter(serde_json::Value::is_array)
        .unwrap_or_else(|| serde_json::json!([])))
}

async fn store_social_actor_preferences(
    database: &worker::D1Database,
    account_id: &str,
    input: &serde_json::Value,
) -> Result<()> {
    let account = worker::D1Type::Text(account_id);
    let stored = database
        .prepare("SELECT preferences_json FROM forum_social_preferences WHERE account_id = ?1")
        .bind_refs([&account])?
        .first::<String>(Some("preferences_json"))
        .await?;
    let mut preferences = stored
        .and_then(|value| serde_json::from_str::<serde_json::Value>(&value).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    preferences["atprotoPreferences"] = input.clone();
    let serialized_json = preferences.to_string();
    let serialized = worker::D1Type::Text(&serialized_json);
    database
        .prepare("INSERT INTO forum_social_preferences (account_id, preferences_json, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP) ON CONFLICT(account_id) DO UPDATE SET preferences_json = excluded.preferences_json, updated_at = CURRENT_TIMESTAMP")
        .bind_refs([&account, &serialized])?
        .run()
        .await?;
    Ok(())
}

fn valid_atproto_preferences(value: &serde_json::Value) -> bool {
    value.as_array().is_some_and(|preferences| {
        preferences.len() <= 256
            && preferences.iter().all(|preference| {
                preference.as_object().is_some_and(|object| {
                    object
                        .get("$type")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|lexicon| {
                            lexicon.len() <= 160
                                && lexicon.starts_with("app.bsky.actor.defs#")
                                && !lexicon.chars().any(char::is_control)
                        })
                })
            })
    })
}

async fn handle_atproto_get_profile(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoActorQuery>() {
        Ok(query) if !query.actor.trim().is_empty() && query.actor.len() <= 320 => query,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "actor obrigatório",
            );
        }
    };
    let viewer = if let Some(token) = bearer_token(&request)? {
        let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return api_error(origin.as_deref(), 401, "InvalidToken", "sessão inválida");
        };
        Some(session.account_id)
    } else {
        None
    };
    let Some(profile) = load_atproto_profile(env, &query.actor).await? else {
        if let Some(mut profile) = atproto_federation::profile_view(env, &query.actor).await? {
            ozone_verifications::attach(env, &mut profile).await?;
            if let Some(viewer) = viewer.as_deref() {
                social_lists::attach_profile_viewer(env, viewer, &mut profile).await?;
            }
            let mut response =
                api_cors_response(Response::from_json(&profile)?, origin.as_deref())?;
            response
                .headers_mut()
                .set("Cache-Control", "private, no-store")?;
            return Ok(response);
        }
        return api_error(
            origin.as_deref(),
            404,
            "ActorNotFound",
            "ator não encontrado",
        );
    };
    let mut view = atproto_profile_view(&profile);
    ozone_verifications::attach(env, &mut view).await?;
    if let Some(viewer) = viewer.as_deref() {
        social_lists::attach_profile_viewer(env, viewer, &mut view).await?;
    }
    let mut response = Response::from_json(&view)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set(
        "Cache-Control",
        if viewer.is_some() {
            "private, no-store"
        } else {
            "public, max-age=60"
        },
    )?;
    Ok(response)
}

async fn handle_atproto_get_profiles(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let actors = request
        .url()?
        .query_pairs()
        .filter(|(key, _)| key == "actors")
        .map(|(_, value)| value.into_owned())
        .collect::<Vec<_>>();
    if actors.is_empty()
        || actors.len() > 25
        || actors
            .iter()
            .any(|actor| actor.trim().is_empty() || actor.len() > 320)
    {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "actors deve conter de 1 a 25 identificadores",
        );
    }
    let viewer = if let Some(token) = bearer_token(&request)? {
        let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return api_error(origin.as_deref(), 401, "InvalidToken", "sessão inválida");
        };
        Some(session.account_id)
    } else {
        None
    };
    let mut profiles = Vec::with_capacity(actors.len());
    for actor in actors {
        if let Some(profile) = load_atproto_profile(env, &actor).await? {
            profiles.push(atproto_profile_view(&profile));
        } else if let Some(profile) = atproto_federation::profile_view(env, &actor).await? {
            profiles.push(profile);
        }
    }
    for profile in &mut profiles {
        ozone_verifications::attach(env, profile).await?;
        if let Some(viewer) = viewer.as_deref() {
            social_lists::attach_profile_viewer(env, viewer, profile).await?;
        }
    }
    let mut response = Response::from_json(&serde_json::json!({ "profiles": profiles }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set(
        "Cache-Control",
        if viewer.is_some() {
            "private, no-store"
        } else {
            "public, max-age=60"
        },
    )?;
    Ok(response)
}

async fn load_atproto_profile(env: &Env, actor: &str) -> Result<Option<AtprotoProfileRow>> {
    let identifier = if actor.starts_with("did:") {
        actor.trim().to_owned()
    } else {
        protocol_handle_identifier(actor)
    };
    let identifier = worker::D1Type::Text(&identifier);
    env.d1("DB")?
        .prepare("SELECT a.id, a.atproto_did, a.handle, a.display_name, a.avatar_url, a.bio, a.website_url, strftime('%Y-%m-%dT%H:%M:%fZ', a.created_at) AS created_at, (SELECT COUNT(*) FROM forum_posts p WHERE p.author_account_id = a.id AND p.status = 'published') AS posts_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id = a.id) AS follows_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id = a.id) AS followers_count FROM forum_accounts a WHERE (a.id = ?1 OR a.atproto_did = ?1 OR a.handle = ?1) AND a.status = 'active' LIMIT 1")
        .bind_refs([&identifier])?
        .first::<AtprotoProfileRow>(None)
        .await
}

fn atproto_profile_view(profile: &AtprotoProfileRow) -> serde_json::Value {
    serde_json::json!({
        "did": profile.atproto_did,
        "handle": format!("{}.social.baudeberries.com", profile.handle),
        "displayName": profile.display_name,
        "description": profile.bio,
        "avatar": profile.avatar_url,
        "website": profile.website_url,
        "createdAt": profile.created_at,
        "indexedAt": profile.created_at,
        "postsCount": profile.posts_count,
        "followsCount": profile.follows_count,
        "followersCount": profile.followers_count,
    })
}

async fn handle_atproto_search_actors(
    request: Request,
    env: &Env,
    typeahead: bool,
    skeleton: bool,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoActorSearchQuery>() {
        Ok(query) => query,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "consulta inválida",
            );
        }
    };
    let term = query.q.or(query.term).unwrap_or_default().trim().to_owned();
    if term.is_empty() || term.len() > 120 || term.chars().any(char::is_control) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "consulta inválida",
        );
    }
    let typeahead = typeahead || (skeleton && query.typeahead == Some(true));
    let default_limit = if typeahead { 10 } else { 25 };
    let limit = query.limit.unwrap_or(default_limit);
    if !(1..=100).contains(&limit) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "limit deve estar entre 1 e 100",
        );
    }
    let cursor = if typeahead {
        None
    } else {
        match query.cursor.as_deref() {
            Some(value) => match URL_SAFE_NO_PAD
                .decode(value)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<AtprotoActorSearchCursor>(&bytes).ok())
            {
                Some(cursor)
                    if (0..=3).contains(&cursor.match_rank)
                        && !cursor.handle.is_empty()
                        && cursor.handle.len() <= 64
                        && !cursor.account_id.is_empty()
                        && cursor.account_id.len() <= 2048 =>
                {
                    Some(cursor)
                }
                _ => return api_error(origin.as_deref(), 400, "InvalidRequest", "cursor inválido"),
            },
            None => None,
        }
    };
    let normalized = protocol_handle_identifier(&term);
    let escaped = normalized
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("%{escaped}%");
    let prefix = format!("{escaped}%");
    let query_param = worker::D1Type::Text(&normalized);
    let pattern_param = worker::D1Type::Text(&pattern);
    let prefix_param = worker::D1Type::Text(&prefix);
    let has_cursor = worker::D1Type::Integer(i32::from(cursor.is_some()));
    let cursor_rank =
        worker::D1Type::Integer(cursor.as_ref().map_or(0, |value| value.match_rank as i32));
    let cursor_handle = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.handle.as_str())
            .unwrap_or(""),
    );
    let cursor_id = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.account_id.as_str())
            .unwrap_or(""),
    );
    let limit_param = worker::D1Type::Integer(limit + 1);
    let rank = "CASE WHEN lower(a.handle) = lower(?1) THEN 0 WHEN lower(a.handle) LIKE lower(?3) ESCAPE '\\' THEN 1 WHEN lower(a.display_name) = lower(?1) THEN 2 ELSE 3 END";
    let cursor_clause = if typeahead {
        "1 = 1".to_owned()
    } else {
        format!(
            "(?4 = 0 OR {rank} > ?5 OR ({rank} = ?5 AND (lower(a.handle) > lower(?6) OR (lower(a.handle) = lower(?6) AND a.id > ?7))))"
        )
    };
    let sql = format!(
        "SELECT a.id, a.atproto_did, a.handle, a.display_name, a.avatar_url, a.bio, a.website_url, strftime('%Y-%m-%dT%H:%M:%fZ', a.created_at) AS created_at, (SELECT COUNT(*) FROM forum_posts p WHERE p.author_account_id = a.id AND p.status = 'published') AS posts_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id = a.id) AS follows_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id = a.id) AS followers_count, {rank} AS match_rank FROM forum_accounts a WHERE a.status = 'active' AND (lower(a.handle) LIKE lower(?2) ESCAPE '\\' OR lower(a.display_name) LIKE lower(?2) ESCAPE '\\') AND {cursor_clause} ORDER BY match_rank, lower(a.handle), a.id LIMIT ?8"
    );
    let mut rows = env
        .d1("DB")?
        .prepare(&sql)
        .bind_refs([
            &query_param,
            &pattern_param,
            &prefix_param,
            &has_cursor,
            &cursor_rank,
            &cursor_handle,
            &cursor_id,
            &limit_param,
        ])?
        .all()
        .await?
        .results::<AtprotoProfileRow>()?;
    let has_more = !typeahead && rows.len() > limit as usize;
    rows.truncate(limit as usize);
    let next_cursor = if has_more {
        rows.last().and_then(|profile| {
            let rank = if profile.handle.eq_ignore_ascii_case(&normalized) {
                0
            } else if profile
                .handle
                .to_ascii_lowercase()
                .starts_with(&normalized.to_ascii_lowercase())
            {
                1
            } else if profile.display_name.eq_ignore_ascii_case(&normalized) {
                2
            } else {
                3
            };
            serde_json::to_vec(&AtprotoActorSearchCursor {
                match_rank: rank,
                handle: profile.handle.clone(),
                account_id: profile.id.clone(),
            })
            .ok()
            .map(|value| URL_SAFE_NO_PAD.encode(value))
        })
    } else {
        None
    };
    let mut body = if skeleton {
        serde_json::json!({ "actors": rows.iter().map(|row| serde_json::json!({"did":row.atproto_did})).collect::<Vec<_>>() })
    } else {
        let actors = rows.iter().map(atproto_profile_view).collect::<Vec<_>>();
        serde_json::json!({ "actors": actors })
    };
    if let Some(cursor) = next_cursor {
        body["cursor"] = serde_json::Value::String(cursor);
    }
    let mut response = Response::from_json(&body)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "public, max-age=30")?;
    Ok(response)
}

async fn handle_atproto_search_actors_typeahead(request: Request, env: &Env) -> Result<Response> {
    handle_atproto_search_actors(request, env, true, false).await
}

async fn handle_atproto_actor_suggestions(request: Request, env: &Env) -> Result<Response> {
    actor_suggestions_for_account(request, env, None).await
}

pub(super) async fn actor_suggestions_for_account(
    request: Request,
    env: &Env,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoSuggestionsQuery>() {
        Ok(query) => query,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "consulta inválida",
            );
        }
    };
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "limit deve estar entre 1 e 100",
        );
    }
    let cursor = match query.cursor.as_deref() {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AtprotoActorSearchCursor>(&bytes).ok())
        {
            Some(cursor)
                if (0..=i32::MAX as i64).contains(&cursor.match_rank)
                    && !cursor.handle.is_empty()
                    && cursor.handle.len() <= 64
                    && !cursor.account_id.is_empty()
                    && cursor.account_id.len() <= 64 =>
            {
                Some(cursor)
            }
            _ => return api_error(origin.as_deref(), 400, "InvalidRequest", "cursor inválido"),
        },
        None => None,
    };
    let viewer_id = if let Some(id) = account_id {
        id.to_owned()
    } else {
        match bearer_token(&request)? {
            Some(token) => match atproto_session_from_token(&token, env, "com.atproto.access")
                .await?
            {
                Some(viewer) if viewer.status == "active" => viewer.account_id,
                Some(_) => {
                    return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
                }
                None => {
                    return api_error(
                        origin.as_deref(),
                        401,
                        "InvalidToken",
                        "token inválido ou expirado",
                    );
                }
            },
            None => String::new(),
        }
    };
    let viewer_param = worker::D1Type::Text(&viewer_id);
    let has_cursor = worker::D1Type::Integer(i32::from(cursor.is_some()));
    let cursor_rank = worker::D1Type::Integer(
        cursor
            .as_ref()
            .map_or(0, |value| value.match_rank.min(i32::MAX as i64) as i32),
    );
    let cursor_handle = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.handle.as_str())
            .unwrap_or(""),
    );
    let cursor_id = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.account_id.as_str())
            .unwrap_or(""),
    );
    let limit_param = worker::D1Type::Integer(limit + 1);
    let sql = "SELECT a.id, a.atproto_did, a.handle, a.display_name, a.avatar_url, a.bio, a.website_url, strftime('%Y-%m-%dT%H:%M:%fZ', a.created_at) AS created_at, (SELECT COUNT(*) FROM forum_posts p WHERE p.author_account_id = a.id AND p.status = 'published') AS posts_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id = a.id) AS follows_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id = a.id) AS followers_count FROM forum_accounts a WHERE a.status = 'active' AND NOT EXISTS(SELECT 1 FROM atproto_visible_repo_records visibility WHERE visibility.account_id=a.id AND visibility.collection='app.bsky.actor.contentVisibilityDeclaration' AND visibility.rkey='self' AND json_extract(visibility.value_json,'$.hideFromAlgorithmicRecommendations')=1) AND (?1 = '' OR (a.id <> ?1 AND NOT EXISTS (SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?1 AND f.followed_account_id = a.id) AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?1 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?1)) AND NOT EXISTS (SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id = ?1 AND m.target_account_id = a.id))) AND (?2 = 0 OR followers_count < ?3 OR (followers_count = ?3 AND (lower(a.handle) > lower(?4) OR (lower(a.handle) = lower(?4) AND a.id > ?5)))) ORDER BY followers_count DESC, lower(a.handle), a.id LIMIT ?6";
    let mut profiles = env
        .d1("DB")?
        .prepare(sql)
        .bind_refs([
            &viewer_param,
            &has_cursor,
            &cursor_rank,
            &cursor_handle,
            &cursor_id,
            &limit_param,
        ])?
        .all()
        .await?
        .results::<AtprotoProfileRow>()?;
    let has_more = profiles.len() > limit as usize;
    profiles.truncate(limit as usize);
    let next_cursor = if has_more {
        profiles.last().and_then(|profile| {
            serde_json::to_vec(&AtprotoActorSearchCursor {
                match_rank: profile.followers_count,
                handle: profile.handle.clone(),
                account_id: profile.id.clone(),
            })
            .ok()
            .map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
        })
    } else {
        None
    };
    let actors = profiles
        .iter()
        .map(atproto_profile_view)
        .collect::<Vec<_>>();
    let mut body = serde_json::json!({ "actors": actors });
    if let Some(cursor) = next_cursor {
        body["cursor"] = serde_json::Value::String(cursor);
    }
    let mut response = Response::from_json(&body)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set(
        "Cache-Control",
        if !viewer_id.is_empty() {
            "private, no-store"
        } else {
            "public, max-age=30"
        },
    )?;
    Ok(response)
}

#[derive(Deserialize)]
struct GraphRelationshipRow {
    requested: String,
    did: Option<String>,
    following: Option<String>,
    followed_by: Option<String>,
    blocking: Option<String>,
    blocked_by: Option<String>,
}

async fn handle_atproto_relationships(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "OriginNotAllowed",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "MethodNotAllowed",
            "método não permitido",
        );
    }
    let pairs: Vec<_> = request.url()?.query_pairs().into_owned().collect();
    let actor = pairs
        .iter()
        .find(|(k, _)| k == "actor")
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    let others: Vec<_> = pairs
        .iter()
        .filter(|(k, _)| k == "others")
        .map(|(_, v)| v)
        .collect();
    if actor.is_empty()
        || others.len() > 100
        || others.iter().any(|v| v.is_empty() || v.len() > 2048)
    {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "identificadores inválidos",
        );
    }
    let db = env.d1("DB")?;
    let owner = db
        .prepare("SELECT p.did FROM atproto_public_actors p LEFT JOIN forum_accounts a ON a.atproto_did=p.did WHERE p.did=?1 OR p.handle=?1 OR a.handle=?1 OR a.id=?1 LIMIT 1")
        .bind_refs([&worker::D1Type::Text(actor)])?
        .first::<serde_json::Value>(None)
        .await?;
    let Some(owner) = owner else {
        return api_error(
            origin.as_deref(),
            400,
            "ActorNotFound",
            "usuário não encontrado",
        );
    };
    let did = owner["did"].as_str().unwrap_or_default();
    let encoded =
        serde_json::to_string(&others).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let rows = db.prepare("SELECT j.value AS requested,a.did,
        (SELECT MIN(uri) FROM atproto_public_graph_records WHERE actor_did=?1 AND target_did=a.did AND collection='app.bsky.graph.follow') AS following,
        (SELECT MIN(uri) FROM atproto_public_graph_records WHERE actor_did=a.did AND target_did=?1 AND collection='app.bsky.graph.follow') AS followed_by,
        (SELECT MIN(uri) FROM atproto_public_graph_records WHERE actor_did=?1 AND target_did=a.did AND collection='app.bsky.graph.block') AS blocking,
        (SELECT MIN(uri) FROM atproto_public_graph_records WHERE actor_did=a.did AND target_did=?1 AND collection='app.bsky.graph.block') AS blocked_by
        FROM json_each(?2) j LEFT JOIN atproto_public_actors a ON a.did=j.value OR a.handle=j.value
          OR a.id IN (SELECT id FROM forum_accounts WHERE (id=j.value OR handle=j.value) AND status='active')
        ORDER BY CAST(j.key AS INTEGER)")
        .bind_refs([&worker::D1Type::Text(did),&worker::D1Type::Text(&encoded)])?.all().await?.results::<GraphRelationshipRow>()?;
    let relationships: Vec<_> = rows.into_iter().map(|row| {
        if let Some(did) = row.did {
            let mut result = serde_json::json!({"$type":"app.bsky.graph.defs#relationship","did":did});
            for (name, value) in [("following",row.following),("followedBy",row.followed_by),("blocking",row.blocking),("blockedBy",row.blocked_by)] {
                if let Some(value) = value { result[name] = value.into(); }
            }
            result
        } else { serde_json::json!({"$type":"app.bsky.graph.defs#notFoundActor","actor":row.requested,"notFound":true}) }
    }).collect();
    api_cors_response(
        Response::from_json(&serde_json::json!({"actor":did,"relationships":relationships}))?,
        origin.as_deref(),
    )
}

async fn handle_atproto_graph_list(
    request: Request,
    env: &Env,
    followers: bool,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoGraphQuery>() {
        Ok(query) if !query.actor.trim().is_empty() => query,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "actor é obrigatório",
            );
        }
    };
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "limit deve estar entre 1 e 100",
        );
    }
    let sort = query.sort.as_deref().unwrap_or("latest");
    if !matches!(sort, "latest" | "top") {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "sort deve ser latest ou top",
        );
    }
    let cursor = match query.cursor.as_deref() {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AtprotoGraphCursor>(&bytes).ok())
        {
            Some(cursor)
                if !cursor.created_at.is_empty()
                    && !cursor.account_id.is_empty()
                    && cursor.created_at.len() <= 64
                    && cursor.account_id.len() <= 64
                    && (0..=i32::MAX as i64).contains(&cursor.rank) =>
            {
                Some(cursor)
            }
            _ => {
                return api_error(origin.as_deref(), 400, "InvalidRequest", "cursor inválido");
            }
        },
        None => None,
    };
    let Some(token) = bearer_token(&request)? else {
        return load_atproto_graph_page(
            env,
            origin.as_deref(),
            &query.actor,
            limit,
            sort,
            cursor,
            followers,
            None,
        )
        .await;
    };
    let Some(viewer) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if viewer.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    load_atproto_graph_page(
        env,
        origin.as_deref(),
        &query.actor,
        limit,
        sort,
        cursor,
        followers,
        Some(viewer),
    )
    .await
}

async fn handle_atproto_relationship_list(
    request: Request,
    env: &Env,
    blocks: bool,
) -> Result<Response> {
    handle_relationship_list_for_account(request, env, blocks, None).await
}

pub(super) async fn handle_relationship_list_for_account(
    request: Request,
    env: &Env,
    blocks: bool,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoRelationshipListQuery>() {
        Ok(query) => query,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "consulta inválida",
            );
        }
    };
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "limit deve estar entre 1 e 100",
        );
    }
    let cursor = match query.cursor.as_deref() {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AtprotoGraphCursor>(&bytes).ok())
        {
            Some(cursor)
                if cursor.rank == 0
                    && !cursor.created_at.is_empty()
                    && cursor.created_at.len() <= 64
                    && !cursor.account_id.is_empty()
                    && cursor.account_id.len() <= 64 =>
            {
                Some(cursor)
            }
            _ => return api_error(origin.as_deref(), 400, "InvalidRequest", "cursor inválido"),
        },
        None => None,
    };
    let account_id = if let Some(id) = account_id {
        id.to_owned()
    } else {
        let Some(token) = bearer_token(&request)? else {
            return api_error(
                origin.as_deref(),
                401,
                "AuthMissing",
                "autenticação necessária",
            );
        };
        let Some(viewer) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return api_error(
                origin.as_deref(),
                401,
                "InvalidToken",
                "token inválido ou expirado",
            );
        };
        if viewer.status != "active" {
            return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
        }
        viewer.account_id
    };
    let viewer_id = worker::D1Type::Text(&account_id);
    let has_cursor = worker::D1Type::Integer(i32::from(cursor.is_some()));
    let cursor_created_at = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.created_at.as_str())
            .unwrap_or(""),
    );
    let cursor_account_id = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.account_id.as_str())
            .unwrap_or(""),
    );
    let limit_param = worker::D1Type::Integer(limit + 1);
    let sql = if blocks {
        "SELECT a.id, a.atproto_did, a.handle, a.display_name, a.avatar_url, a.bio, strftime('%Y-%m-%dT%H:%M:%fZ', a.created_at) AS created_at, r.created_at AS relationship_created_at, 0 AS rank FROM forum_blocks r JOIN forum_accounts a ON a.id = r.target_account_id WHERE r.actor_account_id = ?1 AND a.status = 'active' AND (?2 = 0 OR r.created_at < ?3 OR (r.created_at = ?3 AND a.id < ?4)) ORDER BY r.created_at DESC, a.id DESC LIMIT ?5".to_string()
    } else {
        "SELECT a.did AS id,a.did AS atproto_did,replace(a.handle,'.social.baudeberries.com','') AS handle,a.display_name,a.avatar_url,a.bio,a.created_at,r.created_at AS relationship_created_at,0 AS rank
         FROM atproto_actor_mutes r JOIN atproto_public_actors a ON a.did=r.target_did
         WHERE r.account_id=?1 AND (?2=0 OR r.created_at<?3 OR (r.created_at=?3 AND a.did<?4))
         ORDER BY r.created_at DESC,a.did DESC LIMIT ?5".to_owned()
    };
    let mut rows = env
        .d1("DB")?
        .prepare(&sql)
        .bind_refs([
            &viewer_id,
            &has_cursor,
            &cursor_created_at,
            &cursor_account_id,
            &limit_param,
        ])?
        .all()
        .await?
        .results::<AtprotoGraphAccountRow>()?;
    let has_more = rows.len() > limit as usize;
    rows.truncate(limit as usize);
    let next_cursor = if has_more {
        rows.last().and_then(|row| {
            serde_json::to_vec(&AtprotoGraphCursor {
                rank: 0,
                created_at: row.relationship_created_at.clone(),
                account_id: row.id.clone(),
            })
            .ok()
            .map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
        })
    } else {
        None
    };
    let actors = rows
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "did": row.atproto_did,
                "handle": if row.handle.contains('.') { row.handle } else { format!("{}.social.baudeberries.com", row.handle) },
                "displayName": row.display_name,
                "avatar": row.avatar_url,
                "description": row.bio,
                "createdAt": row.created_at,
                "indexedAt": row.created_at,
            })
        })
        .collect::<Vec<_>>();
    let field = if blocks { "blocks" } else { "mutes" };
    let mut body = serde_json::json!({ field: actors });
    if let Some(cursor) = next_cursor {
        body["cursor"] = serde_json::Value::String(cursor);
    }
    let mut response = Response::from_json(&body)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_known_followers(request: Request, env: &Env) -> Result<Response> {
    known_followers_for_account(request, env, None).await
}

pub(super) async fn known_followers_for_account(
    request: Request,
    env: &Env,
    account: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<AtprotoKnownFollowersQuery>() {
        Ok(query) if !query.actor.trim().is_empty() && query.actor.len() <= 320 => query,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "actor obrigatório",
            );
        }
    };
    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "limit deve estar entre 1 e 100",
        );
    }
    let cursor = match query.cursor.as_deref() {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AtprotoGraphCursor>(&bytes).ok())
        {
            Some(cursor)
                if cursor.rank == 0
                    && !cursor.created_at.is_empty()
                    && cursor.created_at.len() <= 64
                    && !cursor.account_id.is_empty()
                    && cursor.account_id.len() <= 64 =>
            {
                Some(cursor)
            }
            _ => return api_error(origin.as_deref(), 400, "InvalidRequest", "cursor inválido"),
        },
        None => None,
    };
    let account_id = if let Some(id) = account {
        id.to_owned()
    } else {
        let Some(token) = bearer_token(&request)? else {
            return api_error(
                origin.as_deref(),
                401,
                "AuthMissing",
                "autenticação necessária",
            );
        };
        let Some(viewer) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return api_error(
                origin.as_deref(),
                401,
                "InvalidToken",
                "token inválido ou expirado",
            );
        };
        if viewer.status != "active" {
            return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
        }
        viewer.account_id
    };
    let database = env.d1("DB")?;
    let actor = protocol_handle_identifier(&query.actor);
    let actor_param = worker::D1Type::Text(&actor);
    let subject = database
        .prepare("SELECT id, atproto_did, handle, display_name, avatar_url, bio, website_url, strftime('%Y-%m-%dT%H:%M:%fZ', created_at) AS created_at, (SELECT COUNT(*) FROM forum_posts p WHERE p.author_account_id = a.id AND p.status = 'published') AS posts_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id = a.id) AS follows_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id = a.id) AS followers_count FROM forum_accounts a WHERE (a.id = ?1 OR a.atproto_did = ?1 OR a.handle = ?1) AND a.status = 'active' LIMIT 1")
        .bind_refs([&actor_param])?
        .first::<AtprotoProfileRow>(None)
        .await?;
    let Some(subject) = subject else {
        return api_error(
            origin.as_deref(),
            404,
            "ActorNotFound",
            "ator não encontrado",
        );
    };
    let viewer_id = worker::D1Type::Text(&account_id);
    let subject_id = worker::D1Type::Text(&subject.id);
    let limit_param = worker::D1Type::Integer(limit + 1);
    let has_cursor = worker::D1Type::Integer(i32::from(cursor.is_some()));
    let cursor_created_at = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.created_at.as_str())
            .unwrap_or(""),
    );
    let cursor_account_id = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|value| value.account_id.as_str())
            .unwrap_or(""),
    );
    let mut followers = database
        .prepare("SELECT a.id, a.atproto_did, a.handle, a.display_name, a.avatar_url, a.bio, strftime('%Y-%m-%dT%H:%M:%fZ', a.created_at) AS created_at, subject_follow.created_at AS relationship_created_at, 0 AS rank FROM forum_follows subject_follow JOIN forum_follows viewer_follow ON viewer_follow.followed_account_id = subject_follow.follower_account_id AND viewer_follow.follower_account_id = ?1 JOIN forum_accounts a ON a.id = subject_follow.follower_account_id WHERE subject_follow.followed_account_id = ?2 AND a.status = 'active' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?1 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?1) OR (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2)) AND (?3 = 0 OR subject_follow.created_at < ?4 OR (subject_follow.created_at = ?4 AND a.id < ?5)) ORDER BY subject_follow.created_at DESC, a.id DESC LIMIT ?6")
        .bind_refs([
            &viewer_id,
            &subject_id,
            &has_cursor,
            &cursor_created_at,
            &cursor_account_id,
            &limit_param,
        ])?
        .all()
        .await?
        .results::<AtprotoGraphAccountRow>()?;
    let has_more = followers.len() > limit as usize;
    followers.truncate(limit as usize);
    let next_cursor = if has_more {
        followers.last().and_then(|row| {
            serde_json::to_vec(&AtprotoGraphCursor {
                rank: 0,
                created_at: row.relationship_created_at.clone(),
                account_id: row.id.clone(),
            })
            .ok()
            .map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
        })
    } else {
        None
    };
    let followers = followers
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "did": row.atproto_did,
                "handle": format!("{}.social.baudeberries.com", row.handle),
                "displayName": row.display_name,
                "avatar": row.avatar_url,
                "description": row.bio,
                "createdAt": row.created_at,
                "indexedAt": row.created_at,
            })
        })
        .collect::<Vec<_>>();
    let mut body = serde_json::json!({
        "subject": atproto_profile_view(&subject),
        "followers": followers,
    });
    if let Some(cursor) = next_cursor {
        body["cursor"] = serde_json::Value::String(cursor);
    }
    let mut response = Response::from_json(&body)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

#[allow(clippy::too_many_arguments)]
async fn load_atproto_graph_page(
    env: &Env,
    origin: Option<&str>,
    actor: &str,
    limit: i32,
    sort: &str,
    cursor: Option<AtprotoGraphCursor>,
    followers: bool,
    viewer: Option<AtprotoSessionRecord>,
) -> Result<Response> {
    use worker::D1Type;
    #[derive(Deserialize)]
    struct Actor {
        did: String,
        handle: String,
        display_name: String,
        avatar_url: Option<String>,
        bio: String,
        created_at: String,
        pds: Option<String>,
        avatar_cid: Option<String>,
        #[serde(default)]
        rank: i64,
        #[serde(default)]
        followed_at: String,
    }
    fn profile(a: &Actor) -> serde_json::Value {
        let mut out = serde_json::json!({"did":a.did,"handle":a.handle,"displayName":a.display_name,
            "description":a.bio,"createdAt":a.created_at,"indexedAt":a.created_at});
        if let Some(avatar) = &a.avatar_url {
            out["avatar"] = serde_json::json!(avatar);
        } else if let (Some(pds), Some(cid)) = (&a.pds, &a.avatar_cid)
            && let Ok(mut url) = url::Url::parse(pds)
            && cid.parse::<cid::Cid>().is_ok()
        {
            url.set_path("/xrpc/com.atproto.sync.getBlob");
            url.query_pairs_mut()
                .append_pair("did", &a.did)
                .append_pair("cid", cid);
            out["avatar"] = serde_json::json!(url.as_str());
        }
        out
    }
    let db = env.d1("DB")?;
    let actor = actor.trim().trim_start_matches('@');
    if actor.len() > 2048 {
        return api_error(origin, 400, "InvalidRequest", "ator inválido");
    }
    let subject = db.prepare("SELECT p.* FROM atproto_public_actors p LEFT JOIN forum_accounts a ON a.atproto_did=p.did WHERE p.did=?1 OR p.handle=?1 OR a.id=?1 OR a.handle=?1 LIMIT 1")
        .bind_refs([&D1Type::Text(actor)])?.first::<Actor>(None).await?;
    let Some(subject) = subject else {
        return api_error(origin, 404, "ActorNotFound", "ator não encontrado");
    };
    let viewer_did = viewer.as_ref().map_or("", |v| v.atproto_did.as_str());
    let blocked: i64 = db.prepare("SELECT EXISTS(SELECT 1 FROM atproto_public_blocks WHERE (actor_did=?1 AND target_did=?2) OR (actor_did=?2 AND target_did=?1)) AS blocked")
        .bind_refs([&D1Type::Text(viewer_did),&D1Type::Text(&subject.did)])?.first(Some("blocked")).await?.unwrap_or(0);
    if blocked != 0 {
        return api_error(origin, 404, "ActorNotFound", "ator não encontrado");
    }
    let (target, joined) = if followers {
        ("f.target_did", "f.follower_did")
    } else {
        ("f.follower_did", "f.target_did")
    };
    let sql = format!("WITH ranked AS (
      SELECT a.*,f.created_at AS followed_at,
        CASE WHEN ?3='top' THEN (SELECT COUNT(*) FROM atproto_public_follows x WHERE x.target_did=a.did) ELSE 0 END AS rank
      FROM atproto_public_follows f JOIN atproto_public_actors a ON a.did={joined}
      WHERE {target}=?1 AND (?2='' OR NOT EXISTS (
        SELECT 1 FROM atproto_public_blocks b WHERE (b.actor_did=?2 AND b.target_did=a.did) OR (b.actor_did=a.did AND b.target_did=?2)))
    ) SELECT * FROM ranked WHERE ?4=0 OR rank<?5 OR
      (rank=?5 AND (followed_at<?6 OR (followed_at=?6 AND did<?7)))
      ORDER BY rank DESC,followed_at DESC,did DESC LIMIT ?8");
    let rows = db
        .prepare(&sql)
        .bind_refs([
            &D1Type::Text(&subject.did),
            &D1Type::Text(viewer_did),
            &D1Type::Text(sort),
            &D1Type::Integer(i32::from(cursor.is_some())),
            &D1Type::Integer(cursor.as_ref().map_or(0, |c| c.rank as i32)),
            &D1Type::Text(cursor.as_ref().map_or("", |c| c.created_at.as_str())),
            &D1Type::Text(cursor.as_ref().map_or("", |c| c.account_id.as_str())),
            &D1Type::Integer(limit + 1),
        ])?
        .all()
        .await?
        .results::<Actor>()?;
    let next = if rows.len() > limit as usize {
        rows.get(limit as usize - 1).map(|a| {
            URL_SAFE_NO_PAD.encode(
                serde_json::to_vec(&AtprotoGraphCursor {
                    rank: a.rank,
                    created_at: a.followed_at.clone(),
                    account_id: a.did.clone(),
                })
                .unwrap_or_default(),
            )
        })
    } else {
        None
    };
    let items: Vec<_> = rows.iter().take(limit as usize).map(profile).collect();
    let field = if followers { "followers" } else { "follows" };
    let mut output = serde_json::json!({"subject":profile(&subject),field:items});
    if let Some(next) = next {
        output["cursor"] = serde_json::json!(next);
    }
    let mut response = Response::from_json(&output)?;
    api_cors_headers(&mut response, origin)?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_pds_did_document(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return Response::error("method not allowed", 405);
    }
    let mut response = Response::from_json(&atproto_pds_did_document(env)?)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "public, max-age=300")?;
    Ok(response)
}

async fn handle_atproto_account_did_document(
    request: Request,
    env: &Env,
    account_id: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let database = env.d1("DB")?;
    let id = worker::D1Type::Text(account_id);
    let Some(account) = database
        .prepare(
            "SELECT atproto_did, handle FROM forum_accounts WHERE id = ?1 AND status = 'active'",
        )
        .bind_refs([&id])?
        .first::<AtprotoDidDocumentAccount>(None)
        .await?
    else {
        return api_error(
            origin.as_deref(),
            404,
            "NotFound",
            "identidade não encontrada",
        );
    };
    let handle = format!("{}.social.baudeberries.com", account.handle);
    let did_document = match atproto_account_did_document(env, &account.atproto_did, &handle) {
        Ok(document) => document,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                503,
                "ServerUnavailable",
                "identidade AT Protocol indisponível",
            );
        }
    };
    let mut response = Response::from_json(&did_document)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "public, max-age=300")?;
    Ok(response)
}

async fn handle_atproto_get_unread_count(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let query =
        request
            .query::<AtprotoNotificationCountQuery>()
            .unwrap_or(AtprotoNotificationCountQuery {
                seen_at: None,
                priority: None,
            });
    if query.seen_at.as_ref().is_some_and(|value| value.len() > 64) {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "data de leitura inválida",
        );
    }
    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&record.account_id);
    let seen_at = worker::D1Type::Text(query.seen_at.as_deref().unwrap_or(""));
    let count = database
        .prepare("SELECT COUNT(*) AS count FROM atproto_visible_notifications n WHERE n.recipient_account_id = ?1 AND n.read_at IS NULL AND julianday(n.created_at) > julianday(COALESCE(NULLIF(?2, ''), (SELECT seen_at FROM atproto_notification_state WHERE account_id = ?1), '1970-01-01T00:00:00Z'))")
        .bind_refs([&account, &seen_at])?
        .first::<i64>(Some("count"))
        .await?
        .unwrap_or(0);
    let mut response = Response::from_json(&serde_json::json!({ "count": count }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_update_seen(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    if body.len() > 1024 {
        return api_error(
            origin.as_deref(),
            413,
            "InvalidRequest",
            "data de leitura acima do limite",
        );
    }
    let input = match serde_json::from_slice::<AtprotoNotificationSeenInput>(&body) {
        Ok(input) if input.seen_at.len() <= 64 => input,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "data de leitura inválida",
            );
        }
    };
    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&record.account_id);
    let seen_at = worker::D1Type::Text(&input.seen_at);
    let valid_timestamp = database
        .prepare("SELECT julianday(?1) IS NOT NULL AS valid")
        .bind_refs([&seen_at])?
        .first::<i64>(Some("valid"))
        .await?
        .unwrap_or(0)
        > 0;
    if !valid_timestamp {
        return api_error(
            origin.as_deref(),
            400,
            "InvalidRequest",
            "data de leitura inválida",
        );
    }
    database
        .prepare("INSERT INTO atproto_notification_state (account_id, seen_at) VALUES (?1, ?2) ON CONFLICT(account_id) DO UPDATE SET seen_at = CASE WHEN atproto_notification_state.seen_at IS NULL OR julianday(excluded.seen_at) > julianday(atproto_notification_state.seen_at) THEN excluded.seen_at ELSE atproto_notification_state.seen_at END")
        .bind_refs([&account, &seen_at])?
        .run()
        .await?;
    let mut response = Response::empty()?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_get_notification_preferences(
    request: Request,
    env: &Env,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    let database = env.d1("DB")?;
    let preferences = load_atproto_notification_preferences(&database, &record.account_id).await?;
    let mut response = Response::from_json(&serde_json::json!({ "preferences": preferences }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_atproto_put_notification_priority(
    mut request: Request,
    env: &Env,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    let input = match serde_json::from_slice::<AtprotoNotificationPriorityInput>(&body) {
        Ok(input) if body.len() <= 1024 => input,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "preferência inválida",
            );
        }
    };
    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&record.account_id);
    let priority = worker::D1Type::Integer(i32::from(input.priority));
    database
        .prepare("INSERT INTO atproto_notification_state (account_id, priority) VALUES (?1, ?2) ON CONFLICT(account_id) DO UPDATE SET priority = excluded.priority")
        .bind_refs([&account, &priority])?
        .run()
        .await?;
    let mut response = Response::empty()?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_atproto_put_notification_preferences(
    mut request: Request,
    env: &Env,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|value| !request_origin_allowed(Some(value), env))
    {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(token) = bearer_token(&request)? else {
        return api_error(
            origin.as_deref(),
            401,
            "AuthenticationRequired",
            "token de acesso obrigatório",
        );
    };
    let Some(record) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return api_error(
            origin.as_deref(),
            401,
            "InvalidToken",
            "token inválido ou expirado",
        );
    };
    if record.status != "active" {
        return api_error(origin.as_deref(), 403, "AccountTakedown", "conta inativa");
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UnsupportedMediaType",
            "use application/json",
        );
    }
    let body = request.bytes().await?;
    if body.len() > MAX_SOCIAL_WRITE_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "InvalidRequest",
            "preferências acima do limite",
        );
    }
    let preferences = match serde_json::from_slice::<serde_json::Value>(&body) {
        Ok(value) if valid_atproto_notification_preferences(&value) => value,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "InvalidRequest",
                "preferências Lexicon inválidas",
            );
        }
    };
    let database = env.d1("DB")?;
    let preferences =
        store_atproto_notification_preferences(&database, &record.account_id, &preferences).await?;
    let mut response = Response::from_json(&serde_json::json!({ "preferences": preferences }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

fn valid_atproto_notification_preferences(value: &serde_json::Value) -> bool {
    let Some(values) = value.as_object() else {
        return false;
    };
    let simple = [
        "verified",
        "unverified",
        "subscribedPost",
        "starterpackJoined",
    ];
    let filterable = [
        "like",
        "quote",
        "reply",
        "follow",
        "repost",
        "mention",
        "likeViaRepost",
        "repostViaRepost",
    ];
    values.iter().all(|(key, preference)| {
        if simple.contains(&key.as_str()) {
            return preference.as_object().is_some_and(|fields| {
                fields.iter().all(|(field, value)| {
                    matches!(field.as_str(), "list" | "push") && value.is_boolean()
                })
            });
        }
        if filterable.contains(&key.as_str()) {
            return preference.as_object().is_some_and(|fields| {
                fields.iter().all(|(field, value)| match field.as_str() {
                    "list" | "push" => value.is_boolean(),
                    "include" => value
                        .as_str()
                        .is_some_and(|value| matches!(value, "all" | "follows")),
                    _ => false,
                })
            });
        }
        if key == "chat" {
            return preference.as_object().is_some_and(|fields| {
                fields.iter().all(|(field, value)| match field.as_str() {
                    "push" => value.is_boolean(),
                    "include" => value
                        .as_str()
                        .is_some_and(|value| matches!(value, "all" | "accepted")),
                    _ => false,
                })
            });
        }
        false
    })
}

async fn load_atproto_notification_preferences(
    database: &worker::D1Database,
    account_id: &str,
) -> Result<serde_json::Value> {
    let account = worker::D1Type::Text(account_id);
    let custom = database
        .prepare("SELECT follows_enabled, comments_enabled, reactions_enabled, reposts_enabled, mentions_enabled FROM forum_notification_preferences WHERE account_id = ?1")
        .bind_refs([&account])?
        .first::<SocialNotificationPreferencesRow>(None)
        .await?
        .map(Into::into)
        .unwrap_or(SocialNotificationPreferencesInput {
            follows_enabled: true,
            comments_enabled: true,
            reactions_enabled: true,
            reposts_enabled: true,
            mentions_enabled: true,
        });
    let stored = database
        .prepare("SELECT preferences_json FROM atproto_notification_state WHERE account_id = ?1")
        .bind_refs([&account])?
        .first::<String>(Some("preferences_json"))
        .await?
        .and_then(|value| serde_json::from_str::<serde_json::Value>(&value).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let pref =
        |list, include: &str| serde_json::json!({ "include": include, "list": list, "push": list });
    let simple_pref = |list| serde_json::json!({ "list": list, "push": list });
    let mut preferences = serde_json::json!({
        "chat": { "include": "accepted", "push": false },
        "follow": pref(custom.follows_enabled, "all"),
        "like": pref(custom.reactions_enabled, "all"),
        "likeViaRepost": pref(true, "all"),
        "mention": pref(custom.mentions_enabled, "all"),
        "quote": pref(true, "all"),
        "reply": pref(custom.comments_enabled, "all"),
        "repost": pref(custom.reposts_enabled, "all"),
        "repostViaRepost": pref(true, "all"),
        "starterpackJoined": simple_pref(true),
        "subscribedPost": simple_pref(true),
        "unverified": simple_pref(true),
        "verified": simple_pref(true),
    });
    if let Some(saved) = stored
        .get("preferences")
        .and_then(serde_json::Value::as_object)
    {
        for (key, value) in saved {
            if let (Some(target), Some(source)) = (
                preferences
                    .get_mut(key)
                    .and_then(serde_json::Value::as_object_mut),
                value.as_object(),
            ) {
                for (field, field_value) in source {
                    target.insert(field.clone(), field_value.clone());
                }
            }
        }
    }
    Ok(preferences)
}

async fn store_atproto_notification_preferences(
    database: &worker::D1Database,
    account_id: &str,
    patch: &serde_json::Value,
) -> Result<serde_json::Value> {
    let mut preferences = load_atproto_notification_preferences(database, account_id).await?;
    let target = preferences
        .as_object_mut()
        .ok_or_else(|| worker::Error::RustError("invalid notification preferences".to_owned()))?;
    for (key, value) in patch.as_object().into_iter().flatten() {
        if let (Some(existing), Some(fields)) = (
            target
                .get_mut(key)
                .and_then(serde_json::Value::as_object_mut),
            value.as_object(),
        ) {
            for (field, field_value) in fields {
                existing.insert(field.clone(), field_value.clone());
            }
        }
    }
    let account = worker::D1Type::Text(account_id);
    let serialized_preferences = serde_json::json!({ "preferences": preferences }).to_string();
    let json = worker::D1Type::Text(&serialized_preferences);
    database
        .prepare("INSERT INTO atproto_notification_state (account_id, preferences_json) VALUES (?1, ?2) ON CONFLICT(account_id) DO UPDATE SET preferences_json = excluded.preferences_json")
        .bind_refs([&account, &json])?
        .run()
        .await?;
    let follows = worker::D1Type::Integer(i32::from(
        preferences["follow"]["list"].as_bool().unwrap_or(true),
    ));
    let comments = worker::D1Type::Integer(i32::from(
        preferences["reply"]["list"].as_bool().unwrap_or(true),
    ));
    let reactions = worker::D1Type::Integer(i32::from(
        preferences["like"]["list"].as_bool().unwrap_or(true),
    ));
    let reposts = worker::D1Type::Integer(i32::from(
        preferences["repost"]["list"].as_bool().unwrap_or(true),
    ));
    let mentions = worker::D1Type::Integer(i32::from(
        preferences["mention"]["list"].as_bool().unwrap_or(true),
    ));
    database
        .prepare("INSERT INTO forum_notification_preferences (account_id, follows_enabled, comments_enabled, reactions_enabled, reposts_enabled, mentions_enabled, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP) ON CONFLICT(account_id) DO UPDATE SET follows_enabled = excluded.follows_enabled, comments_enabled = excluded.comments_enabled, reactions_enabled = excluded.reactions_enabled, reposts_enabled = excluded.reposts_enabled, mentions_enabled = excluded.mentions_enabled, updated_at = CURRENT_TIMESTAMP")
        .bind_refs([&account, &follows, &comments, &reactions, &reposts, &mentions])?
        .run()
        .await?;
    Ok(preferences)
}

#[derive(Deserialize)]
struct AtprotoAppPasswordSessionRow {
    id: String,
    privileged: i64,
}

fn protocol_handle_identifier(identifier: &str) -> String {
    let identifier = identifier
        .trim()
        .trim_start_matches('@')
        .to_ascii_lowercase();
    identifier
        .strip_suffix(".social.baudeberries.com")
        .unwrap_or(&identifier)
        .to_owned()
}

fn atproto_session_response(
    env: &Env,
    account: AtprotoAccountRow,
    access_jwt: Option<String>,
    refresh_jwt: Option<String>,
) -> Result<AtprotoSessionResponse> {
    let did = account.atproto_did;
    let handle = format!("{}.social.baudeberries.com", account.handle);
    Ok(AtprotoSessionResponse {
        access_jwt,
        refresh_jwt,
        did: did.clone(),
        did_doc: atproto_account_did_document(env, &did, &handle)?,
        handle,
        email: account.email,
        email_confirmed: account.email_verified_at.is_some(),
        email_auth_factor: false,
        active: account.status == "active",
        status: (account.status != "active").then_some("deactivated"),
    })
}

fn atproto_space_kem_key(env: &Env, did: &str) -> Result<p256::SecretKey> {
    let secret = match env.secret("ATPROTO_REPO_SIGNING_SECRET") {
        Ok(secret) => secret.to_string(),
        Err(_) if is_local(env) => "local-only-atproto-repository-key-not-for-deploy".to_owned(),
        Err(_) => {
            return Err(worker::Error::RustError(
                "ATPROTO_REPO_SIGNING_SECRET is required".to_owned(),
            ));
        }
    };
    crate::atproto_space_kem::derive_kem_key(secret.as_bytes(), did)
        .ok_or_else(|| worker::Error::RustError("Could not derive space KEM key".to_owned()))
}

fn atproto_repository_signing_key(env: &Env, did: &str) -> Result<k256::ecdsa::SigningKey> {
    let secret = match env.secret("ATPROTO_REPO_SIGNING_SECRET") {
        Ok(secret) => secret.to_string(),
        Err(_) if is_local(env) => "local-only-atproto-repository-key-not-for-deploy".to_owned(),
        Err(_) => {
            return Err(worker::Error::RustError(
                "ATPROTO_REPO_SIGNING_SECRET is required".to_owned(),
            ));
        }
    };
    derive_repository_signing_key(secret.as_bytes(), did)
        .map_err(|error| worker::Error::RustError(error.to_string()))
}

fn atproto_jwt_secret(env: &Env) -> Result<String> {
    if let Ok(secret) = env.secret("ATPROTO_JWT_SECRET") {
        let value = secret.to_string();
        if value.len() >= 32 {
            return Ok(value);
        }
        return Err(worker::Error::RustError(
            "ATPROTO_JWT_SECRET must be at least 32 bytes".to_owned(),
        ));
    }
    if is_local(env) {
        return Ok("local-only-atproto-session-signing-key-not-for-deploy".to_owned());
    }
    Err(worker::Error::RustError(
        "ATPROTO_JWT_SECRET is required".to_owned(),
    ))
}

fn unix_timestamp() -> u64 {
    worker::Date::now().as_millis() / 1_000
}

fn issue_atproto_token_pair(
    env: &Env,
    session_id: &str,
    did: &str,
    app_password_id: Option<&str>,
    privileged: bool,
    now: u64,
) -> Result<(String, String)> {
    let secret = atproto_jwt_secret(env)?;
    let audience = "did:web:api.baudeberries.com";
    let issue = |scope: &str, expires_at: u64| {
        crate::atproto_auth::issue_session_token(
            secret.as_bytes(),
            &crate::atproto_auth::SessionClaims {
                iss: did.to_owned(),
                aud: audience.to_owned(),
                sub: did.to_owned(),
                iat: now,
                exp: expires_at,
                jti: uuid::Uuid::new_v4().to_string(),
                session_id: session_id.to_owned(),
                scope: scope.to_owned(),
                app_password_id: app_password_id.map(str::to_owned),
                privileged,
            },
        )
        .ok_or_else(|| worker::Error::RustError("could not sign AT Protocol token".to_owned()))
    };
    Ok((
        issue("com.atproto.access", now + 60 * 60)?,
        issue("com.atproto.refresh", now + 90 * 24 * 60 * 60)?,
    ))
}

fn bearer_token(request: &Request) -> Result<Option<String>> {
    let Some(value) = request.headers().get("Authorization")? else {
        return Ok(None);
    };
    let Some((scheme, token)) = value.split_once(' ') else {
        return Ok(None);
    };
    Ok(
        ((scheme.eq_ignore_ascii_case("Bearer") || scheme.eq_ignore_ascii_case("DPoP"))
            && !token.is_empty())
        .then(|| token.to_owned()),
    )
}

fn verify_atproto_token(
    token: &str,
    env: &Env,
    scope: &str,
) -> Option<crate::atproto_auth::SessionClaims> {
    let secret = atproto_jwt_secret(env).ok()?;
    crate::atproto_auth::verify_session_token(
        token,
        secret.as_bytes(),
        unix_timestamp(),
        "did:web:api.baudeberries.com",
        scope,
    )
    .ok()
}

async fn atproto_session_from_token(
    token: &str,
    env: &Env,
    scope: &str,
) -> Result<Option<AtprotoSessionRecord>> {
    let record = atproto_session_from_token_including_inactive(token, env, scope).await?;
    Ok(record.filter(|r| r.status == "active"))
}

// Only the activation handler may consume a session belonging to an inactive account.
async fn atproto_session_from_token_including_inactive(
    token: &str,
    env: &Env,
    scope: &str,
) -> Result<Option<AtprotoSessionRecord>> {
    if token.starts_with("bdbat_") {
        if scope != "com.atproto.access" {
            return Ok(None);
        }
        let hash = hash_token(token);
        return env.d1("DB")?.prepare("SELECT s.id, a.id AS account_id, a.atproto_did, a.handle, CASE WHEN (instr(' ' || s.scope || ' ', ' transition:email ') > 0 OR instr(' ' || s.scope || ' ', ' account:email ') > 0 OR instr(' ' || s.scope || ' ', ' account:email?action=manage ') > 0 OR instr(' ' || s.scope || ' ', ' account:email?action=read ') > 0) THEN a.email ELSE NULL END AS email, CASE WHEN (instr(' ' || s.scope || ' ', ' transition:email ') > 0 OR instr(' ' || s.scope || ' ', ' account:email ') > 0 OR instr(' ' || s.scope || ' ', ' account:email?action=manage ') > 0 OR instr(' ' || s.scope || ' ', ' account:email?action=read ') > 0) THEN a.email_verified_at ELSE NULL END AS email_verified_at, a.status, NULL AS app_password_id, 0 AS privileged FROM atproto_oauth_sessions s JOIN forum_accounts a ON a.id = s.account_id WHERE s.access_hash = ?1 AND s.revoked = 0 AND s.access_expires_at > ?2 AND a.status = 'active'")
            .bind_refs([&worker::D1Type::Text(&hash), &worker::D1Type::Integer(unix_timestamp() as i32)])?
            .first::<AtprotoSessionRecord>(None).await;
    }
    let Some(claims) = verify_atproto_token(token, env, scope) else {
        return Ok(None);
    };
    let token_hash = worker::D1Type::Text(&hash_token(token));
    let id = worker::D1Type::Text(&claims.session_id);
    let password_id = worker::D1Type::Text(claims.app_password_id.as_deref().unwrap_or(""));
    let database = env.d1("DB")?;
    let record = database
        .prepare("SELECT s.id, a.id AS account_id, a.atproto_did, a.handle, a.email, a.email_verified_at, a.status, s.app_password_id, COALESCE(p.privileged, 1) AS privileged FROM atproto_sessions s JOIN forum_accounts a ON a.id = s.account_id LEFT JOIN atproto_app_passwords p ON p.id = s.app_password_id WHERE s.id = ?1 AND COALESCE(p.id, '') = ?3 AND (p.id IS NULL OR p.revoked_at IS NULL) AND s.revoked_at IS NULL AND s.expires_at > CURRENT_TIMESTAMP AND ((?4 = 'com.atproto.access') OR (s.refresh_token_hash = ?2))")
        .bind_refs([&id, &token_hash, &password_id, &worker::D1Type::Text(scope)])?
        .first::<AtprotoSessionRecord>(None)
        .await?;
    Ok(record.filter(|record| {
        record.atproto_did == claims.iss
            && record.atproto_did == claims.sub
            && record.app_password_id == claims.app_password_id
            && (record.privileged > 0) == claims.privileged
    }))
}

impl From<AtprotoSessionRecord> for AtprotoAccountRow {
    fn from(record: AtprotoSessionRecord) -> Self {
        Self {
            id: record.account_id,
            atproto_did: record.atproto_did,
            handle: record.handle,
            email: record.email,
            email_verified_at: record.email_verified_at,
            password_hash: None,
            status: record.status,
        }
    }
}

async fn handle_logout(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let allowed_origins = env
        .var("ALLOWED_ORIGINS")
        .map(|value| value.to_string())
        .unwrap_or_default();
    if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_cors_response(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para continuar",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let Some(token) = cookie_value(&request, AUTH_COOKIE)? else {
        return api_error(
            origin.as_deref(),
            401,
            "UNAUTHENTICATED",
            "entre na conta para continuar",
        );
    };
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let token_hash = hash_token(&token);
    if database
        .prepare("DELETE FROM forum_sessions WHERE token_hash = ?1")
        .bind_refs([&worker::D1Type::Text(&token_hash)])?
        .run()
        .await
        .is_err()
    {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "serviço indisponível",
        );
    }
    let mut response = Response::from_json(&SessionResponse {
        account: None,
        csrf_token: None,
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    set_session_cookie(&mut response, env, "", 0)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_update_account_profile(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "PATCH, OPTIONS");
    }
    if request.method() != Method::Patch {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(origin.as_deref(), 401, "UNAUTHENTICATED", "entre na conta");
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let account_id = user.account.id.as_str();
    if !authorize_user(
        &user,
        AuthorizationAction::UpdateOwnAccount,
        None,
        Some(AccountAttributes {
            account_id,
            is_last_site_admin: false,
        }),
    ) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let body = request.bytes().await?;
    if body.len() > 2048 {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "pedido acima do limite",
        );
    }
    let input = match serde_json::from_slice::<UpdateAccountProfileInput>(&body) {
        Ok(input) => input,
        Err(_) => return api_error(origin.as_deref(), 400, "INVALID_INPUT", "perfil inválido"),
    };
    if input.display_name.trim().chars().count() > 80 {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_DISPLAY_NAME",
            "nome público acima do limite",
        );
    }
    let Some(display_name) = normalize_display_name(&input.display_name) else {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_DISPLAY_NAME",
            "informe um nome público válido",
        );
    };
    let handle = match input.handle {
        Some(value) => {
            let value = value.trim().trim_start_matches('@').to_ascii_lowercase();
            if !(3..=32).contains(&value.len())
                || !value
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                || value.starts_with('-')
                || value.ends_with('-')
            {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_HANDLE",
                    "identificador inválido",
                );
            }
            Some(value)
        }
        None => None,
    };
    if handle.as_ref().is_some_and(|h| {
        social_handles::managed_label(&format!("{h}.social.baudeberries.com")).is_none()
    }) {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_HANDLE",
            "identificador inválido",
        );
    }
    let bio = input.bio.map(|value| value.trim().to_owned());
    let location = input.location.map(|value| value.trim().to_owned());
    if bio
        .as_ref()
        .is_some_and(|value| value.chars().count() > 500)
        || location
            .as_ref()
            .is_some_and(|value| value.chars().count() > 120)
    {
        return api_error(
            origin.as_deref(),
            400,
            "PROFILE_FIELD_TOO_LONG",
            "campo do perfil acima do limite",
        );
    }
    let website_url = match input.website_url {
        Some(value) if value.trim().is_empty() => Some(None),
        Some(value) => match crate::social_domain::validate_project_url(value.trim()) {
            Ok(()) => Some(Some(value.trim().to_owned())),
            Err(_) => {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_WEBSITE_URL",
                    "o endereço do perfil precisa usar HTTPS",
                );
            }
        },
        None => None,
    };
    let links_json = if let Some(links) = &input.links {
        let mut seen = std::collections::HashSet::new();
        if links.len() > 10
            || links.iter().any(|link| {
                crate::social_domain::validate_project_url(link.url.trim()).is_err()
                    || !seen.insert(link.url.trim().to_owned())
                    || link
                        .title
                        .as_ref()
                        .is_some_and(|title| title.chars().count() > 40)
            })
        {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_PROFILE_LINKS",
                "links de perfil inválidos",
            );
        }
        Some(serde_json::to_string(links)?)
    } else {
        None
    };
    let pronouns = input.pronouns.map(|value| value.trim().to_owned());
    if pronouns
        .as_ref()
        .is_some_and(|value| value.chars().count() > 80)
    {
        return api_error(
            origin.as_deref(),
            400,
            "PROFILE_FIELD_TOO_LONG",
            "pronomes acima do limite",
        );
    }
    // Apenas imagens enviadas pela própria conta podem ser associadas ao perfil.
    let database = env.d1("DB")?;
    let media_base = format!(
        "{}{SOCIAL_MEDIA_PATH}/",
        configured_base_url(env, "PUBLIC_API_URL")?
    );
    let mut media_ids = Vec::new();
    for url in [&input.avatar_url, &input.banner_url].into_iter().flatten() {
        if url.is_empty() {
            continue;
        }
        let Some(media_id) = url.strip_prefix(&media_base) else {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_PROFILE_MEDIA",
                "imagem de perfil inválida",
            );
        };
        if uuid::Uuid::parse_str(media_id).is_err() {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_PROFILE_MEDIA",
                "imagem de perfil inválida",
            );
        }
        let media = database
            .prepare("SELECT id FROM forum_media WHERE id = ?1 AND owner_account_id = ?2 AND content_type LIKE 'image/%'")
            .bind_refs([
                &worker::D1Type::Text(media_id),
                &worker::D1Type::Text(account_id),
            ])?
            .first::<SocialMediaIdRow>(None)
            .await?;
        if media.is_none() {
            return api_error(
                origin.as_deref(),
                403,
                "INVALID_PROFILE_MEDIA",
                "imagem não pertence à conta",
            );
        }
        media_ids.push(media_id.to_owned());
    }
    let id = worker::D1Type::Text(account_id);
    let name = worker::D1Type::Text(&display_name);
    let handle_value = handle.as_deref().unwrap_or("");
    let handle_param = worker::D1Type::Text(handle_value);
    let bio_value = bio.as_deref().unwrap_or("");
    let bio_param = worker::D1Type::Text(bio_value);
    let location_value = location.as_deref().unwrap_or("");
    let location_param = worker::D1Type::Text(location_value);
    let website_value = website_url
        .as_ref()
        .and_then(|value| value.as_deref())
        .unwrap_or("");
    let website_param = worker::D1Type::Text(website_value);
    let handle_present = worker::D1Type::Integer(i32::from(handle.is_some()));
    let bio_present = worker::D1Type::Integer(i32::from(bio.is_some()));
    let location_present = worker::D1Type::Integer(i32::from(location.is_some()));
    let website_present = worker::D1Type::Integer(i32::from(website_url.is_some()));
    let avatar_present = worker::D1Type::Integer(i32::from(input.avatar_url.is_some()));
    let avatar = worker::D1Type::Text(input.avatar_url.as_deref().unwrap_or(""));
    let banner_present = worker::D1Type::Integer(i32::from(input.banner_url.is_some()));
    let banner = worker::D1Type::Text(input.banner_url.as_deref().unwrap_or(""));
    let pronouns_present = worker::D1Type::Integer(i32::from(pronouns.is_some()));
    let pronouns_value = worker::D1Type::Text(pronouns.as_deref().unwrap_or(""));
    let links_present = worker::D1Type::Integer(i32::from(links_json.is_some()));
    let links = worker::D1Type::Text(links_json.as_deref().unwrap_or("[]"));
    let update = database
        .prepare("UPDATE forum_accounts SET profile_links = CASE WHEN ?17 = 1 THEN ?18 ELSE profile_links END, avatar_url = CASE WHEN ?11 = 1 THEN NULLIF(?12, '') ELSE avatar_url END, banner_url = CASE WHEN ?13 = 1 THEN NULLIF(?14, '') ELSE banner_url END, pronouns = CASE WHEN ?15 = 1 THEN ?16 ELSE pronouns END, display_name = ?1, handle = CASE WHEN ?3 = 1 THEN ?4 ELSE handle END, bio = CASE WHEN ?5 = 1 THEN ?6 ELSE bio END, location = CASE WHEN ?7 = 1 THEN ?8 ELSE location END, website_url = CASE WHEN ?9 = 1 THEN NULLIF(?10, '') ELSE website_url END WHERE id = ?2 AND status = 'active' AND (?3=0 OR NOT EXISTS(SELECT 1 FROM atproto_reserved_handles WHERE handle=?4))")
        .bind_refs([&name, &id, &handle_present, &handle_param, &bio_present, &bio_param, &location_present, &location_param, &website_present, &website_param, &avatar_present, &avatar, &banner_present, &banner, &pronouns_present, &pronouns_value, &links_present, &links])?
        .run()
        .await;
    if handle.is_some()
        && update
            .as_ref()
            .is_ok_and(|r| r.meta().ok().flatten().and_then(|m| m.changes).unwrap_or(0) == 0)
    {
        return api_error(
            origin.as_deref(),
            409,
            "HANDLE_TAKEN",
            "esse identificador já está em uso",
        );
    }
    if let Err(error) = update {
        if handle.is_some() {
            return api_error(
                origin.as_deref(),
                409,
                "HANDLE_TAKEN",
                "esse identificador já está em uso",
            );
        }
        return Err(error);
    }
    for media_id in media_ids {
        database.prepare("UPDATE forum_media SET published_at = COALESCE(published_at, CURRENT_TIMESTAMP) WHERE id = ?1 AND owner_account_id = ?2")
            .bind_refs([&worker::D1Type::Text(&media_id), &worker::D1Type::Text(account_id)])?.run().await?;
    }
    let mut account = user.account;
    account.display_name = display_name;
    if let Some(url) = input.avatar_url {
        account.avatar_url = if url.is_empty() { None } else { Some(url) };
    }
    let mut response = Response::from_json(&SessionResponse {
        account: Some(account),
        csrf_token: Some(user.csrf_token),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_create_post(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UNSUPPORTED_MEDIA_TYPE",
            "envie JSON",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para publicar",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !authorize_user(&user, AuthorizationAction::CreatePost, None, None) {
        return api_error(
            origin.as_deref(),
            403,
            "FORBIDDEN",
            "esta conta não pode publicar",
        );
    }
    let body = request.bytes().await?;
    if body.len() > MAX_SOCIAL_WRITE_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "publicação acima do limite",
        );
    }
    let input = match serde_json::from_slice::<CreatePostInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "dados da publicação inválidos",
            );
        }
    };
    use crate::social_domain::{validate_markdown, validate_project_url, validate_title};
    if validate_title(&input.title).is_err()
        || (validate_markdown(&input.body_markdown, 10_000).is_err()
            && !(input.body_markdown.trim().is_empty() && input.quote_post_id.is_some()))
        || !["project", "insight", "question", "discussion"].contains(&input.post_type.as_str())
        || input.topic.trim().is_empty()
        || input.topic.trim().chars().count() > 40
        || input.topic.chars().any(char::is_control)
    {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_CONTENT",
            "título e texto são obrigatórios e têm limite de tamanho",
        );
    }
    if ozone_safelink::blocked(
        &env.d1("DB")?,
        &format!(
            "{} {}",
            input.body_markdown,
            input.project_url.as_deref().unwrap_or("")
        ),
    )
    .await?
    {
        return api_error(
            origin.as_deref(),
            400,
            "UNSAFE_LINK",
            "A publicação contém um link bloqueado.",
        );
    }
    if input
        .project_url
        .as_deref()
        .is_some_and(|url| validate_project_url(url).is_err())
    {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_PROJECT_URL",
            "o link do projeto precisa usar HTTPS",
        );
    }
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let quote_post_id = match input.quote_post_id.as_deref() {
        Some(value) => {
            let Ok(parsed) = uuid::Uuid::parse_str(value) else {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_QUOTE",
                    "publicação citada inválida",
                );
            };
            if parsed.to_string() != value {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_QUOTE",
                    "publicação citada inválida",
                );
            }
            let target = worker::D1Type::Text(value);
            let actor = worker::D1Type::Text(&user.account.id);
            let visible = database
                .prepare("SELECT 1 AS visible FROM forum_posts p WHERE p.id = ?1 AND p.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = p.author_account_id) OR (b.actor_account_id = p.author_account_id AND b.target_account_id = ?2)) AND NOT EXISTS (SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id = ?2 AND m.target_account_id = p.author_account_id)")
                .bind_refs([&target, &actor])?
                .first::<i64>(Some("visible"))
                .await?;
            if visible.is_none() {
                return api_error(
                    origin.as_deref(),
                    404,
                    "QUOTE_NOT_FOUND",
                    "publicação citada não encontrada",
                );
            }
            Some(value.to_owned())
        }
        None => None,
    };
    let media_ids = match crate::social_media::media_ids_in_markdown(&input.body_markdown) {
        Ok(ids) => ids,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_MEDIA_URL",
                "o link de uma imagem da rede social é inválido",
            );
        }
    };
    for media_id in &media_ids {
        let media = worker::D1Type::Text(media_id);
        let owner = worker::D1Type::Text(&user.account.id);
        let owned_media = database
            .prepare("SELECT id FROM forum_media WHERE id = ?1 AND owner_account_id = ?2")
            .bind_refs([&media, &owner])?
            .first::<serde_json::Value>(None)
            .await?;
        if owned_media.is_none() {
            return api_error(
                origin.as_deref(),
                400,
                "MEDIA_NOT_OWNED",
                "selecione somente imagens da sua biblioteca",
            );
        }
    }
    let post_id = uuid::Uuid::new_v4().to_string();
    let id = worker::D1Type::Text(&post_id);
    let title = worker::D1Type::Text(input.title.trim());
    // A tabela exige ao menos um caractere, inclusive em citações sem texto.
    let stored_markdown = if input.body_markdown.trim().is_empty() && quote_post_id.is_some() {
        " "
    } else {
        &input.body_markdown
    };
    let markdown = worker::D1Type::Text(stored_markdown);
    let account_id = worker::D1Type::Text(&user.account.id);
    let display_name = worker::D1Type::Text(&user.account.display_name);
    let avatar_url = worker::D1Type::Text(user.account.avatar_url.as_deref().unwrap_or(""));
    let project_url = worker::D1Type::Text(input.project_url.as_deref().unwrap_or(""));
    let post_type = worker::D1Type::Text(&input.post_type);
    let topic = worker::D1Type::Text(input.topic.trim());
    let quote_id = worker::D1Type::Text(quote_post_id.as_deref().unwrap_or(""));
    let mut statements = vec![database
        .prepare("INSERT INTO forum_posts (id, title, body_markdown, author_display_name, author_avatar_url, project_url, author_account_id, status, published_at, post_type, topic, quote_post_id) VALUES (?1, ?2, ?3, ?4, NULLIF(?5, ''), NULLIF(?6, ''), ?7, 'published', CURRENT_TIMESTAMP, ?8, ?9, NULLIF(?10, ''))")
        .bind_refs([&id, &title, &markdown, &display_name, &avatar_url, &project_url, &account_id, &post_type, &topic, &quote_id])?];
    for media_id in &media_ids {
        let media = worker::D1Type::Text(media_id);
        statements.push(database
            .prepare("UPDATE forum_media SET published_at = COALESCE(published_at, CURRENT_TIMESTAMP) WHERE id = ?1 AND owner_account_id = ?2")
            .bind_refs([&media, &account_id])?);
    }
    #[derive(Deserialize)]
    struct RepoIdentity {
        atproto_did: String,
        created_at: String,
    }
    let identity = database.prepare("SELECT atproto_did, strftime('%Y-%m-%dT%H:%M:%fZ', CURRENT_TIMESTAMP) AS created_at FROM forum_accounts WHERE id = ?1 AND status = 'active'")
        .bind_refs([&account_id])?.first::<RepoIdentity>(None).await?;
    let Some(identity) = identity else {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "conta indisponível");
    };
    let random = uuid::Uuid::new_v4();
    let clock = u16::from_be_bytes([random.as_bytes()[0], random.as_bytes()[1]]);
    let Some(rkey) = atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", clock)
    else {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "serviço indisponível",
        );
    };
    statements.push(
        database
            .prepare(
                "INSERT INTO atproto_native_posts (post_id, account_id, rkey) VALUES (?1, ?2, ?3)",
            )
            .bind_refs([&id, &account_id, &worker::D1Type::Text(&rkey)])?,
    );
    let record = native_post_record(&input.title, &input.body_markdown, &identity.created_at);
    let result = atproto_records_worker::write_records(env, &user.account.id, &identity.atproto_did,
        serde_json::json!({}), vec![serde_json::json!({"action":"create", "collection":"app.bsky.feed.post", "rkey":rkey, "value":record})],
        "createRecord", None, statements).await;
    if !result.is_ok_and(|response| response.status_code() < 300) {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "não foi possível publicar agora",
        );
    }
    let mut response = Response::from_json(&CreatedId { id: post_id })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

fn native_post_record(title: &str, body: &str, created_at: &str) -> serde_json::Value {
    let text = format!("{}\n\n{}", title.trim(), body);
    let text = if text.chars().count() > 300 {
        format!("{}…", text.chars().take(299).collect::<String>())
    } else {
        text
    };
    serde_json::json!({"$type":"app.bsky.feed.post", "text":text, "createdAt":created_at})
}

#[derive(Deserialize)]
struct NativePostLink {
    account_id: String,
    atproto_did: String,
    rkey: String,
    created_at: String,
}

async fn native_post_link(env: &Env, post_id: &str) -> Result<Option<NativePostLink>> {
    env.d1("DB")?.prepare("SELECT l.account_id, a.atproto_did, l.rkey, strftime('%Y-%m-%dT%H:%M:%fZ', p.published_at) AS created_at FROM atproto_native_posts l JOIN forum_accounts a ON a.id = l.account_id JOIN forum_posts p ON p.id = l.post_id WHERE l.post_id = ?1")
        .bind_refs([&worker::D1Type::Text(post_id)])?.first(None).await
}

async fn handle_get_social_post(request: Request, env: &Env, post_id: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let viewer = authenticated_user(&request, env).await.ok().flatten();
    let viewer_id = viewer
        .as_ref()
        .map(|user| user.account.id.as_str())
        .unwrap_or("");
    let database = env.d1("DB")?;
    let id = worker::D1Type::Text(post_id);
    let viewer = worker::D1Type::Text(viewer_id);
    let post = database
        .prepare("SELECT p.id, p.author_account_id, (SELECT a.handle FROM forum_accounts a WHERE a.id = p.author_account_id) AS author_handle, p.title, p.body_markdown, p.author_display_name, p.author_avatar_url, p.project_url, p.published_at, q.id AS quote_post_id, q.title AS quote_post_title, q.body_markdown AS quote_post_body_markdown, q.author_account_id AS quote_post_author_account_id, q.author_display_name AS quote_post_author_display_name, q.author_avatar_url AS quote_post_author_avatar_url, (SELECT COUNT(*) FROM forum_reactions r WHERE r.post_id = p.id) AS reaction_count, (SELECT COUNT(*) FROM forum_comments c WHERE c.post_id = p.id AND c.status = 'published') AS reply_count, (SELECT COUNT(*) FROM forum_reposts rp WHERE rp.post_id = p.id) AS repost_count, (SELECT r.reaction FROM forum_reactions r WHERE r.post_id = p.id AND r.account_id = ?2) AS viewer_reaction, EXISTS(SELECT 1 FROM forum_bookmarks b WHERE b.post_id = p.id AND b.account_id = ?2) AS viewer_has_bookmarked, EXISTS(SELECT 1 FROM forum_reposts rp WHERE rp.post_id = p.id AND rp.account_id = ?2) AS viewer_has_reposted FROM forum_posts p LEFT JOIN forum_posts q ON q.id = p.quote_post_id AND q.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = q.author_account_id) OR (b.actor_account_id = q.author_account_id AND b.target_account_id = ?2)) WHERE p.id = ?1 AND p.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = p.author_account_id) OR (b.actor_account_id = p.author_account_id AND b.target_account_id = ?2))")
        .bind_refs([&id, &viewer])?
        .first::<SocialPostRecord>(None)
        .await?;
    let Some(post) = post else {
        return api_error(
            origin.as_deref(),
            404,
            "POST_NOT_FOUND",
            "publicação não encontrada",
        );
    };
    let mut response = Response::from_json(&post)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set(
        "Cache-Control",
        if viewer_id.is_empty() {
            "public, max-age=30, s-maxage=60"
        } else {
            "private, no-store"
        },
    )?;
    response
        .headers_mut()
        .set("X-Content-Type-Options", "nosniff")?;
    Ok(response)
}

async fn handle_update_social_post(
    mut request: Request,
    env: &Env,
    post_id: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "PATCH, OPTIONS");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "UNAUTHENTICATED",
            "entre na conta para editar a publicação",
        );
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UNSUPPORTED_MEDIA_TYPE",
            "envie JSON",
        );
    }
    let body = request.bytes().await?;
    if body.len() > MAX_SOCIAL_WRITE_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "publicação acima do limite",
        );
    }
    let input = match serde_json::from_slice::<UpdatePostInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "dados da publicação inválidos",
            );
        }
    };
    use crate::social_domain::{validate_markdown, validate_project_url, validate_title};
    if validate_title(&input.title).is_err()
        || validate_markdown(&input.body_markdown, 10_000).is_err()
        || !["project", "insight", "question", "discussion"].contains(&input.post_type.as_str())
        || input.topic.trim().is_empty()
        || input.topic.trim().chars().count() > 40
        || input.topic.chars().any(char::is_control)
    {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_CONTENT",
            "título e texto são obrigatórios e têm limite de tamanho",
        );
    }
    if ozone_safelink::blocked(
        &env.d1("DB")?,
        &format!(
            "{} {}",
            input.body_markdown,
            input.project_url.as_deref().unwrap_or("")
        ),
    )
    .await?
    {
        return api_error(
            origin.as_deref(),
            400,
            "UNSAFE_LINK",
            "A publicação contém um link bloqueado.",
        );
    }
    if input
        .project_url
        .as_deref()
        .is_some_and(|url| validate_project_url(url).is_err())
    {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_PROJECT_URL",
            "o link do projeto precisa usar HTTPS",
        );
    }
    let database = env.d1("DB")?;
    let id = worker::D1Type::Text(post_id);
    let post = database
        .prepare("SELECT author_account_id, body_markdown, status FROM forum_posts WHERE id = ?1")
        .bind_refs([&id])?
        .first::<PostOwnershipRecord>(None)
        .await?;
    let Some(post) = post else {
        return api_error(
            origin.as_deref(),
            404,
            "POST_NOT_FOUND",
            "publicação não encontrada",
        );
    };
    if !authorize_user(
        &user,
        AuthorizationAction::UpdatePost,
        Some(PostAttributes {
            owner_account_id: post.author_account_id.as_deref(),
            status: &post.status,
        }),
        None,
    ) {
        return api_error(
            origin.as_deref(),
            403,
            "FORBIDDEN",
            "você não pode editar esta publicação",
        );
    }
    let quote_post_id = match input.quote_post_id.as_deref() {
        Some(value) => {
            let Ok(parsed) = uuid::Uuid::parse_str(value) else {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_QUOTE",
                    "publicação citada inválida",
                );
            };
            if parsed.to_string() != value || value == post_id {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_QUOTE",
                    "publicação citada inválida",
                );
            }
            let quote_id = worker::D1Type::Text(value);
            let actor = worker::D1Type::Text(&user.account.id);
            let visible = database
                .prepare("SELECT 1 AS visible FROM forum_posts p WHERE p.id = ?1 AND p.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = p.author_account_id) OR (b.actor_account_id = p.author_account_id AND b.target_account_id = ?2)) AND NOT EXISTS (SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id = ?2 AND m.target_account_id = p.author_account_id)")
                .bind_refs([&quote_id, &actor])?
                .first::<i64>(Some("visible"))
                .await?;
            if visible.is_none() {
                return api_error(
                    origin.as_deref(),
                    404,
                    "QUOTE_NOT_FOUND",
                    "publicação citada não encontrada",
                );
            }
            Some(value.to_owned())
        }
        None => None,
    };
    let media_ids = match crate::social_media::media_ids_in_markdown(&input.body_markdown) {
        Ok(ids) => ids,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_MEDIA_URL",
                "o link de uma imagem da rede social é inválido",
            );
        }
    };
    for media_id in &media_ids {
        let media = worker::D1Type::Text(media_id);
        let owner = worker::D1Type::Text(&user.account.id);
        let owned_media = database
            .prepare("SELECT id FROM forum_media WHERE id = ?1 AND owner_account_id = ?2")
            .bind_refs([&media, &owner])?
            .first::<String>(Some("id"))
            .await?;
        if owned_media.is_none() {
            return api_error(
                origin.as_deref(),
                400,
                "MEDIA_NOT_OWNED",
                "selecione somente imagens da sua biblioteca",
            );
        }
    }
    let title = worker::D1Type::Text(input.title.trim());
    let markdown = worker::D1Type::Text(&input.body_markdown);
    let project_url = worker::D1Type::Text(input.project_url.as_deref().unwrap_or(""));
    let post_type = worker::D1Type::Text(&input.post_type);
    let topic = worker::D1Type::Text(input.topic.trim());
    let quote_id = worker::D1Type::Text(quote_post_id.as_deref().unwrap_or(""));
    let owner = worker::D1Type::Text(&user.account.id);
    let update = database
        .prepare("UPDATE forum_posts SET title = ?1, body_markdown = ?2, project_url = NULLIF(?3, ''), post_type = ?4, topic = ?5, quote_post_id = NULLIF(?6, ''), updated_at = CURRENT_TIMESTAMP WHERE id = ?7 AND author_account_id = ?8 AND status = 'published'")
        .bind_refs([&title, &markdown, &project_url, &post_type, &topic, &quote_id, &id, &owner])?;
    let changed = if let Some(link) = native_post_link(env, post_id).await? {
        let record = native_post_record(&input.title, &input.body_markdown, &link.created_at);
        let response = atproto_records_worker::write_records(env, &link.account_id, &link.atproto_did,
            serde_json::json!({}), vec![serde_json::json!({"action":"update", "collection":"app.bsky.feed.post", "rkey":link.rkey, "value":record})],
            "putRecord", None, vec![update]).await?;
        response.status_code() < 300
    } else {
        update
            .run()
            .await?
            .meta()?
            .and_then(|meta| meta.changes)
            .is_some_and(|changes| changes > 0)
    };
    if !changed {
        return api_error(
            origin.as_deref(),
            404,
            "POST_NOT_FOUND",
            "publicação não encontrada",
        );
    }
    for media_id in &media_ids {
        let media = worker::D1Type::Text(media_id);
        database
            .prepare("UPDATE forum_media SET published_at = COALESCE(published_at, CURRENT_TIMESTAMP) WHERE id = ?1 AND owner_account_id = ?2")
            .bind_refs([&media, &owner])?
            .run()
            .await?;
    }
    for media_id in crate::social_media::media_ids_in_markdown(&post.body_markdown)
        .unwrap_or_default()
        .into_iter()
        .filter(|media_id| !media_ids.contains(media_id))
    {
        let media = worker::D1Type::Text(&media_id);
        database
            .prepare("UPDATE forum_media SET published_at = NULL WHERE id = ?1 AND owner_account_id = ?2 AND NOT EXISTS (SELECT 1 FROM forum_posts WHERE status = 'published' AND instr(body_markdown, ?1) > 0)")
            .bind_refs([&media, &owner])?
            .run()
            .await?;
    }
    let mut response = Response::from_json(&CreatedId {
        id: post_id.to_owned(),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_delete_post(request: Request, env: &Env, post_id: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "DELETE, OPTIONS");
    }
    if request.method() != Method::Delete {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "UNAUTHENTICATED",
            "entre na conta para excluir a publicação",
        );
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let database = env.d1("DB")?;
    let id = worker::D1Type::Text(post_id);
    let post = database
        .prepare("SELECT author_account_id, body_markdown, status FROM forum_posts WHERE id = ?1")
        .bind_refs([&id])?
        .first::<PostOwnershipRecord>(None)
        .await?;
    let Some(post) = post else {
        return api_error(
            origin.as_deref(),
            404,
            "POST_NOT_FOUND",
            "publicação não encontrada",
        );
    };
    if !authorize_user(
        &user,
        AuthorizationAction::DeletePost,
        Some(PostAttributes {
            owner_account_id: post.author_account_id.as_deref(),
            status: &post.status,
        }),
        None,
    ) {
        return api_error(
            origin.as_deref(),
            403,
            "FORBIDDEN",
            "você não pode excluir esta publicação",
        );
    }
    let update = database
        .prepare("UPDATE forum_posts SET status = 'deleted', updated_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = 'published'")
        .bind_refs([&id])?;
    let changed = if let Some(link) = native_post_link(env, post_id).await? {
        let response = atproto_records_worker::write_records(env, &link.account_id, &link.atproto_did,
            serde_json::json!({}), vec![serde_json::json!({"action":"delete", "collection":"app.bsky.feed.post", "rkey":link.rkey})],
            "deleteRecord", None, vec![update, database.prepare("DELETE FROM atproto_native_posts WHERE post_id = ?1").bind_refs([&id])?]).await?;
        response.status_code() < 300
    } else {
        update
            .run()
            .await?
            .meta()?
            .and_then(|meta| meta.changes)
            .is_some_and(|changes| changes > 0)
    };
    if !changed {
        return api_error(
            origin.as_deref(),
            404,
            "POST_NOT_FOUND",
            "publicação não encontrada",
        );
    }
    for media_id in
        crate::social_media::media_ids_in_markdown(&post.body_markdown).unwrap_or_default()
    {
        let media = worker::D1Type::Text(&media_id);
        database
            .prepare("UPDATE forum_media SET published_at = NULL WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM forum_posts WHERE status = 'published' AND instr(body_markdown, ?2) > 0)")
            .bind_refs([&media, &media])?
            .run()
            .await?;
    }
    let mut response = Response::empty()?.with_status(204);
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

#[derive(Deserialize)]
struct PostOwnershipRecord {
    author_account_id: Option<String>,
    body_markdown: String,
    status: String,
}

async fn handle_site_admin_accounts(
    mut request: Request,
    env: &Env,
    path: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    let roles_account_id = path
        .strip_prefix("/site/admin/accounts/")
        .and_then(|value| value.strip_suffix("/roles"));
    let account_id = path.strip_prefix("/site/admin/accounts/");
    if path != "/site/admin/accounts"
        && roles_account_id
            .or(account_id)
            .is_none_or(|value| value.contains('/') || uuid::Uuid::parse_str(value).is_err())
    {
        return api_error(
            origin.as_deref(),
            404,
            "ACCOUNT_NOT_FOUND",
            "conta não encontrada",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, DELETE, PATCH, OPTIONS");
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(origin.as_deref(), 401, "UNAUTHENTICATED", "entre na conta");
    };
    let database = env.d1("DB")?;
    match (path, request.method()) {
        ("/site/admin/accounts", Method::Get) => {
            if !authorize_user(&user, AuthorizationAction::ReadAccounts, None, None) {
                return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
            }
            let rows = database
                .prepare("SELECT id, email, display_name FROM forum_accounts ORDER BY created_at DESC, id LIMIT 100")
                .all()
                .await?
                .results::<SiteAccountDatabaseRecord>()?;
            let mut accounts = Vec::with_capacity(rows.len());
            for row in rows {
                let (roles, _) = account_roles_and_permissions(&database, &row.id).await?;
                accounts.push(SiteAccountRecord {
                    id: row.id,
                    email: row.email,
                    display_name: row.display_name,
                    roles,
                });
            }
            let mut response = Response::from_json(&accounts)?;
            api_cors_headers(&mut response, origin.as_deref())?;
            response.headers_mut().set("Cache-Control", "no-store")?;
            Ok(response)
        }
        (_, Method::Delete) => {
            if !csrf_is_valid(&request, &user)? {
                return api_error(
                    origin.as_deref(),
                    403,
                    "CSRF_INVALID",
                    "sessão inválida; atualize a página",
                );
            }
            let Some(target) = account_id else {
                return api_error(
                    origin.as_deref(),
                    404,
                    "ACCOUNT_NOT_FOUND",
                    "conta não encontrada",
                );
            };
            let target_id = worker::D1Type::Text(target);
            let target_exists = database
                .prepare("SELECT id FROM forum_accounts WHERE id = ?1")
                .bind_refs([&target_id])?
                .first::<String>(Some("id"))
                .await?
                .is_some();
            if !target_exists {
                return api_error(
                    origin.as_deref(),
                    404,
                    "ACCOUNT_NOT_FOUND",
                    "conta não encontrada",
                );
            }
            let target_is_site_admin = database
                .prepare("SELECT EXISTS(SELECT 1 FROM site_account_roles WHERE account_id = ?1 AND role_key = 'site_admin') AS is_admin")
                .bind_refs([&target_id])?
                .first::<u32>(Some("is_admin"))
                .await?
                .unwrap_or(0)
                > 0;
            let site_admin_count = database
                .prepare("SELECT COUNT(DISTINCT account_id) AS total FROM site_account_roles WHERE role_key = 'site_admin'")
                .first::<u32>(Some("total"))
                .await?
                .unwrap_or(0);
            let decision = authorization::authorize(
                &authorization_subject(&user),
                AuthorizationAction::DeleteAccount,
                None,
                Some(AccountAttributes {
                    account_id: target,
                    is_last_site_admin: target_is_site_admin && site_admin_count <= 1,
                }),
            );
            if !decision.allowed {
                let is_last_admin =
                    decision.reason == authorization::DecisionReason::LastSiteAdministrator;
                return api_error(
                    origin.as_deref(),
                    if is_last_admin { 409 } else { 403 },
                    if is_last_admin {
                        "LAST_ADMIN"
                    } else {
                        "FORBIDDEN"
                    },
                    if is_last_admin {
                        "não é possível excluir a última conta administradora do site"
                    } else {
                        "acesso negado"
                    },
                );
            }
            let bucket_keys = database
                .prepare("SELECT object_key FROM forum_media WHERE owner_account_id = ?1")
                .bind_refs([&target_id])?
                .all()
                .await?
                .results::<SocialMediaKey>()?;
            let cleanup_target = worker::D1Type::Text(target);
            let deletion_guard = worker::D1Type::Text(target);
            database.batch(vec![
            database
                    .prepare("UPDATE forum_posts SET status = 'deleted', author_display_name = 'Conta removida', author_avatar_url = NULL, updated_at = CURRENT_TIMESTAMP WHERE author_account_id = ?1 AND (NOT EXISTS (SELECT 1 FROM site_account_roles WHERE account_id = ?1 AND role_key = 'site_admin') OR (SELECT COUNT(DISTINCT account_id) FROM site_account_roles WHERE role_key = 'site_admin') > 1)")
                    .bind_refs([&cleanup_target])?,
                database
                    .prepare("DELETE FROM forum_accounts WHERE id = ?1 AND (NOT EXISTS (SELECT 1 FROM site_account_roles WHERE account_id = ?1 AND role_key = 'site_admin') OR (SELECT COUNT(DISTINCT account_id) FROM site_account_roles WHERE role_key = 'site_admin') > 1)")
                    .bind_refs([&deletion_guard])?,
            ]).await?;
            let still_exists = database
                .prepare("SELECT id FROM forum_accounts WHERE id = ?1")
                .bind_refs([&target_id])?
                .first::<String>(Some("id"))
                .await?
                .is_some();
            if still_exists {
                return api_error(
                    origin.as_deref(),
                    409,
                    "LAST_SITE_ADMIN",
                    "não é possível excluir a última conta administradora do site",
                );
            }
            if let Ok(bucket) = env.bucket("OBJECTS") {
                for key in bucket_keys {
                    let _ = bucket.delete(&key.object_key).await;
                }
            }
            let mut response = Response::empty()?.with_status(204);
            api_cors_headers(&mut response, origin.as_deref())?;
            response.headers_mut().set("Cache-Control", "no-store")?;
            Ok(response)
        }
        (_, Method::Patch) if roles_account_id.is_some() => {
            if !csrf_is_valid(&request, &user)? {
                return api_error(origin.as_deref(), 403, "CSRF_INVALID", "sessão inválida");
            }
            if !authorize_user(&user, AuthorizationAction::ManageRoles, None, None) {
                return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
            }
            let target = roles_account_id.unwrap_or_default();
            let body = request.bytes().await?;
            if body.len() > 2048 {
                return api_error(
                    origin.as_deref(),
                    413,
                    "PAYLOAD_TOO_LARGE",
                    "pedido acima do limite",
                );
            }
            let input = match serde_json::from_slice::<UpdateAccountRolesInput>(&body) {
                Ok(input) => input,
                Err(_) => {
                    return api_error(origin.as_deref(), 400, "INVALID_INPUT", "papéis inválidos");
                }
            };
            let mut requested = HashSet::new();
            for role in input.roles {
                if !matches!(role.as_str(), "member" | "moderator" | "site_admin") {
                    return api_error(origin.as_deref(), 400, "INVALID_ROLE", "papel desconhecido");
                }
                requested.insert(role);
            }
            requested.insert("member".to_owned());
            let target_id = worker::D1Type::Text(target);
            let exists = database
                .prepare("SELECT id FROM forum_accounts WHERE id = ?1")
                .bind_refs([&target_id])?
                .first::<String>(Some("id"))
                .await?
                .is_some();
            if !exists {
                return api_error(
                    origin.as_deref(),
                    404,
                    "ACCOUNT_NOT_FOUND",
                    "conta não encontrada",
                );
            }
            let mut requested: Vec<_> = requested.into_iter().collect();
            requested.sort();
            let (existing_roles, _) = account_roles_and_permissions(&database, target).await?;
            let revoked_roles: Vec<_> = existing_roles
                .iter()
                .map(|role| role.as_str())
                .filter(|role| !requested.iter().any(|requested| requested == role))
                .collect();
            if revoked_roles.contains(&"site_admin") {
                let admin_count = database
                    .prepare("SELECT COUNT(DISTINCT account_id) AS total FROM site_account_roles WHERE role_key = 'site_admin'")
                    .first::<u32>(Some("total"))
                    .await?
                    .unwrap_or(0);
                if admin_count <= 1 {
                    return api_error(
                        origin.as_deref(),
                        409,
                        "LAST_SITE_ADMIN",
                        "não é possível remover o último papel de administrador do site",
                    );
                }
            }
            let requested_json = serde_json::to_string(&requested)
                .map_err(|_| worker::Error::RustError("papéis inválidos".to_owned()))?;
            let requested_value = worker::D1Type::Text(&requested_json);
            let actor = worker::D1Type::Text(&user.account.id);
            database
                .prepare("DELETE FROM site_account_roles WHERE account_id = ?1 AND role_key NOT IN (SELECT value FROM json_each(?2)) AND NOT (role_key = 'site_admin' AND (SELECT COUNT(DISTINCT account_id) FROM site_account_roles WHERE role_key = 'site_admin') <= 1)")
                .bind_refs([&target_id, &requested_value])?
                .run()
                .await?;
            for role in requested {
                let role_value = worker::D1Type::Text(&role);
                let source = worker::D1Type::Text("site_admin");
                let grant = database
                    .prepare("INSERT OR IGNORE INTO site_account_roles (account_id, role_key, granted_by_account_id, grant_source) SELECT ?1, role_key, ?2, ?3 FROM site_roles WHERE role_key = ?4")
                    .bind_refs([&target_id, &actor, &source, &role_value])?
                    .run()
                    .await?;
                if grant.meta()?.and_then(|meta| meta.changes).unwrap_or(0) > 0 {
                    let audit_id_value = uuid::Uuid::new_v4().to_string();
                    let audit_id = worker::D1Type::Text(&audit_id_value);
                    let action = worker::D1Type::Text("grant");
                    database
                        .prepare("INSERT INTO site_role_assignment_audit (id, actor_account_id, target_account_id, role_key, action, grant_source) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
                        .bind_refs([&audit_id, &actor, &target_id, &role_value, &action, &source])?
                        .run()
                        .await?;
                }
            }
            let (roles, _) = account_roles_and_permissions(&database, target).await?;
            for revoked_role in revoked_roles {
                let audit_id_value = uuid::Uuid::new_v4().to_string();
                let audit_id = worker::D1Type::Text(&audit_id_value);
                let actor = worker::D1Type::Text(&user.account.id);
                let target_id = worker::D1Type::Text(target);
                let role_key = worker::D1Type::Text(revoked_role);
                let action = worker::D1Type::Text("revoke");
                let source = worker::D1Type::Text("site_admin");
                database.prepare("INSERT INTO site_role_assignment_audit (id, actor_account_id, target_account_id, role_key, action, grant_source) SELECT ?1, ?2, ?3, ?4, ?5, ?6 WHERE NOT EXISTS (SELECT 1 FROM site_account_roles WHERE account_id = ?3 AND role_key = ?4)")
                    .bind_refs([&audit_id, &actor, &target_id, &role_key, &action, &source])?.run().await?;
            }
            let mut response = Response::from_json(&roles)?;
            api_cors_headers(&mut response, origin.as_deref())?;
            response.headers_mut().set("Cache-Control", "no-store")?;
            Ok(response)
        }
        _ => api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        ),
    }
}

#[derive(Deserialize)]
struct SiteAccountDatabaseRecord {
    id: String,
    email: Option<String>,
    display_name: String,
}

#[derive(Deserialize)]
struct UpdateAccountRolesInput {
    roles: Vec<String>,
}

#[derive(Deserialize)]
struct SocialMediaKey {
    object_key: String,
}

async fn handle_list_social_media(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if origin.is_some() && !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para ver sua biblioteca",
            );
        }
    };
    if !authorization::authorize_media_read(
        Some(&authorization_subject(&user)),
        MediaAttributes {
            owner_account_id: &user.account.id,
            is_published: false,
        },
    )
    .allowed
    {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let database = env.d1("DB")?;
    let owner = worker::D1Type::Text(&user.account.id);
    let rows = database
        .prepare("SELECT id, original_name, content_type, byte_size, sha256, created_at FROM forum_media WHERE owner_account_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 100")
        .bind_refs([&owner])?
        .all()
        .await?
        .results::<SocialMediaListRecord>()?;
    let api_base = configured_base_url(env, "PUBLIC_API_URL")?;
    let media: Vec<SocialMediaRecord> = rows
        .into_iter()
        .map(|record| SocialMediaRecord {
            url: format!("{api_base}{SOCIAL_MEDIA_PATH}/{}", record.id),
            id: record.id,
            original_name: record.original_name,
            content_type: record.content_type,
            byte_size: record.byte_size,
            sha256: record.sha256,
            created_at: record.created_at,
        })
        .collect();
    let mut response = Response::from_json(&media)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_upload_social_media(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let content_length = request
        .headers()
        .get("Content-Length")?
        .and_then(|value| value.parse::<usize>().ok());
    let Some(content_length) = content_length else {
        return api_error(
            origin.as_deref(),
            411,
            "CONTENT_LENGTH_REQUIRED",
            "o envio precisa informar o tamanho do arquivo",
        );
    };
    if content_length > MAX_SOCIAL_VIDEO_BYTES + 64 * 1024 {
        return api_error(
            origin.as_deref(),
            413,
            "MEDIA_TOO_LARGE",
            "o arquivo deve ter no máximo 50 MiB",
        );
    }
    if !request.headers().get("Content-Type")?.is_some_and(|value| {
        value
            .to_ascii_lowercase()
            .starts_with("multipart/form-data;")
    }) {
        return api_error(
            origin.as_deref(),
            415,
            "UNSUPPORTED_MEDIA_TYPE",
            "envie um arquivo pelo formulário",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para enviar uma imagem",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !authorize_user(&user, AuthorizationAction::UploadMedia, None, None) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let form = match request.form_data().await {
        Ok(form) => form,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_MULTIPART",
                "não foi possível ler o arquivo enviado",
            );
        }
    };
    let file = match form.get("file") {
        Some(worker::FormEntry::File(file)) => file,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "MISSING_FILE",
                "selecione uma imagem",
            );
        }
    };
    if file.size() == 0 || file.size() > MAX_SOCIAL_VIDEO_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "MEDIA_TOO_LARGE",
            "o arquivo deve ter entre 1 byte e 50 MiB",
        );
    }
    let declared_content_type = file.type_().to_ascii_lowercase();
    let bytes = file.bytes().await?;
    if bytes.is_empty() || bytes.len() > MAX_SOCIAL_VIDEO_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "MEDIA_TOO_LARGE",
            "o arquivo deve ter entre 1 byte e 50 MiB",
        );
    }
    let format = crate::social_media::detect_image_format(&bytes)
        .or_else(|| crate::social_media::detect_video_format(&bytes))
        .or_else(|| crate::social_media::detect_caption_format(&bytes));
    let Some(format) = format else {
        return api_error(
            origin.as_deref(),
            415,
            "INVALID_IMAGE",
            "use uma imagem ou vídeo em formato suportado",
        );
    };
    if format.content_type.starts_with("image/") && bytes.len() > MAX_SOCIAL_MEDIA_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "MEDIA_TOO_LARGE",
            "a imagem deve ter no máximo 5 MiB",
        );
    }
    if declared_content_type != format.content_type {
        return api_error(
            origin.as_deref(),
            415,
            "IMAGE_TYPE_MISMATCH",
            "o formato real da imagem não corresponde ao tipo declarado",
        );
    }
    let id = uuid::Uuid::new_v4().to_string();
    let object_key = format!(
        "social-media/{}/{}.{}",
        user.account.id, id, format.extension
    );
    let original_name = crate::social_media::safe_original_name(&file.name());
    let digest = Sha256::digest(&bytes);
    let checksum = digest.to_vec();
    let sha256 = crate::social_media::sha256_hex(&bytes);
    let byte_size_value = bytes.len();
    let database = env.d1("DB")?;
    let bucket = env.bucket("OBJECTS")?;
    let stored_object = bucket
        .put(&object_key, bytes)
        .http_metadata(worker::HttpMetadata {
            content_type: Some(format.content_type.to_owned()),
            content_disposition: Some("inline".to_owned()),
            cache_control: Some("private, no-store".to_owned()),
            ..Default::default()
        })
        .sha256(checksum)
        .execute()
        .await;
    if stored_object.is_err() {
        return api_error(
            origin.as_deref(),
            503,
            "MEDIA_STORAGE_UNAVAILABLE",
            "não foi possível armazenar a imagem agora",
        );
    }
    let media_id = worker::D1Type::Text(&id);
    let owner = worker::D1Type::Text(&user.account.id);
    let key = worker::D1Type::Text(&object_key);
    let name = worker::D1Type::Text(&original_name);
    let content_type = worker::D1Type::Text(format.content_type);
    let byte_size = worker::D1Type::Integer(byte_size_value as i32);
    let checksum = worker::D1Type::Text(&sha256);
    let stored_record = async {
        database
            .prepare("INSERT INTO forum_media (id, owner_account_id, object_key, original_name, content_type, byte_size, sha256) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")
            .bind_refs([&media_id, &owner, &key, &name, &content_type, &byte_size, &checksum])?
            .run()
            .await?;
        Ok::<(), worker::Error>(())
    }
    .await;
    if stored_record.is_err() {
        let _ = bucket.delete(&object_key).await;
        return api_error(
            origin.as_deref(),
            500,
            "MEDIA_METADATA_UNAVAILABLE",
            "não foi possível registrar a imagem agora",
        );
    }
    let api_base = configured_base_url(env, "PUBLIC_API_URL")?;
    let mut response = Response::from_json(&SocialMediaUploadResponse {
        id: id.clone(),
        original_name,
        content_type: format.content_type.to_owned(),
        byte_size: byte_size_value,
        sha256,
        url: format!("{api_base}{SOCIAL_MEDIA_PATH}/{id}"),
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_get_social_media(request: Request, env: &Env, media_id: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if request.method() == Method::Options {
        if origin.is_some() && !request_origin_allowed(origin.as_deref(), env) {
            return api_error(
                origin.as_deref(),
                403,
                "ORIGIN_NOT_ALLOWED",
                "origem não permitida",
            );
        }
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get || uuid::Uuid::parse_str(media_id).is_err() {
        return api_error(
            origin.as_deref(),
            404,
            "MEDIA_NOT_FOUND",
            "imagem não encontrada",
        );
    }
    if origin.is_some() && !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    let database = env.d1("DB")?;
    let id = worker::D1Type::Text(media_id);
    let record = database.prepare("SELECT owner_account_id, object_key, content_type, byte_size, sha256, published_at FROM forum_media WHERE id = ?1")
        .bind_refs([&id])?.first::<SocialMediaObjectRecord>(None).await?;
    let Some(record) = record else {
        return api_error(
            origin.as_deref(),
            404,
            "MEDIA_NOT_FOUND",
            "imagem não encontrada",
        );
    };
    let owner = authenticated_user(&request, env).await.ok().flatten();
    let subject = owner.as_ref().map(authorization_subject);
    let is_public = record.published_at.is_some();
    if !authorization::authorize_media_read(
        subject.as_ref(),
        MediaAttributes {
            owner_account_id: &record.owner_account_id,
            is_published: is_public,
        },
    )
    .allowed
    {
        return api_error(
            origin.as_deref(),
            404,
            "MEDIA_NOT_FOUND",
            "imagem não encontrada",
        );
    }
    let bucket = env.bucket("OBJECTS")?;
    let range = if record.content_type.starts_with("video/") {
        if let Some(value) = request.headers().get("Range")? {
            let Some((start, end)) = crate::social_media::byte_range(&value, record.byte_size)
            else {
                let mut response = Response::empty()?.with_status(416);
                response
                    .headers_mut()
                    .set("Content-Range", &format!("bytes */{}", record.byte_size))?;
                return Ok(response);
            };
            Some((start, end))
        } else {
            None
        }
    } else {
        None
    };
    let getter = bucket.get(&record.object_key);
    let getter = if let Some((start, end)) = range {
        getter.range(worker::Range::OffsetWithLength {
            offset: start,
            length: end - start + 1,
        })
    } else {
        getter
    };
    let object = getter.execute().await?;
    let Some(object) = object else {
        return api_error(
            origin.as_deref(),
            404,
            "MEDIA_NOT_FOUND",
            "imagem não encontrada",
        );
    };
    let Some(body) = object.body() else {
        return api_error(
            origin.as_deref(),
            404,
            "MEDIA_NOT_FOUND",
            "imagem não encontrada",
        );
    };
    let mut response = Response::from_body(body.response_body()?)?;
    if let Some((start, end)) = range {
        response = response.with_status(206);
        response.headers_mut().set(
            "Content-Range",
            &format!("bytes {start}-{end}/{}", record.byte_size),
        )?;
        response
            .headers_mut()
            .set("Content-Length", &(end - start + 1).to_string())?;
    }
    let headers = response.headers_mut();
    if record.content_type.starts_with("video/") {
        headers.set("Accept-Ranges", "bytes")?;
    }
    headers.set("Content-Type", &record.content_type)?;
    headers.set(
        "Cache-Control",
        if is_public {
            "public, max-age=86400, immutable"
        } else {
            "private, no-store"
        },
    )?;
    headers.set("Content-Disposition", "inline")?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("Cross-Origin-Resource-Policy", "cross-origin")?;
    headers.set("ETag", &format!("\"{}\"", record.sha256))?;
    if origin.is_some() {
        api_cors_headers(&mut response, origin.as_deref())?;
    }
    Ok(response)
}

async fn handle_list_comments(request: Request, env: &Env, post_id: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let Some(posts) = load_social_posts_by_id(env, post_id).await? else {
        return api_error(
            origin.as_deref(),
            404,
            "NOT_FOUND",
            "publicação não encontrada",
        );
    };
    let _ = posts;
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let post = worker::D1Type::Text(post_id);
    let status = worker::D1Type::Text("published");
    let viewer = authenticated_user(&request, env)
        .await?
        .filter(|u| u.active);
    let viewer_id = worker::D1Type::Text(viewer.as_ref().map_or("", |u| u.account.id.as_str()));
    let result = database
        .prepare("SELECT c.id, c.post_id, c.author_account_id, a.handle AS author_handle, c.parent_comment_id, c.body_markdown, a.display_name AS author_display_name, a.avatar_url AS author_avatar_url, c.created_at, q.id AS quote_post_id, q.title AS quote_post_title, q.body_markdown AS quote_post_body_markdown, q.author_account_id AS quote_post_author_account_id, q.author_display_name AS quote_post_author_display_name, q.author_avatar_url AS quote_post_author_avatar_url FROM forum_comments c JOIN forum_accounts a ON a.id = c.author_account_id LEFT JOIN forum_posts q ON q.id=c.quote_post_id AND q.status='published' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?3 AND b.target_account_id=q.author_account_id) OR (b.actor_account_id=q.author_account_id AND b.target_account_id=?3)) WHERE c.post_id = ?1 AND c.status = ?2 ORDER BY c.created_at, c.id LIMIT 100")
        .bind_refs([&post, &status, &viewer_id])?
        .all()
        .await;
    let comments = match result.and_then(|result| result.results::<SocialCommentRecord>()) {
        Ok(comments) => comments,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "não foi possível carregar a conversa",
            );
        }
    };
    let mut response = Response::from_json(&comments)?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_create_comment(mut request: Request, env: &Env, post_id: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UNSUPPORTED_MEDIA_TYPE",
            "envie JSON",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para comentar",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !authorize_user(&user, AuthorizationAction::CreateComment, None, None) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let body = request.bytes().await?;
    if body.len() > MAX_SOCIAL_WRITE_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "comentário acima do limite",
        );
    }
    let input = match serde_json::from_slice::<CreateCommentInput>(&body) {
        Ok(input) => input,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_INPUT",
                "comentário inválido",
            );
        }
    };
    if crate::social_domain::validate_markdown(&input.body_markdown, 5000).is_err()
        && !(input.body_markdown.trim().is_empty() && input.quote_post_id.is_some())
    {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_CONTENT",
            "comentário vazio ou acima do limite",
        );
    }
    let Some(_) = load_social_posts_by_id(env, post_id).await? else {
        return api_error(
            origin.as_deref(),
            404,
            "NOT_FOUND",
            "publicação não encontrada",
        );
    };
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let quote_id = if let Some(value) = input.quote_post_id.as_deref() {
        if !uuid::Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value) {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_QUOTE",
                "publicação citada inválida",
            );
        }
        let visible = database.prepare("SELECT 1 AS visible FROM forum_posts p WHERE p.id=?1 AND p.status='published' AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=p.author_account_id) OR (b.actor_account_id=p.author_account_id AND b.target_account_id=?2)) AND NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?2 AND m.target_account_id=p.author_account_id)")
            .bind_refs([&worker::D1Type::Text(value), &worker::D1Type::Text(&user.account.id)])?
            .first::<i64>(Some("visible")).await?;
        if visible.is_none() {
            return api_error(
                origin.as_deref(),
                404,
                "QUOTE_NOT_FOUND",
                "publicação citada não encontrada",
            );
        }
        Some(value)
    } else {
        None
    };
    let parent_comment_id = match input.parent_comment_id.as_deref() {
        Some(value) => {
            let Ok(parsed) = uuid::Uuid::parse_str(value) else {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_PARENT_COMMENT",
                    "resposta de destino inválida",
                );
            };
            if parsed.to_string() != value {
                return api_error(
                    origin.as_deref(),
                    400,
                    "INVALID_PARENT_COMMENT",
                    "resposta de destino inválida",
                );
            }
            let parent_id = worker::D1Type::Text(value);
            let post = worker::D1Type::Text(post_id);
            let account = worker::D1Type::Text(&user.account.id);
            let parent_author = database
                .prepare("SELECT c.author_account_id FROM forum_comments c JOIN forum_accounts a ON a.id = c.author_account_id WHERE c.id = ?1 AND c.post_id = ?2 AND c.status = 'published' AND a.status = 'active' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?3 AND b.target_account_id = c.author_account_id) OR (b.actor_account_id = c.author_account_id AND b.target_account_id = ?3)) AND NOT EXISTS (SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id = ?3 AND m.target_account_id = c.author_account_id)")
                .bind_refs([&parent_id, &post, &account])?
                .first::<String>(Some("author_account_id"))
                .await?;
            let Some(parent_author) = parent_author else {
                return api_error(
                    origin.as_deref(),
                    404,
                    "PARENT_COMMENT_NOT_FOUND",
                    "resposta de destino não encontrada",
                );
            };
            Some((value.to_owned(), parent_author))
        }
        None => None,
    };
    let comment_id = uuid::Uuid::new_v4().to_string();
    let id = worker::D1Type::Text(&comment_id);
    let post = worker::D1Type::Text(post_id);
    let account = worker::D1Type::Text(&user.account.id);
    let markdown = worker::D1Type::Text(
        if input.body_markdown.trim().is_empty() && quote_id.is_some() {
            " "
        } else {
            &input.body_markdown
        },
    );
    let quote = worker::D1Type::Text(quote_id.unwrap_or(""));
    let parent = worker::D1Type::Text(
        parent_comment_id
            .as_ref()
            .map(|(parent_id, _)| parent_id.as_str())
            .unwrap_or(""),
    );
    let insert = database.prepare("INSERT INTO forum_comments (id, post_id, author_account_id, body_markdown, parent_comment_id, quote_post_id) VALUES (?1, ?2, ?3, ?4, NULLIF(?5, ''), NULLIF(?6, ''))")
        .bind_refs([&id, &post, &account, &markdown, &parent, &quote])?;
    #[derive(Deserialize)]
    struct ReplyIdentity {
        actor_did: String,
        root_uri: String,
        root_cid: String,
        parent_uri: String,
        parent_cid: String,
        created_at: String,
    }
    let reply_identity = database.prepare("SELECT a.atproto_did AS actor_did, 'at://' || root.atproto_did || '/app.bsky.feed.post/' || l.rkey AS root_uri, r.cid AS root_cid, CASE WHEN ?3 = '' THEN 'at://' || root.atproto_did || '/app.bsky.feed.post/' || l.rkey ELSE 'at://' || ca.atproto_did || '/app.bsky.feed.post/' || cl.rkey END AS parent_uri, CASE WHEN ?3 = '' THEN r.cid ELSE cr.cid END AS parent_cid, strftime('%Y-%m-%dT%H:%M:%fZ', CURRENT_TIMESTAMP) AS created_at FROM atproto_native_posts l JOIN forum_accounts root ON root.id = l.account_id JOIN atproto_repo_records r ON r.account_id = l.account_id AND r.rkey = l.rkey AND r.collection = 'app.bsky.feed.post' JOIN forum_accounts a ON a.id = ?1 LEFT JOIN atproto_native_comments cl ON cl.comment_id = ?3 LEFT JOIN forum_accounts ca ON ca.id = cl.account_id LEFT JOIN atproto_repo_records cr ON cr.account_id = cl.account_id AND cr.rkey = cl.rkey AND cr.collection = 'app.bsky.feed.post' WHERE l.post_id = ?2 AND (?3 = '' OR cl.comment_id IS NOT NULL)")
        .bind_refs([&account, &post, &parent])?.first::<ReplyIdentity>(None).await?;
    let stored = if let Some(identity) = reply_identity {
        let random = uuid::Uuid::new_v4();
        let clock = u16::from_be_bytes([random.as_bytes()[0], random.as_bytes()[1]]);
        let rkey = atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", clock)
            .ok_or_else(|| worker::Error::RustError("Invalid timestamp".into()))?;
        let text = if input.body_markdown.chars().count() > 300 {
            format!(
                "{}…",
                input.body_markdown.chars().take(299).collect::<String>()
            )
        } else {
            input.body_markdown.clone()
        };
        let record = serde_json::json!({"$type":"app.bsky.feed.post", "text":text, "createdAt":identity.created_at,
            "reply":{"root":{"uri":identity.root_uri,"cid":identity.root_cid},"parent":{"uri":identity.parent_uri,"cid":identity.parent_cid}}});
        let mapping = database.prepare("INSERT INTO atproto_native_comments (comment_id, account_id, rkey) VALUES (?1, ?2, ?3)")
            .bind_refs([&id, &account, &worker::D1Type::Text(&rkey)])?;
        let response = atproto_records_worker::write_records(env, &user.account.id, &identity.actor_did, serde_json::json!({}),
            vec![serde_json::json!({"action":"create", "collection":"app.bsky.feed.post", "rkey":rkey, "value":record})], "createRecord", None, vec![insert, mapping]).await?;
        response.status_code() < 300
    } else {
        insert.run().await.is_ok()
    };
    if !stored {
        return api_error(
            origin.as_deref(),
            500,
            "INTERNAL_SERVER_ERROR",
            "não foi possível comentar agora",
        );
    }
    let post_author = database
        .prepare("SELECT COALESCE(author_account_id, '') AS author_account_id FROM forum_posts WHERE id = ?1")
        .bind_refs([&post])?
        .first::<String>(Some("author_account_id"))
        .await?;
    if let Some(recipient_id) = post_author
        .as_ref()
        .filter(|recipient_id| !recipient_id.is_empty())
    {
        create_social_notification(
            &database,
            recipient_id,
            &user.account.id,
            "comment",
            Some(&comment_id),
        )
        .await?;
    }
    if let Some((_, parent_author)) = parent_comment_id
        && post_author.as_ref() != Some(&parent_author)
    {
        create_social_notification(
            &database,
            &parent_author,
            &user.account.id,
            "comment",
            Some(&comment_id),
        )
        .await?;
    }
    let mut mentioned_handles = HashSet::new();
    for token in input.body_markdown.split_whitespace() {
        let mention = token
            .trim_matches(|character: char| {
                !character.is_ascii_alphanumeric()
                    && character != '-'
                    && character != '_'
                    && character != '@'
            })
            .strip_prefix('@')
            .map(str::to_ascii_lowercase)
            .filter(|handle| !handle.is_empty() && handle.len() <= 32);
        if let Some(handle) = mention.filter(|handle| mentioned_handles.insert(handle.clone())) {
            let handle_param = worker::D1Type::Text(&handle);
            if let Some(recipient_id) = database
                .prepare("SELECT id FROM forum_accounts WHERE handle = ?1 AND status = 'active'")
                .bind_refs([&handle_param])?
                .first::<String>(Some("id"))
                .await?
                .filter(|recipient_id| recipient_id != &user.account.id)
            {
                create_social_notification(
                    &database,
                    &recipient_id,
                    &user.account.id,
                    "mention",
                    Some(&comment_id),
                )
                .await?;
            }
        }
    }
    let mut response = Response::from_json(&CreatedId { id: comment_id })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_create_report(mut request: Request, env: &Env, post_id: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_cors_response(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    if !is_json_request(&request)? {
        return api_error(
            origin.as_deref(),
            415,
            "UNSUPPORTED_MEDIA_TYPE",
            "envie JSON",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para denunciar",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !authorize_user(&user, AuthorizationAction::CreateReport, None, None) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let body = request.bytes().await?;
    if body.len() > 2048 {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "denúncia acima do limite",
        );
    }
    let input = match serde_json::from_slice::<CreateReportInput>(&body) {
        Ok(input) => input,
        Err(_) => return api_error(origin.as_deref(), 400, "INVALID_INPUT", "denúncia inválida"),
    };
    if crate::social_domain::validate_report_reason(&input.reason).is_err() {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_CONTENT",
            "explique o motivo da denúncia em 5 a 1000 caracteres",
        );
    }
    let Some(_) = load_social_posts_by_id(env, post_id).await? else {
        return api_error(
            origin.as_deref(),
            404,
            "NOT_FOUND",
            "publicação não encontrada",
        );
    };
    let id = uuid::Uuid::new_v4().to_string();
    let database = match env.d1("DB") {
        Ok(database) => database,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "serviço indisponível",
            );
        }
    };
    let report = worker::D1Type::Text(&id);
    let post = worker::D1Type::Text(post_id);
    let account = worker::D1Type::Text(&user.account.id);
    let reason = worker::D1Type::Text(input.reason.trim());
    if database
        .prepare("INSERT INTO forum_reports (id, post_id, reporter_account_id, reason, subject_json) SELECT ?1, p.id, ?3, ?4, CASE WHEN r.cid IS NOT NULL THEN json_object('uri', 'at://' || a.atproto_did || '/app.bsky.feed.post/' || n.rkey, 'cid', r.cid) ELSE json_object('$type', 'com.atproto.admin.defs#repoRef', 'did', a.atproto_did) END FROM forum_posts p JOIN forum_accounts a ON a.id = p.author_account_id LEFT JOIN atproto_native_posts n ON n.post_id = p.id LEFT JOIN atproto_repo_records r ON r.account_id = n.account_id AND r.collection = 'app.bsky.feed.post' AND r.rkey = n.rkey WHERE p.id = ?2")
        .bind_refs([&report, &post, &account, &reason])?
        .run()
        .await
        .is_err()
    {
        return api_error(origin.as_deref(), 500, "INTERNAL_SERVER_ERROR", "não foi possível registrar a denúncia");
    }
    let mut response = Response::from_json(&CreatedId { id })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn load_social_posts_by_id(env: &Env, post_id: &str) -> Result<Option<String>> {
    let database = env.d1("DB")?;
    let id = worker::D1Type::Text(post_id);
    let status = worker::D1Type::Text("published");
    database
        .prepare("SELECT id FROM forum_posts WHERE id = ?1 AND status = ?2")
        .bind_refs([&id, &status])?
        .first::<String>(Some("id"))
        .await
}

async fn create_session(
    database: &worker::D1Database,
    account_id: &str,
    session_token: &str,
    csrf_token: &str,
) -> Result<()> {
    let token_hash = hash_token(session_token);
    let hash = worker::D1Type::Text(&token_hash);
    let csrf = worker::D1Type::Text(csrf_token);
    let account = worker::D1Type::Text(account_id);
    database
        .prepare("INSERT INTO forum_sessions (token_hash, csrf_token, account_id, expires_at) VALUES (?1, ?2, ?3, datetime('now', '+30 days'))")
        .bind_refs([&hash, &csrf, &account])?
        .run()
        .await?;
    Ok(())
}

pub(super) async fn authenticated_user(
    request: &Request,
    env: &Env,
) -> Result<Option<AuthenticatedUser>> {
    let Some(token) = cookie_value(request, AUTH_COOKIE)? else {
        return Ok(None);
    };
    let database = env.d1("DB")?;
    let token_hash = hash_token(&token);
    let hash = worker::D1Type::Text(&token_hash);
    let row = database
        .prepare("SELECT a.id, a.display_name, a.avatar_url, a.status, s.csrf_token FROM forum_sessions s JOIN forum_accounts a ON a.id = s.account_id WHERE s.token_hash = ?1 AND s.expires_at > CURRENT_TIMESTAMP")
        .bind_refs([&hash])?
        .first::<AuthenticatedRow>(None)
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let (roles, permissions) = account_roles_and_permissions(&database, &row.id).await?;
    Ok(Some(AuthenticatedUser {
        account: SessionAccount {
            id: row.id.clone(),
            display_name: row.display_name,
            avatar_url: row.avatar_url,
            active: row.status == "active",
            roles,
        },
        csrf_token: row.csrf_token,
        active: row.status == "active",
        permissions,
    }))
}

#[derive(Deserialize)]
struct AuthenticatedRow {
    id: String,
    display_name: String,
    avatar_url: Option<String>,
    status: String,
    csrf_token: String,
}

#[derive(Deserialize)]
struct MobileAccountRow {
    id: String,
    display_name: String,
    avatar_url: Option<String>,
    status: String,
}

fn cookie_value(request: &Request, name: &str) -> Result<Option<String>> {
    let Some(cookie_header) = request.headers().get("Cookie")? else {
        return Ok(None);
    };
    Ok(cookie_header
        .split(';')
        .filter_map(|item| item.trim().split_once('='))
        .find_map(|(key, value)| (key == name && !value.is_empty()).then(|| value.to_owned())))
}

pub(super) fn csrf_is_valid(request: &Request, user: &AuthenticatedUser) -> Result<bool> {
    let Some(provided) = request.headers().get("X-CSRF-Token")? else {
        return Ok(false);
    };
    Ok(constant_time_eq(
        provided.as_bytes(),
        user.csrf_token.as_bytes(),
    ))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0_u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

pub(super) fn request_origin_allowed(origin: Option<&str>, env: &Env) -> bool {
    let allowlist = env
        .var("ALLOWED_ORIGINS")
        .map(|value| value.to_string())
        .unwrap_or_default();
    origin_is_allowed(origin, &allowlist)
}

pub(super) fn is_json_request(request: &Request) -> Result<bool> {
    Ok(request
        .headers()
        .get("Content-Type")?
        .is_some_and(|content_type| {
            content_type
                .to_ascii_lowercase()
                .starts_with("application/json")
        }))
}

fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn hash_token(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn api_preflight(origin: Option<&str>, methods: &str) -> Result<Response> {
    let mut response = Response::empty()?.with_status(204);
    api_cors_headers(&mut response, origin)?;
    response
        .headers_mut()
        .set("Access-Control-Allow-Methods", methods)?;
    response.headers_mut().set(
        "Access-Control-Allow-Headers",
        "Authorization, Content-Type, DPoP, X-CSRF-Token, Idempotency-Key",
    )?;
    response
        .headers_mut()
        .set("Access-Control-Max-Age", "600")?;
    Ok(response)
}

fn api_cors_response(mut response: Response, origin: Option<&str>) -> Result<Response> {
    api_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

pub(super) fn api_cors_headers(response: &mut Response, origin: Option<&str>) -> Result<()> {
    set_cors_headers(response, origin)?;
    response
        .headers_mut()
        .set("Access-Control-Allow-Credentials", "true")?;
    Ok(())
}

pub(super) fn api_error(
    origin: Option<&str>,
    status: u16,
    code: &'static str,
    message: &'static str,
) -> Result<Response> {
    let mut response = Response::from_json(&ApiErrorBody {
        error: message,
        code,
    })?
    .with_status(status);
    api_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

enum SocialLoadError {
    InvalidPagination,
    Storage,
}

#[derive(Deserialize)]
struct SocialMediaIdRow {
    #[allow(dead_code)]
    id: String,
}

#[derive(Deserialize)]
struct SocialProfileRow {
    id: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    banner_url: Option<String>,
    pronouns: String,
    bio: String,
    location: String,
    website_url: Option<String>,
    post_count: i64,
    follower_count: i64,
    following_count: i64,
    followed_by_viewer: i64,
    profile_links: String,
    muted_by_viewer: i64,
    blocked_by_viewer: i64,
    blocked_by_target: i64,
}

#[derive(Deserialize)]
struct SocialAccountRow {
    id: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    followed_by_viewer: i64,
}

#[derive(Deserialize)]
struct SocialNotificationRow {
    id: String,
    kind: String,
    created_at: String,
    read_at: Option<String>,
    actor_id: Option<String>,
    actor_handle: Option<String>,
    actor_display_name: Option<String>,
    actor_avatar_url: Option<String>,
    actor_followed_by_viewer: i64,
    post_id: Option<String>,
    comment_id: Option<String>,
}

async fn handle_social_search(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let query = match request.query::<SocialQuery>() {
        Ok(query) => query,
        Err(_) => return api_error(origin.as_deref(), 400, "INVALID_QUERY", "busca inválida"),
    };
    let term = query.q.as_deref().unwrap_or_default().trim();
    if !(2..=100).contains(&term.chars().count()) || term.chars().any(char::is_control) {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_QUERY",
            "use entre 2 e 100 caracteres",
        );
    }
    let viewer = authenticated_user(&request, env).await.ok().flatten();
    let viewer_id = viewer.as_ref().map(|user| user.account.id.as_str());
    let posts = match load_social_posts(
        env,
        SocialQuery {
            q: Some(term.to_owned()),
            ..query
        },
        viewer_id,
    )
    .await
    {
        Ok(posts) => posts,
        Err(SocialLoadError::InvalidPagination) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_QUERY",
                "busca ou paginação inválida",
            );
        }
        Err(SocialLoadError::Storage) => {
            return api_error(
                origin.as_deref(),
                500,
                "INTERNAL_SERVER_ERROR",
                "não foi possível buscar agora",
            );
        }
    };
    let viewer_id = viewer_id.unwrap_or("");
    let escaped = format!(
        "%{}%",
        term.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let database = env.d1("DB")?;
    let pattern = worker::D1Type::Text(&escaped);
    let viewer_id = worker::D1Type::Text(viewer_id);
    let limit = worker::D1Type::Integer(query.first.unwrap_or(20).clamp(1, 50));
    let people = database.prepare("SELECT a.id, a.handle, a.display_name, a.avatar_url, EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?2 AND f.followed_account_id = a.id) AS followed_by_viewer FROM forum_accounts a WHERE a.status = 'active' AND (LOWER(a.handle) LIKE LOWER(?1) ESCAPE '\\' OR LOWER(a.display_name) LIKE LOWER(?1) ESCAPE '\\') AND a.id <> ?2 AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2)) ORDER BY a.display_name COLLATE NOCASE, a.id LIMIT ?3")
        .bind_refs([&pattern, &viewer_id, &limit])?.all().await?.results::<SocialAccountRow>()?
        .into_iter().map(|row| SocialAccountRecord { id: row.id, handle: row.handle, display_name: row.display_name, avatar_url: row.avatar_url, followed_by_viewer: row.followed_by_viewer > 0 }).collect();
    let mut response = Response::from_json(&SocialSearchResponse { posts, people })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn handle_social_preferences(mut request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, PUT, OPTIONS");
    }
    if !matches!(request.method(), Method::Get | Method::Put) {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    let Some(user) = authenticated_user(&request, env).await? else {
        return api_error(
            origin.as_deref(),
            401,
            "UNAUTHENTICATED",
            "entre na sua conta para acessar as preferências",
        );
    };
    if !user.active {
        return api_error(origin.as_deref(), 403, "ACCOUNT_INACTIVE", "conta inativa");
    }

    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&user.account.id);
    if request.method() == Method::Get {
        let stored = database
            .prepare("SELECT preferences_json FROM forum_social_preferences WHERE account_id = ?1")
            .bind_refs([&account])?
            .first::<String>(Some("preferences_json"))
            .await?;
        let preferences = match stored {
            Some(value) => match serde_json::from_str::<serde_json::Value>(&value) {
                Ok(value) if value.is_object() => value,
                _ => {
                    return api_error(
                        origin.as_deref(),
                        500,
                        "INTERNAL_SERVER_ERROR",
                        "preferências armazenadas inválidas",
                    );
                }
            },
            None => serde_json::json!({}),
        };
        let mut response = Response::from_json(&serde_json::json!({
            "preferences": preferences,
        }))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        return Ok(response);
    }

    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let body = request.bytes().await?;
    if body.len() > MAX_SOCIAL_WRITE_BYTES {
        return api_error(
            origin.as_deref(),
            413,
            "PAYLOAD_TOO_LARGE",
            "preferências acima do limite",
        );
    }
    let preferences = match serde_json::from_slice::<serde_json::Value>(&body) {
        Ok(value) if value.is_object() => value,
        _ => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_PREFERENCES",
                "as preferências devem ser um objeto JSON",
            );
        }
    };
    let serialized = match serde_json::to_string(&preferences) {
        Ok(value) => value,
        Err(_) => {
            return api_error(
                origin.as_deref(),
                400,
                "INVALID_PREFERENCES",
                "preferências inválidas",
            );
        }
    };
    let json = worker::D1Type::Text(&serialized);
    database
        .prepare("INSERT INTO forum_social_preferences (account_id, preferences_json, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP) ON CONFLICT(account_id) DO UPDATE SET preferences_json = excluded.preferences_json, updated_at = CURRENT_TIMESTAMP")
        .bind_refs([&account, &json])?
        .run()
        .await?;

    let mut response = Response::from_json(&serde_json::json!({
        "preferences": preferences,
    }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn handle_social_profile(
    request: Request,
    env: &Env,
    handle: &str,
    section: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let viewer = authenticated_user(&request, env).await.ok().flatten();
    let viewer_id = viewer
        .as_ref()
        .map(|user| user.account.id.as_str())
        .unwrap_or("");
    let database = env.d1("DB")?;
    let handle_param = worker::D1Type::Text(handle);
    let viewer_param = worker::D1Type::Text(viewer_id);
    if let Some(section) = section {
        let blocked = database.prepare("SELECT 1 AS found FROM atproto_effective_blocks b JOIN forum_accounts a ON a.handle = ?1 WHERE (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2) LIMIT 1")
            .bind_refs([&handle_param, &viewer_param])?.first::<i32>(Some("found")).await?.is_some();
        if blocked {
            return api_error(
                origin.as_deref(),
                403,
                "FORBIDDEN",
                "relações indisponíveis",
            );
        }
        let query = request.query::<SocialQuery>().unwrap_or(SocialQuery {
            first: None,
            author: None,
            after: None,
            q: None,
            feed: None,
            topic: None,
            post_type: None,
            filter: None,
        });
        let first_size = query.first.unwrap_or(20).clamp(1, 50) as usize;
        let offset = match query.after.as_deref() {
            None | Some("") => 0,
            Some(cursor) => match cursor.parse::<i32>() {
                Ok(value) if value >= 0 => value,
                _ => return api_error(origin.as_deref(), 400, "INVALID_CURSOR", "cursor inválido"),
            },
        };
        let limit = worker::D1Type::Integer(first_size as i32 + 1);
        let offset_param = worker::D1Type::Integer(offset);
        let list_sql = if section == "followers" {
            "SELECT a.id, a.handle, a.display_name, a.avatar_url, EXISTS(SELECT 1 FROM forum_follows v WHERE v.follower_account_id = ?2 AND v.followed_account_id = a.id) AS followed_by_viewer FROM forum_follows f JOIN forum_accounts target ON target.id = f.followed_account_id JOIN forum_accounts a ON a.id = f.follower_account_id WHERE target.handle = ?1 AND target.status = 'active' AND a.status = 'active' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2)) ORDER BY f.created_at DESC, a.id LIMIT ?3 OFFSET ?4"
        } else {
            "SELECT a.id, a.handle, a.display_name, a.avatar_url, EXISTS(SELECT 1 FROM forum_follows v WHERE v.follower_account_id = ?2 AND v.followed_account_id = a.id) AS followed_by_viewer FROM forum_follows f JOIN forum_accounts follower ON follower.id = f.follower_account_id JOIN forum_accounts a ON a.id = f.followed_account_id WHERE follower.handle = ?1 AND follower.status = 'active' AND a.status = 'active' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2)) ORDER BY f.created_at DESC, a.id LIMIT ?3 OFFSET ?4"
        };
        let mut records = database
            .prepare(list_sql)
            .bind_refs([&handle_param, &viewer_param, &limit, &offset_param])?
            .all()
            .await?
            .results::<SocialAccountRow>()?;
        let has_next_page = records.len() > first_size;
        records.truncate(first_size);
        let page_len = records.len();
        let people = records
            .into_iter()
            .map(|row| SocialAccountRecord {
                id: row.id,
                handle: row.handle,
                display_name: row.display_name,
                avatar_url: row.avatar_url,
                followed_by_viewer: row.followed_by_viewer > 0,
            })
            .collect::<Vec<_>>();
        let mut response = Response::from_json(&serde_json::json!({
            "nodes": people,
            "pageInfo": {
                "hasNextPage": has_next_page,
                "endCursor": (offset + page_len as i32).to_string()
            }
        }))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    let row = database.prepare("SELECT a.id, a.handle, a.display_name, a.avatar_url, a.banner_url, a.pronouns, a.profile_links, a.bio, a.location, a.website_url, (SELECT COUNT(*) FROM forum_posts p WHERE p.author_account_id = a.id AND p.status = 'published') AS post_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id = a.id) AS follower_count, (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id = a.id) AS following_count, EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?2 AND f.followed_account_id = a.id) AS followed_by_viewer, EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id = ?2 AND m.target_account_id = a.id) AS muted_by_viewer, EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE b.actor_account_id = ?2 AND b.target_account_id = a.id) AS blocked_by_viewer, EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE b.actor_account_id = a.id AND b.target_account_id = ?2) AS blocked_by_target FROM forum_accounts a WHERE (a.handle = ?1 OR a.id = ?1) AND a.status = 'active'")
        .bind_refs([&handle_param, &viewer_param])?.first::<SocialProfileRow>(None).await?;
    let Some(row) = row else {
        return api_error(
            origin.as_deref(),
            404,
            "PROFILE_NOT_FOUND",
            "perfil não encontrado",
        );
    };
    let profile = SocialProfileRecord {
        id: row.id.clone(),
        handle: row.handle,
        display_name: row.display_name,
        avatar_url: row.avatar_url,
        banner_url: row.banner_url,
        pronouns: row.pronouns,
        links: serde_json::from_str(&row.profile_links).unwrap_or_default(),
        bio: row.bio,
        location: row.location,
        website_url: row.website_url,
        post_count: row.post_count,
        follower_count: row.follower_count,
        following_count: row.following_count,
        followed_by_viewer: row.followed_by_viewer > 0,
        muted_by_viewer: row.muted_by_viewer > 0,
        blocked_by_viewer: row.blocked_by_viewer > 0,
        blocked_by_target: row.blocked_by_target > 0,
    };
    let posts = if row.blocked_by_viewer > 0 || row.blocked_by_target > 0 {
        SocialPostsPage {
            nodes: Vec::new(),
            page_info: SocialPageInfo {
                has_next_page: false,
                end_cursor: None,
            },
        }
    } else {
        match load_profile_posts(env, &row.id, 20, viewer_id).await {
            Ok(posts) => posts,
            Err(_) => {
                return api_error(
                    origin.as_deref(),
                    500,
                    "INTERNAL_SERVER_ERROR",
                    "não foi possível carregar as publicações",
                );
            }
        }
    };
    let mut response = Response::from_json(&SocialProfileResponse { profile, posts })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn load_profile_posts(
    env: &Env,
    account_id: &str,
    first: i32,
    viewer_id: &str,
) -> std::result::Result<SocialPostsPage, SocialLoadError> {
    let database = env.d1("DB").map_err(|_| SocialLoadError::Storage)?;
    let author = worker::D1Type::Text(account_id);
    let status = worker::D1Type::Text("published");
    let viewer = worker::D1Type::Text(viewer_id);
    let limit = worker::D1Type::Integer(first + 1);
    let mut nodes = database.prepare("SELECT p.id, p.author_account_id, (SELECT a.handle FROM forum_accounts a WHERE a.id = p.author_account_id) AS author_handle, p.title, p.body_markdown, p.author_display_name, p.author_avatar_url, p.project_url, p.published_at, q.id AS quote_post_id, q.title AS quote_post_title, q.body_markdown AS quote_post_body_markdown, q.author_account_id AS quote_post_author_account_id, q.author_display_name AS quote_post_author_display_name, q.author_avatar_url AS quote_post_author_avatar_url, (SELECT COUNT(*) FROM forum_reactions r WHERE r.post_id = p.id) AS reaction_count, (SELECT COUNT(*) FROM forum_comments c WHERE c.post_id = p.id AND c.status = 'published') AS reply_count, (SELECT COUNT(*) FROM forum_reposts rp WHERE rp.post_id = p.id) AS repost_count, (SELECT r.reaction FROM forum_reactions r WHERE r.post_id = p.id AND r.account_id = ?3) AS viewer_reaction, EXISTS(SELECT 1 FROM forum_bookmarks b WHERE b.post_id = p.id AND b.account_id = ?3) AS viewer_has_bookmarked, EXISTS(SELECT 1 FROM forum_reposts rp WHERE rp.post_id = p.id AND rp.account_id = ?3) AS viewer_has_reposted FROM forum_posts p LEFT JOIN forum_posts q ON q.id = p.quote_post_id AND q.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?3 AND b.target_account_id = q.author_account_id) OR (b.actor_account_id = q.author_account_id AND b.target_account_id = ?3)) WHERE p.author_account_id = ?1 AND p.status = ?2 ORDER BY p.published_at DESC, p.id DESC LIMIT ?4").bind_refs([&author, &status, &viewer, &limit]).map_err(|_| SocialLoadError::Storage)?.all().await.map_err(|_| SocialLoadError::Storage)?.results::<SocialPostRecord>().map_err(|_| SocialLoadError::Storage)?;
    let has_next_page = nodes.len() > first as usize;
    nodes.truncate(first as usize);
    let end_cursor = nodes.last().map(|post| {
        crate::social_pagination::encode_cursor(&crate::social_pagination::SocialCursor {
            published_at: post.published_at.clone(),
            post_id: post.id.clone(),
            score: None,
        })
    });
    Ok(SocialPostsPage {
        nodes,
        page_info: SocialPageInfo {
            has_next_page,
            end_cursor,
        },
    })
}

async fn handle_social_relationship(
    request: Request,
    env: &Env,
    target_id: &str,
    relationship: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    let allowed_methods = "POST, DELETE, OPTIONS";
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), allowed_methods);
    }
    if !matches!(request.method(), Method::Post | Method::Delete) {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) if user.active => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para continuar",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let action = if relationship == "follow" {
        AuthorizationAction::ManageFollows
    } else {
        AuthorizationAction::ManageRelationships
    };
    if !authorize_user(&user, action, None, None) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    if target_id == user.account.id {
        return api_error(
            origin.as_deref(),
            400,
            "INVALID_TARGET",
            "não é possível aplicar esta relação à própria conta",
        );
    }
    let database = env.d1("DB")?;
    let target = worker::D1Type::Text(target_id);
    let active = worker::D1Type::Text("active");
    let account_exists = database
        .prepare("SELECT id FROM forum_accounts WHERE id = ?1 AND status = ?2")
        .bind_refs([&target, &active])?
        .first::<String>(Some("id"))
        .await?;
    if account_exists.is_none() {
        return api_error(
            origin.as_deref(),
            404,
            "ACCOUNT_NOT_FOUND",
            "conta não encontrada",
        );
    }
    let actor_id = worker::D1Type::Text(&user.account.id);
    let method = request.method();
    if relationship == "mute" {
        let did = database
            .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
            .bind_refs([&target])?
            .first::<String>(Some("atproto_did"))
            .await?;
        let Some(did) = did else {
            return api_error(
                origin.as_deref(),
                404,
                "ACCOUNT_NOT_FOUND",
                "conta não encontrada",
            );
        };
        social_lists::set_actor_mute(
            &database,
            &user.account.id,
            &did,
            (method == Method::Post).then_some((false, false)),
        )
        .await?;
        let mut response = Response::from_json(&serde_json::json!({"ok":true}))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    if !matches!(relationship, "follow" | "block") {
        return api_error(origin.as_deref(), 404, "NOT_FOUND", "relação inválida");
    }
    if relationship == "follow" && method == Method::Post {
        let blocked = database.prepare("SELECT 1 FROM forum_blocks WHERE (actor_account_id = ?1 AND target_account_id = ?2) OR (actor_account_id = ?2 AND target_account_id = ?1) LIMIT 1").bind_refs([&actor_id, &target])?.first::<i32>(None).await?.is_some();
        if blocked {
            return api_error(
                origin.as_deref(),
                403,
                "RELATIONSHIP_BLOCKED",
                "não é possível seguir esta conta",
            );
        }
    }
    if relationship == "block" {
        return native_block(env, &user.account.id, target_id, method, origin.as_deref()).await;
    }
    if relationship == "follow" {
        #[derive(Deserialize)]
        struct FollowIdentity {
            actor_did: String,
            target_did: String,
            created_at: String,
            rkey: Option<String>,
            following: i64,
        }
        let identity = database.prepare("SELECT a.atproto_did AS actor_did, t.atproto_did AS target_did, strftime('%Y-%m-%dT%H:%M:%fZ', CURRENT_TIMESTAMP) AS created_at, l.rkey, EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id = a.id AND f.followed_account_id = t.id) AS following FROM forum_accounts a JOIN forum_accounts t ON t.id = ?2 LEFT JOIN atproto_native_follows l ON l.account_id = a.id AND l.target_id = t.id WHERE a.id = ?1")
            .bind_refs([&actor_id, &target])?.first::<FollowIdentity>(None).await?;
        let Some(identity) = identity else {
            return api_error(
                origin.as_deref(),
                404,
                "ACCOUNT_NOT_FOUND",
                "conta não encontrada",
            );
        };
        let needs_change = (method == Method::Post && identity.following == 0)
            || (method == Method::Delete && identity.following != 0);
        if needs_change {
            let rkey = match identity.rkey.clone() {
                Some(key) => key,
                None => {
                    let random = uuid::Uuid::new_v4();
                    let clock = u16::from_be_bytes([random.as_bytes()[0], random.as_bytes()[1]]);
                    atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", clock)
                        .ok_or_else(|| worker::Error::RustError("Invalid timestamp".into()))?
                }
            };
            if method == Method::Delete && identity.rkey.is_none() {
                database.prepare("DELETE FROM forum_follows WHERE follower_account_id = ?1 AND followed_account_id = ?2")
                    .bind_refs([&actor_id, &target])?.run().await?;
            } else {
                let (write, extra) = if method == Method::Post {
                    let write = serde_json::json!({"action":"create", "collection":"app.bsky.graph.follow", "rkey":rkey,
                        "value":{"$type":"app.bsky.graph.follow", "subject":identity.target_did, "createdAt":identity.created_at}});
                    let extra = vec![
                        database.prepare("INSERT INTO atproto_native_follows (account_id, target_id, rkey) VALUES (?1, ?2, ?3)")
                            .bind_refs([&actor_id, &target, &worker::D1Type::Text(&rkey)])?,
                        database.prepare("INSERT OR IGNORE INTO forum_follows (follower_account_id, followed_account_id) VALUES (?1, ?2)")
                            .bind_refs([&actor_id, &target])?,
                    ];
                    (write, extra)
                } else {
                    (serde_json::json!({"action":"delete", "collection":"app.bsky.graph.follow", "rkey":rkey}), vec![
                        database.prepare("DELETE FROM atproto_native_follows WHERE account_id = ?1 AND target_id = ?2").bind_refs([&actor_id, &target])?,
                        database.prepare("DELETE FROM forum_follows WHERE follower_account_id = ?1 AND followed_account_id = ?2").bind_refs([&actor_id, &target])?,
                    ])
                };
                let response = atproto_records_worker::write_records(
                    env,
                    &user.account.id,
                    &identity.actor_did,
                    serde_json::json!({}),
                    vec![write],
                    "putRecord",
                    None,
                    extra,
                )
                .await?;
                if response.status_code() >= 300 {
                    return api_error(
                        origin.as_deref(),
                        409,
                        "RELATIONSHIP_CONFLICT",
                        "não foi possível atualizar a relação",
                    );
                }
            }
            if method == Method::Post {
                create_follow_notification(&database, target_id, &user.account.id).await?;
            }
        }
        let mut response = Response::from_json(&serde_json::json!({ "ok": true }))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    api_error(origin.as_deref(), 404, "NOT_FOUND", "relação inválida")
}

#[derive(Deserialize)]
struct BlockIdentity {
    actor_did: String,
    target_did: String,
    created_at: String,
    rkey: Option<String>,
    blocked: i64,
}

async fn native_block(
    env: &Env,
    account_id: &str,
    target_id: &str,
    method: Method,
    origin: Option<&str>,
) -> Result<Response> {
    let db = env.d1("DB")?;
    let actor = worker::D1Type::Text(account_id);
    let target = worker::D1Type::Text(target_id);
    let Some(identity) = db.prepare("SELECT a.atproto_did AS actor_did, t.atproto_did AS target_did, strftime('%Y-%m-%dT%H:%M:%fZ', CURRENT_TIMESTAMP) AS created_at, b.rkey, EXISTS(SELECT 1 FROM forum_blocks f WHERE f.actor_account_id = a.id AND f.target_account_id = t.id) AS blocked FROM forum_accounts a JOIN forum_accounts t ON t.id = ?2 LEFT JOIN atproto_native_blocks b ON b.account_id = a.id AND b.target_id = t.id WHERE a.id = ?1")
        .bind_refs([&actor, &target])?.first::<BlockIdentity>(None).await? else {
        return api_error(origin, 404, "ACCOUNT_NOT_FOUND", "conta não encontrada");
    };
    if (method == Method::Post && identity.blocked == 0)
        || (method == Method::Delete && identity.blocked != 0)
    {
        let (write, extra) = if method == Method::Post {
            let random = uuid::Uuid::new_v4();
            let clock = u16::from_be_bytes([random.as_bytes()[0], random.as_bytes()[1]]);
            let rkey =
                atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", clock)
                    .ok_or_else(|| worker::Error::RustError("Invalid timestamp".into()))?;
            let write = serde_json::json!({"action":"create","collection":"app.bsky.graph.block","rkey":rkey,
                "value":{"$type":"app.bsky.graph.block","subject":identity.target_did,"createdAt":identity.created_at}});
            let extra = vec![
                db.prepare("INSERT INTO atproto_native_blocks (account_id, target_id, rkey) VALUES (?1, ?2, ?3)").bind_refs([&actor, &target, &worker::D1Type::Text(&rkey)])?,
                db.prepare("INSERT OR IGNORE INTO forum_blocks (actor_account_id, target_account_id) VALUES (?1, ?2)").bind_refs([&actor, &target])?,
            ];
            (write, extra)
        } else {
            let Some(rkey) = identity.rkey else {
                db.prepare("DELETE FROM forum_blocks WHERE actor_account_id = ?1 AND target_account_id = ?2").bind_refs([&actor, &target])?.run().await?;
                return block_response(origin);
            };
            (serde_json::json!({"action":"delete","collection":"app.bsky.graph.block","rkey":rkey}), vec![
                db.prepare("DELETE FROM atproto_native_blocks WHERE account_id = ?1 AND target_id = ?2").bind_refs([&actor, &target])?,
                db.prepare("DELETE FROM forum_blocks WHERE actor_account_id = ?1 AND target_account_id = ?2").bind_refs([&actor, &target])?,
            ])
        };
        let response = atproto_records_worker::write_records(
            env,
            account_id,
            &identity.actor_did,
            serde_json::json!({}),
            vec![write],
            "putRecord",
            None,
            extra,
        )
        .await?;
        if response.status_code() >= 300 {
            return api_error(origin, 409, "RELATIONSHIP_CONFLICT", "tente novamente");
        }
    }
    block_response(origin)
}

fn block_response(origin: Option<&str>) -> Result<Response> {
    let mut response = Response::from_json(&serde_json::json!({"ok":true}))?;
    api_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn create_follow_notification(
    database: &worker::D1Database,
    recipient_id: &str,
    actor_id: &str,
) -> Result<()> {
    let id = worker::D1Type::Text(&uuid::Uuid::new_v4().to_string());
    let recipient = worker::D1Type::Text(recipient_id);
    let actor = worker::D1Type::Text(actor_id);
    database.prepare("INSERT INTO forum_notifications (id, recipient_account_id, actor_account_id, kind) SELECT ?1, ?2, ?3, 'follow' WHERE COALESCE((SELECT follows_enabled FROM forum_notification_preferences WHERE account_id = ?2), 1) = 1 AND ?2 <> ?3")
        .bind_refs([&id, &recipient, &actor])?.run().await?;
    Ok(())
}

async fn handle_social_post_interaction(
    mut request: Request,
    env: &Env,
    post_id: &str,
    interaction: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "POST, DELETE, OPTIONS");
    }
    if !matches!(request.method(), Method::Post | Method::Delete) {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) if user.active => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para continuar",
            );
        }
    };
    if !csrf_is_valid(&request, &user)? {
        return api_error(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let action = match interaction {
        "reaction" => AuthorizationAction::ManageReactions,
        "bookmark" => AuthorizationAction::ManageBookmarks,
        "repost" => AuthorizationAction::ManageReposts,
        _ => return api_error(origin.as_deref(), 404, "NOT_FOUND", "ação não encontrada"),
    };
    if !authorize_user(&user, action, None, None) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    let database = env.d1("DB")?;
    let post = worker::D1Type::Text(post_id);
    let status = worker::D1Type::Text("published");
    let author = database.prepare("SELECT author_account_id FROM forum_posts WHERE id = ?1 AND status = ?2 AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?3 AND b.target_account_id = forum_posts.author_account_id) OR (b.actor_account_id = forum_posts.author_account_id AND b.target_account_id = ?3))")
        .bind_refs([&post, &status, &worker::D1Type::Text(&user.account.id)])?.first::<Option<String>>(Some("author_account_id")).await?;
    let Some(author_id) = author else {
        return api_error(
            origin.as_deref(),
            404,
            "NOT_FOUND",
            "publicação não encontrada",
        );
    };
    if matches!(interaction, "reaction" | "repost")
        && native_post_link(env, post_id).await?.is_some()
    {
        return native_engagement(
            request,
            env,
            &user.account.id,
            post_id,
            interaction,
            author_id.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    let actor = worker::D1Type::Text(&user.account.id);
    let mutation = match (interaction, request.method()) {
        ("reaction", Method::Post) => {
            let body = request.bytes().await?;
            if body.len() > 1024 {
                return api_error(
                    origin.as_deref(),
                    413,
                    "PAYLOAD_TOO_LARGE",
                    "reação inválida",
                );
            }
            let input = match serde_json::from_slice::<SocialReactionInput>(&body) {
                Ok(input) if ["like", "love", "insightful"].contains(&input.reaction.as_str()) => {
                    input
                }
                _ => return api_error(origin.as_deref(), 400, "INVALID_INPUT", "reação inválida"),
            };
            let reaction = worker::D1Type::Text(&input.reaction);
            database.prepare("INSERT INTO forum_reactions (account_id, post_id, reaction) VALUES (?1, ?2, ?3) ON CONFLICT(account_id, post_id) DO UPDATE SET reaction = excluded.reaction WHERE forum_reactions.reaction <> excluded.reaction").bind_refs([&actor, &post, &reaction])?.run().await?
        }
        ("reaction", Method::Delete) => {
            database
                .prepare("DELETE FROM forum_reactions WHERE account_id = ?1 AND post_id = ?2")
                .bind_refs([&actor, &post])?
                .run()
                .await?
        }
        ("bookmark", Method::Post) => {
            database
                .prepare(
                    "INSERT OR IGNORE INTO forum_bookmarks (account_id, post_id) VALUES (?1, ?2)",
                )
                .bind_refs([&actor, &post])?
                .run()
                .await?
        }
        ("bookmark", Method::Delete) => {
            database
                .prepare("DELETE FROM forum_bookmarks WHERE account_id = ?1 AND post_id = ?2")
                .bind_refs([&actor, &post])?
                .run()
                .await?
        }
        ("repost", Method::Post) => {
            database
                .prepare(
                    "INSERT OR IGNORE INTO forum_reposts (account_id, post_id) VALUES (?1, ?2)",
                )
                .bind_refs([&actor, &post])?
                .run()
                .await?
        }
        ("repost", Method::Delete) => {
            database
                .prepare("DELETE FROM forum_reposts WHERE account_id = ?1 AND post_id = ?2")
                .bind_refs([&actor, &post])?
                .run()
                .await?
        }
        _ => {
            return api_error(
                origin.as_deref(),
                405,
                "METHOD_NOT_ALLOWED",
                "método não permitido",
            );
        }
    };
    if request.method() == Method::Post
        && mutation.meta()?.and_then(|meta| meta.changes).unwrap_or(0) > 0
        && author_id.as_deref() != Some(&user.account.id)
    {
        let kind = match interaction {
            "reaction" => "reaction",
            "repost" => "repost",
            _ => "",
        };
        if !kind.is_empty()
            && let Some(recipient_id) = author_id.as_deref()
        {
            create_post_notification(&database, recipient_id, &user.account.id, post_id, kind)
                .await?;
        }
    }
    let mut response = Response::from_json(&serde_json::json!({ "ok": true }))?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

#[derive(Deserialize)]
struct EngagementIdentity {
    actor_did: String,
    post_did: String,
    post_rkey: String,
    post_cid: String,
    rkey: Option<String>,
    created_at: String,
}

async fn native_engagement(
    mut request: Request,
    env: &Env,
    account_id: &str,
    post_id: &str,
    interaction: &str,
    author_id: Option<&str>,
    origin: Option<&str>,
) -> Result<Response> {
    let db = env.d1("DB")?;
    let kind = if interaction == "reaction" {
        "like"
    } else {
        "repost"
    };
    let collection = if kind == "like" {
        "app.bsky.feed.like"
    } else {
        "app.bsky.feed.repost"
    };
    let actor = worker::D1Type::Text(account_id);
    let post = worker::D1Type::Text(post_id);
    let Some(identity) = db.prepare("SELECT a.atproto_did AS actor_did, p.atproto_did AS post_did, l.rkey AS post_rkey, r.cid AS post_cid, e.rkey, strftime('%Y-%m-%dT%H:%M:%fZ', CURRENT_TIMESTAMP) AS created_at FROM atproto_native_posts l JOIN forum_accounts p ON p.id = l.account_id JOIN atproto_repo_records r ON r.account_id = l.account_id AND r.collection = 'app.bsky.feed.post' AND r.rkey = l.rkey JOIN forum_accounts a ON a.id = ?1 LEFT JOIN atproto_native_engagement e ON e.account_id = a.id AND e.post_id = l.post_id AND e.kind = ?3 WHERE l.post_id = ?2")
        .bind_refs([&actor, &post, &worker::D1Type::Text(kind)])?.first::<EngagementIdentity>(None).await? else {
        return api_error(origin, 409, "ENGAGEMENT_CONFLICT", "tente novamente");
    };
    let method = request.method();
    let reaction = if interaction == "reaction" && method == Method::Post {
        let bytes = request.bytes().await?;
        match serde_json::from_slice::<SocialReactionInput>(&bytes) {
            Ok(input)
                if bytes.len() <= 1024
                    && ["like", "love", "insightful"].contains(&input.reaction.as_str()) =>
            {
                Some(input.reaction)
            }
            _ => return api_error(origin, 400, "INVALID_INPUT", "reação inválida"),
        }
    } else {
        None
    };
    if !matches!(method, Method::Post | Method::Delete) {
        return api_error(origin, 405, "METHOD_NOT_ALLOWED", "método não permitido");
    }
    let mut changed = false;
    if method == Method::Post && identity.rkey.is_some() {
        if let Some(reaction) = reaction {
            db.prepare(
                "UPDATE forum_reactions SET reaction = ?3 WHERE account_id = ?1 AND post_id = ?2",
            )
            .bind_refs([&actor, &post, &worker::D1Type::Text(&reaction)])?
            .run()
            .await?;
        }
    } else if method == Method::Post {
        let random = uuid::Uuid::new_v4();
        let clock = u16::from_be_bytes([random.as_bytes()[0], random.as_bytes()[1]]);
        let rkey = atproto_records_worker::tid(worker::Date::now().as_millis() * 1000, "", clock)
            .ok_or_else(|| worker::Error::RustError("Invalid timestamp".into()))?;
        let write = serde_json::json!({"action":"create", "collection":collection, "rkey":rkey,
            "value":{"$type":collection, "subject":{"uri":format!("at://{}/app.bsky.feed.post/{}", identity.post_did, identity.post_rkey), "cid":identity.post_cid}, "createdAt":identity.created_at}});
        let native = if let Some(reaction) = reaction {
            db.prepare("INSERT INTO forum_reactions (account_id, post_id, reaction) VALUES (?1, ?2, ?3) ON CONFLICT(account_id, post_id) DO UPDATE SET reaction=excluded.reaction")
                .bind_refs([&actor, &post, &worker::D1Type::Text(&reaction)])?
        } else {
            db.prepare("INSERT OR IGNORE INTO forum_reposts (account_id, post_id) VALUES (?1, ?2)")
                .bind_refs([&actor, &post])?
        };
        let mapping = db.prepare("INSERT INTO atproto_native_engagement (account_id, post_id, kind, rkey) VALUES (?1, ?2, ?3, ?4)")
            .bind_refs([&actor, &post, &worker::D1Type::Text(kind), &worker::D1Type::Text(&rkey)])?;
        let response = atproto_records_worker::write_records(
            env,
            account_id,
            &identity.actor_did,
            serde_json::json!({}),
            vec![write],
            "createRecord",
            None,
            vec![native, mapping],
        )
        .await?;
        if response.status_code() >= 300 {
            return api_error(origin, 409, "ENGAGEMENT_CONFLICT", "tente novamente");
        }
        changed = true;
    } else {
        let table = if kind == "like" {
            "forum_reactions"
        } else {
            "forum_reposts"
        };
        let delete = db
            .prepare(format!(
                "DELETE FROM {table} WHERE account_id = ?1 AND post_id = ?2"
            ))
            .bind_refs([&actor, &post])?;
        if let Some(rkey) = identity.rkey {
            let mapping = db.prepare("DELETE FROM atproto_native_engagement WHERE account_id = ?1 AND post_id = ?2 AND kind = ?3")
                .bind_refs([&actor, &post, &worker::D1Type::Text(kind)])?;
            let write =
                serde_json::json!({"action":"delete", "collection":collection, "rkey":rkey});
            let response = atproto_records_worker::write_records(
                env,
                account_id,
                &identity.actor_did,
                serde_json::json!({}),
                vec![write],
                "deleteRecord",
                None,
                vec![delete, mapping],
            )
            .await?;
            if response.status_code() >= 300 {
                return api_error(origin, 409, "ENGAGEMENT_CONFLICT", "tente novamente");
            }
        } else {
            delete.run().await?;
        }
    }
    if changed && let Some(author) = author_id.filter(|author| *author != account_id) {
        create_post_notification(
            &db,
            author,
            account_id,
            post_id,
            if kind == "like" { "reaction" } else { "repost" },
        )
        .await?;
    }
    let mut response = Response::from_json(&serde_json::json!({"ok":true}))?;
    api_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn create_post_notification(
    database: &worker::D1Database,
    recipient_id: &str,
    actor_id: &str,
    post_id: &str,
    kind: &str,
) -> Result<()> {
    let id = worker::D1Type::Text(&uuid::Uuid::new_v4().to_string());
    let recipient = worker::D1Type::Text(recipient_id);
    let actor = worker::D1Type::Text(actor_id);
    let post = worker::D1Type::Text(post_id);
    let enabled_column = match kind {
        "reaction" => "reactions_enabled",
        "repost" => "reposts_enabled",
        _ => return Ok(()),
    };
    database.prepare(format!("INSERT INTO forum_notifications (id, recipient_account_id, actor_account_id, kind, post_id) SELECT ?1, ?2, ?3, ?4, ?5 WHERE COALESCE((SELECT {enabled_column} FROM forum_notification_preferences WHERE account_id = ?2), 1) = 1 AND ?2 <> ?3"))
        .bind_refs([&id, &recipient, &actor, &worker::D1Type::Text(kind), &post])?.run().await?;
    Ok(())
}

async fn create_social_notification(
    database: &worker::D1Database,
    recipient_id: &str,
    actor_id: &str,
    kind: &str,
    comment_id: Option<&str>,
) -> Result<()> {
    let enabled_column = match kind {
        "comment" => "comments_enabled",
        "mention" => "mentions_enabled",
        _ => return Ok(()),
    };
    let id = worker::D1Type::Text(&uuid::Uuid::new_v4().to_string());
    let recipient = worker::D1Type::Text(recipient_id);
    let actor = worker::D1Type::Text(actor_id);
    let kind_value = worker::D1Type::Text(kind);
    let comment = worker::D1Type::Text(comment_id.unwrap_or(""));
    database.prepare(format!("INSERT INTO forum_notifications (id, recipient_account_id, actor_account_id, kind, comment_id) SELECT ?1, ?2, ?3, ?4, NULLIF(?5, '') WHERE COALESCE((SELECT {enabled_column} FROM forum_notification_preferences WHERE account_id = ?2), 1) = 1 AND ?2 <> ?3"))
        .bind_refs([&id, &recipient, &actor, &kind_value, &comment])?.run().await?;
    Ok(())
}

async fn handle_social_notifications(
    mut request: Request,
    env: &Env,
    path: &str,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        );
    }
    let operation = path.strip_prefix("/social/notifications").unwrap_or("");
    if request.method() == Method::Options {
        return api_preflight(origin.as_deref(), "GET, POST, PATCH, OPTIONS");
    }
    if !is_local(env) && !rate_limit_allowed(&request, env).await {
        return api_error(
            origin.as_deref(),
            429,
            "RATE_LIMITED",
            "limite de requisições excedido",
        );
    }
    let user = match authenticated_user(&request, env).await {
        Ok(Some(user)) if user.active => user,
        _ => {
            return api_error(
                origin.as_deref(),
                401,
                "UNAUTHENTICATED",
                "entre na conta para ver notificações",
            );
        }
    };
    let database = env.d1("DB")?;
    let account = worker::D1Type::Text(&user.account.id);
    if operation == "/preferences" {
        match request.method() {
            Method::Get => {
                let row = database.prepare("SELECT follows_enabled, comments_enabled, reactions_enabled, reposts_enabled, mentions_enabled FROM forum_notification_preferences WHERE account_id = ?1")
                    .bind_refs([&account])?.first::<SocialNotificationPreferencesRow>(None).await?.map(Into::into);
                let preferences = row.unwrap_or(SocialNotificationPreferencesInput {
                    follows_enabled: true,
                    comments_enabled: true,
                    reactions_enabled: true,
                    reposts_enabled: true,
                    mentions_enabled: true,
                });
                let mut response = Response::from_json(&preferences)?;
                api_cors_headers(&mut response, origin.as_deref())?;
                response.headers_mut().set("Cache-Control", "no-store")?;
                return Ok(response);
            }
            Method::Patch => {
                if !csrf_is_valid(&request, &user)? {
                    return api_error(
                        origin.as_deref(),
                        403,
                        "CSRF_INVALID",
                        "sessão inválida; atualize a página",
                    );
                }
                if !authorize_user(
                    &user,
                    AuthorizationAction::ManageOwnNotifications,
                    None,
                    None,
                ) {
                    return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
                }
                let body = request.bytes().await?;
                let preferences =
                    match serde_json::from_slice::<SocialNotificationPreferencesInput>(&body) {
                        Ok(input) if body.len() <= 2048 => input,
                        _ => {
                            return api_error(
                                origin.as_deref(),
                                400,
                                "INVALID_INPUT",
                                "preferências inválidas",
                            );
                        }
                    };
                let follows = worker::D1Type::Integer(i32::from(preferences.follows_enabled));
                let comments = worker::D1Type::Integer(i32::from(preferences.comments_enabled));
                let reactions = worker::D1Type::Integer(i32::from(preferences.reactions_enabled));
                let reposts = worker::D1Type::Integer(i32::from(preferences.reposts_enabled));
                let mentions = worker::D1Type::Integer(i32::from(preferences.mentions_enabled));
                database.prepare("INSERT INTO forum_notification_preferences (account_id, follows_enabled, comments_enabled, reactions_enabled, reposts_enabled, mentions_enabled, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP) ON CONFLICT(account_id) DO UPDATE SET follows_enabled = excluded.follows_enabled, comments_enabled = excluded.comments_enabled, reactions_enabled = excluded.reactions_enabled, reposts_enabled = excluded.reposts_enabled, mentions_enabled = excluded.mentions_enabled, updated_at = CURRENT_TIMESTAMP")
                    .bind_refs([&account, &follows, &comments, &reactions, &reposts, &mentions])?.run().await?;
                let mut response = Response::from_json(&preferences)?;
                api_cors_headers(&mut response, origin.as_deref())?;
                response.headers_mut().set("Cache-Control", "no-store")?;
                return Ok(response);
            }
            _ => {
                return api_error(
                    origin.as_deref(),
                    405,
                    "METHOD_NOT_ALLOWED",
                    "método não permitido",
                );
            }
        }
    }
    if operation == "/read-all" {
        if request.method() != Method::Post {
            return api_error(
                origin.as_deref(),
                405,
                "METHOD_NOT_ALLOWED",
                "método não permitido",
            );
        }
        if !csrf_is_valid(&request, &user)? {
            return api_error(
                origin.as_deref(),
                403,
                "CSRF_INVALID",
                "sessão inválida; atualize a página",
            );
        }
        if !authorize_user(
            &user,
            AuthorizationAction::ManageOwnNotifications,
            None,
            None,
        ) {
            return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
        }
        database.batch(vec![
            database.prepare("UPDATE forum_notifications SET read_at = CURRENT_TIMESTAMP WHERE recipient_account_id = ?1 AND read_at IS NULL").bind_refs([&account])?,
            database.prepare("UPDATE atproto_activity_notifications SET read_at = CURRENT_TIMESTAMP WHERE recipient_account_id = ?1 AND read_at IS NULL").bind_refs([&account])?,
        ]).await?;
        let mut response = Response::from_json(&serde_json::json!({"ok": true}))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    if let Some(notification_path) = operation.strip_prefix('/') {
        let Some(id) = notification_path.strip_suffix("/read") else {
            return api_error(
                origin.as_deref(),
                404,
                "NOT_FOUND",
                "notificação não encontrada",
            );
        };
        if uuid::Uuid::parse_str(id).is_err() || request.method() != Method::Patch {
            return api_error(
                origin.as_deref(),
                404,
                "NOT_FOUND",
                "notificação não encontrada",
            );
        }
        if !csrf_is_valid(&request, &user)? {
            return api_error(
                origin.as_deref(),
                403,
                "CSRF_INVALID",
                "sessão inválida; atualize a página",
            );
        }
        if !authorize_user(
            &user,
            AuthorizationAction::ManageOwnNotifications,
            None,
            None,
        ) {
            return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
        }
        let body = request.bytes().await?;
        let input = match serde_json::from_slice::<SocialNotificationReadInput>(&body) {
            Ok(input) if body.len() <= 1024 => input,
            _ => return api_error(origin.as_deref(), 400, "INVALID_INPUT", "estado inválido"),
        };
        let id = worker::D1Type::Text(id);
        let changed = if input.read {
            database.prepare("UPDATE forum_notifications SET read_at = COALESCE(read_at, CURRENT_TIMESTAMP) WHERE id = ?1 AND recipient_account_id = ?2").bind_refs([&id, &account])?.run().await?
        } else {
            database.prepare("UPDATE forum_notifications SET read_at = NULL WHERE id = ?1 AND recipient_account_id = ?2").bind_refs([&id, &account])?.run().await?
        };
        if changed.meta()?.and_then(|meta| meta.changes).unwrap_or(0) == 0 {
            return api_error(
                origin.as_deref(),
                404,
                "NOT_FOUND",
                "notificação não encontrada",
            );
        }
        let mut response = Response::from_json(&serde_json::json!({"ok": true}))?;
        api_cors_headers(&mut response, origin.as_deref())?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        return Ok(response);
    }
    if request.method() != Method::Get {
        return api_error(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        );
    }
    if !authorize_user(&user, AuthorizationAction::ReadOwnNotifications, None, None) {
        return api_error(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    use crate::social_pagination::{SocialCursor, decode_cursor, encode_cursor};
    let query = request.query::<SocialQuery>().unwrap_or(SocialQuery {
        first: None,
        author: None,
        after: None,
        q: None,
        feed: None,
        topic: None,
        post_type: None,
        filter: None,
    });
    let first = query.first.unwrap_or(20).clamp(1, 50) as usize;
    let filter = query.filter.as_deref().unwrap_or("all");
    if !["all", "unread", "history"].contains(&filter) {
        return api_error(origin.as_deref(), 400, "INVALID_INPUT", "filtro inválido");
    }
    let cursor = match query.after.as_deref() {
        Some(value) => match decode_cursor(value) {
            Some(cursor) => Some(cursor),
            None => {
                return api_error(origin.as_deref(), 400, "INVALID_INPUT", "cursor inválido");
            }
        },
        None => None,
    };
    let feed = query.feed.as_deref().unwrap_or("all");
    if ![
        "all",
        "followers",
        "conversations",
        "activity",
        "people-i-follow",
    ]
    .contains(&feed)
    {
        return api_error(origin.as_deref(), 400, "INVALID_INPUT", "feed inválido");
    }
    let feed = worker::D1Type::Text(feed);
    let all_filter = worker::D1Type::Text(filter);
    let cursor_timestamp = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|cursor| cursor.published_at.as_str())
            .unwrap_or(""),
    );
    let cursor_id = worker::D1Type::Text(
        cursor
            .as_ref()
            .map(|cursor| cursor.post_id.as_str())
            .unwrap_or(""),
    );
    let limit = worker::D1Type::Integer(first as i32 + 1);
    let rows = database.prepare("
      SELECT n.id, n.kind, n.created_at, n.read_at,
        COALESCE(n.post_id, c.post_id) AS post_id, n.comment_id,
        a.id AS actor_id, a.handle AS actor_handle, a.display_name AS actor_display_name,
        a.avatar_url AS actor_avatar_url,
        EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=a.id) AS actor_followed_by_viewer
      FROM atproto_visible_notifications n
      LEFT JOIN forum_comments c ON c.id=n.comment_id
      LEFT JOIN forum_accounts a ON a.id=n.actor_account_id
      WHERE n.recipient_account_id=?1
        AND (n.actor_account_id IS NULL OR NOT EXISTS (
          SELECT 1 FROM atproto_effective_blocks b WHERE
          (b.actor_account_id=?1 AND b.target_account_id=a.id) OR
          (b.actor_account_id=a.id AND b.target_account_id=?1)
        ))
        AND (?2='all' OR (?2='unread' AND n.read_at IS NULL) OR (?2='history' AND n.read_at IS NOT NULL))
        AND (?6='all' OR (?6='followers' AND n.kind='follow')
          OR (?6='conversations' AND n.kind IN ('comment','mention'))
          OR (?6='activity' AND n.kind='subscribed-post')
          OR (?6='people-i-follow' AND EXISTS (
            SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=n.actor_account_id
          )))
        AND (?3='' OR n.created_at<?3 OR (n.created_at=?3 AND n.id<?4))
      ORDER BY n.created_at DESC,n.id DESC LIMIT ?5
    ")
        .bind_refs([&account, &all_filter, &cursor_timestamp, &cursor_id, &limit, &feed])?.all().await?.results::<SocialNotificationRow>()?;
    let has_next_page = rows.len() > first;
    let end_cursor = rows.get(first.saturating_sub(1)).map(|row| {
        encode_cursor(&SocialCursor {
            published_at: row.created_at.clone(),
            post_id: row.id.clone(),
            score: None,
        })
    });
    let nodes = rows
        .into_iter()
        .take(first)
        .map(|row| {
            let actor = row
                .actor_id
                .zip(row.actor_handle)
                .zip(row.actor_display_name)
                .map(|((id, handle), display_name)| SocialAccountRecord {
                    id,
                    handle,
                    display_name,
                    avatar_url: row.actor_avatar_url,
                    followed_by_viewer: row.actor_followed_by_viewer != 0,
                });
            SocialNotificationRecord {
                id: row.id,
                kind: row.kind,
                created_at: row.created_at,
                read_at: row.read_at,
                actor,
                post_id: row.post_id,
                comment_id: row.comment_id,
            }
        })
        .collect::<Vec<_>>();
    let unread_count = database.prepare("SELECT COUNT(*) AS unread_count FROM atproto_visible_notifications n WHERE n.recipient_account_id = ?1 AND n.read_at IS NULL AND (n.actor_account_id IS NULL OR NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?1 AND b.target_account_id = n.actor_account_id) OR (b.actor_account_id = n.actor_account_id AND b.target_account_id = ?1)))")
        .bind_refs([&account])?.first::<i64>(Some("unread_count")).await?.unwrap_or(0);
    let mut response = Response::from_json(&SocialNotificationsResponse {
        nodes,
        unread_count,
        page_info: SocialNotificationPageInfo {
            has_next_page,
            end_cursor,
        },
    })?;
    api_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

async fn load_social_posts(
    env: &Env,
    query: SocialQuery,
    viewer_id: Option<&str>,
) -> std::result::Result<SocialPostsPage, SocialLoadError> {
    use crate::social_pagination::{
        SocialCursor, decode_cursor, encode_cursor, validate_page_size,
    };
    use worker::D1Type;

    let first = validate_page_size(query.first).map_err(|_| SocialLoadError::InvalidPagination)?;
    let cursor = match query.after.as_deref() {
        Some(value) => Some(decode_cursor(value).ok_or(SocialLoadError::InvalidPagination)?),
        None => None,
    };
    let search = match query.q {
        Some(value) => {
            let value = value.trim();
            if value.chars().count() < 2
                || value.chars().count() > 100
                || value.chars().any(char::is_control)
            {
                return Err(SocialLoadError::InvalidPagination);
            }
            Some(value.to_owned())
        }
        None => None,
    };
    let feed = query.feed.as_deref().unwrap_or("recent");
    let post_type = query.post_type.as_deref();
    if !["recent", "following", "hot", "bookmarks"].contains(&feed)
        || post_type
            .is_some_and(|kind| !["project", "insight", "question", "discussion"].contains(&kind))
        || query
            .topic
            .as_ref()
            .is_some_and(|topic| topic.trim().is_empty() || topic.chars().count() > 40)
        || (matches!(feed, "following" | "bookmarks") && viewer_id.is_none())
    {
        return Err(SocialLoadError::InvalidPagination);
    }
    let database = env.d1("DB").map_err(|_| SocialLoadError::Storage)?;
    let mut where_clauses = vec!["p.status = 'published'".to_owned()];
    let mut text_params: Vec<String> = Vec::new();
    let mut bind_text = |value: &str| {
        text_params.push(value.to_owned());
        format!("?{}", text_params.len())
    };
    if let Some(author) = query.author.as_deref() {
        if author.is_empty() || author.len() > 128 || author.chars().any(char::is_control) {
            return Err(SocialLoadError::InvalidPagination);
        }
        let p = bind_text(author);
        where_clauses.push(format!("p.author_account_id = (SELECT id FROM forum_accounts WHERE id = {p} OR handle = {p} LIMIT 1)"));
    }
    if let Some(search) = search.as_deref() {
        let p = bind_text(search);
        where_clauses.push(format!("(instr(lower(p.title), lower({p})) > 0 OR instr(lower(p.body_markdown), lower({p})) > 0 OR instr(lower(p.author_display_name), lower({p})) > 0)"));
    }
    if let Some(topic) = query.topic.as_deref() {
        let p = bind_text(topic.trim());
        where_clauses.push(format!("LOWER(p.topic) = LOWER({p})"));
    }
    if let Some(kind) = post_type {
        let p = bind_text(kind);
        where_clauses.push(format!("p.post_type = {p}"));
    }
    if feed == "following" {
        let viewer = bind_text(viewer_id.unwrap_or_default());
        where_clauses.push(format!("EXISTS (SELECT 1 FROM forum_follows f WHERE f.follower_account_id = {viewer} AND f.followed_account_id = p.author_account_id)"));
    }
    if feed == "bookmarks" {
        let viewer = bind_text(viewer_id.unwrap_or_default());
        where_clauses.push(format!("EXISTS (SELECT 1 FROM forum_bookmarks b WHERE b.account_id = {viewer} AND b.post_id = p.id)"));
    }
    if let Some(viewer_id) = viewer_id {
        let viewer = bind_text(viewer_id);
        where_clauses.push(format!("NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = {viewer} AND b.target_account_id = p.author_account_id) OR (b.actor_account_id = p.author_account_id AND b.target_account_id = {viewer}))"));
        let viewer = bind_text(viewer_id);
        where_clauses.push(format!("NOT EXISTS (SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id = {viewer} AND m.target_account_id = p.author_account_id)"));
    }
    let hot_score = "((SELECT COUNT(*) FROM forum_reactions r WHERE r.post_id = p.id) + (SELECT COUNT(*) FROM forum_reposts rp WHERE rp.post_id = p.id))";
    if let Some(cursor) = cursor.as_ref() {
        if (feed == "hot") != cursor.score.is_some() {
            return Err(SocialLoadError::InvalidPagination);
        }
        let published_at = bind_text(&cursor.published_at);
        let post_id = bind_text(&cursor.post_id);
        let older = format!(
            "(p.published_at < {published_at} OR (p.published_at = {published_at} AND p.id < {post_id}))"
        );
        if let Some(score) = cursor.score {
            let score_param = bind_text(&score.to_string());
            where_clauses.push(format!("({hot_score} < CAST({score_param} AS INTEGER) OR ({hot_score} = CAST({score_param} AS INTEGER) AND {older}))"));
        } else {
            where_clauses.push(older);
        }
    }
    let mut params = text_params
        .iter()
        .map(|value| D1Type::Text(value))
        .collect::<Vec<_>>();
    let where_sql = where_clauses.join(" AND ");
    let order_sql = if feed == "hot" {
        format!("{hot_score} DESC, p.published_at DESC, p.id DESC")
    } else {
        "p.published_at DESC, p.id DESC".to_owned()
    };
    let viewer_value = viewer_id.unwrap_or("");
    let viewer_param_index = params.len() + 1;
    params.push(D1Type::Text(viewer_value));
    let limit_param_index = params.len() + 1;
    params.push(D1Type::Integer((first + 1) as i32));
    let sql = format!(
        "SELECT p.id, p.author_account_id, (SELECT a.handle FROM forum_accounts a WHERE a.id = p.author_account_id) AS author_handle, p.title, p.body_markdown, p.author_display_name, p.author_avatar_url, p.project_url, p.published_at, q.id AS quote_post_id, q.title AS quote_post_title, q.body_markdown AS quote_post_body_markdown, q.author_account_id AS quote_post_author_account_id, q.author_display_name AS quote_post_author_display_name, q.author_avatar_url AS quote_post_author_avatar_url, (SELECT COUNT(*) FROM forum_reactions r WHERE r.post_id = p.id) AS reaction_count, (SELECT COUNT(*) FROM forum_comments c WHERE c.post_id = p.id AND c.status = 'published') AS reply_count, (SELECT COUNT(*) FROM forum_reposts rp WHERE rp.post_id = p.id) AS repost_count, (SELECT r.reaction FROM forum_reactions r WHERE r.post_id = p.id AND r.account_id = ?{viewer_param_index}) AS viewer_reaction, EXISTS(SELECT 1 FROM forum_bookmarks b WHERE b.post_id = p.id AND b.account_id = ?{viewer_param_index}) AS viewer_has_bookmarked, EXISTS(SELECT 1 FROM forum_reposts rp WHERE rp.post_id = p.id AND rp.account_id = ?{viewer_param_index}) AS viewer_has_reposted FROM forum_posts p LEFT JOIN forum_posts q ON q.id = p.quote_post_id AND q.status = 'published' AND NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?{viewer_param_index} AND b.target_account_id = q.author_account_id) OR (b.actor_account_id = q.author_account_id AND b.target_account_id = ?{viewer_param_index})) WHERE {where_sql} ORDER BY {order_sql} LIMIT ?{limit_param_index}"
    );
    let result = database
        .prepare(&sql)
        .bind_refs(&params)
        .map_err(|_| SocialLoadError::Storage)?
        .all()
        .await
        .map_err(|_| SocialLoadError::Storage)?;
    let mut nodes = result
        .results::<SocialPostRecord>()
        .map_err(|_| SocialLoadError::Storage)?;
    let has_next_page = nodes.len() > first;
    nodes.truncate(first);
    let end_cursor = nodes.last().map(|post| {
        encode_cursor(&SocialCursor {
            published_at: post.published_at.clone(),
            post_id: post.id.clone(),
            score: (feed == "hot").then_some(post.reaction_count + post.repost_count),
        })
    });
    Ok(SocialPostsPage {
        nodes,
        page_info: SocialPageInfo {
            has_next_page,
            end_cursor,
        },
    })
}
fn is_local(env: &Env) -> bool {
    env.var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "local")
}

pub(crate) async fn rate_limit_allowed(request: &Request, env: &Env) -> bool {
    let Ok(Some(client_ip)) = request.headers().get("CF-Connecting-IP") else {
        return false;
    };
    let Ok(limiter) = env.rate_limiter("GRAPHQL_RATE_LIMITER") else {
        return false;
    };
    limiter
        .limit(client_ip)
        .await
        .is_ok_and(|outcome| outcome.success)
}

fn response_with_cors(mut response: Response, origin: Option<&str>) -> Result<Response> {
    set_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

fn redirect_response(target: &worker::Url) -> Result<Response> {
    let mut response = Response::empty()?.with_status(302);
    response.headers_mut().set("Location", target.as_str())?;
    Ok(response)
}

fn set_cors_headers(response: &mut Response, origin: Option<&str>) -> Result<()> {
    if let Some(origin) = origin {
        response
            .headers_mut()
            .set("Access-Control-Allow-Origin", origin)?;
        response.headers_mut().set("Vary", "Origin")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::MAX_GRAPHQL_BODY_BYTES;
    use crate::origin_is_allowed;

    #[test]
    fn cors_accepts_only_exact_configured_origins() {
        let allowlist = "https://www.baudeberries.com, http://localhost:5173";
        assert!(origin_is_allowed(
            Some("https://www.baudeberries.com"),
            allowlist
        ));
        assert!(origin_is_allowed(Some("http://localhost:5173"), allowlist));
        assert!(!origin_is_allowed(Some("https://evil.example"), allowlist));
        assert!(!origin_is_allowed(
            Some("https://www.baudeberries.com.evil.example"),
            allowlist
        ));
        assert!(origin_is_allowed(None, allowlist));
    }

    #[test]
    fn cors_accepts_vercel_previews_but_rejects_suffix_spoofing() {
        let allowlist = "https://*.vercel.app";
        assert!(origin_is_allowed(
            Some("https://bau-de-berries-git-feature-team.vercel.app"),
            allowlist
        ));
        assert!(!origin_is_allowed(Some("https://vercel.app"), allowlist));
        assert!(!origin_is_allowed(
            Some("https://feature.vercel.app.attacker.example"),
            allowlist
        ));
    }

    #[test]
    fn graphql_body_limit_is_finite_and_documented_in_bytes() {
        assert_eq!(MAX_GRAPHQL_BODY_BYTES, 65_536);
    }

    #[test]
    fn social_paths_reject_unknown_actions_and_noncanonical_ids() {
        use super::{
            parse_social_post_path, parse_social_profile_path, parse_social_relationship_path,
            parse_social_social_post_path, parse_social_subresource_path,
        };
        let id = "00000000-0000-4000-8000-000000000001";
        assert_eq!(
            parse_social_post_path(&format!("/social/posts/{id}")),
            Some(id.into())
        );
        assert_eq!(
            parse_social_subresource_path(&format!("/social/posts/{id}/comments")),
            Some((id.into(), "comments"))
        );
        assert_eq!(
            parse_social_social_post_path(&format!("/social/posts/{id}/bookmark")),
            Some((id.into(), "bookmark"))
        );
        assert_eq!(
            parse_social_relationship_path(&format!("/social/accounts/{id}/follow")),
            Some((id.into(), "follow"))
        );
        assert_eq!(
            parse_social_profile_path("/social/profiles/alice-2/followers"),
            Some(("alice-2".into(), Some("followers")))
        );
        assert_eq!(
            parse_social_profile_path("/social/profiles/alice"),
            Some(("alice".into(), None))
        );
        assert!(parse_social_post_path("/social/posts/not-a-uuid").is_none());
        assert!(
            parse_social_subresource_path(&format!("/social/posts/{id}/comments/extra")).is_none()
        );
        assert!(parse_social_social_post_path(&format!("/social/posts/{id}/unknown")).is_none());
        assert!(
            parse_social_relationship_path(&format!("/social/accounts/{id}/unknown")).is_none()
        );
        for path in [
            "/social/profiles/",
            "/social/profiles/Alice",
            "/social/profiles/alice/unknown",
            "/social/profiles/alice/followers/extra",
        ] {
            assert!(parse_social_profile_path(path).is_none(), "{path}");
        }
    }

    #[test]
    fn service_identifiers_and_cookie_domains_reject_spoofing() {
        use super::{
            constant_time_eq, normalized_session_cookie_domain, valid_service_audience,
            valid_service_method,
        };
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert_eq!(
            normalized_session_cookie_domain(Some(".baudeberries.com")),
            Some("; Domain=baudeberries.com")
        );
        for domain in [
            None,
            Some("evil.baudeberries.com"),
            Some("baudeberries.com.evil"),
            Some("..baudeberries.com"),
        ] {
            assert!(normalized_session_cookie_domain(domain).is_none());
        }
        assert!(valid_service_audience("did:web:example.com#service"));
        for value in [
            "https://example.com",
            "did::x",
            "did:web:",
            "did:web:example.com#",
            "did:web:example.com#a/b",
        ] {
            assert!(!valid_service_audience(value), "{value}");
        }
        assert!(valid_service_method("app.bsky.feed.getTimeline"));
        for value in ["get", "app..method", "app.bsky.123", "app.bsky.bad/name"] {
            assert!(!valid_service_method(value), "{value}");
        }
    }

    #[test]
    fn preferences_validate_each_category_and_notification_visibility() {
        use super::{valid_atproto_notification_preferences, valid_atproto_preferences};
        use serde_json::json;
        assert!(valid_atproto_preferences(
            &json!([{"$type":"app.bsky.actor.defs#savedFeedsPref"}])
        ));
        assert!(!valid_atproto_preferences(&json!([{"$type":"other"}])));
        assert!(!valid_atproto_preferences(&json!({})));
        assert!(!valid_atproto_preferences(&json!(vec![
            json!({"$type":"app.bsky.actor.defs#x"});
            257
        ])));
        assert!(valid_atproto_notification_preferences(
            &json!({"verified":{"list":true},"like":{"include":"follows","push":false},"chat":{"include":"accepted","push":true}})
        ));
        for value in [
            json!({"like":{"include":"unknown"}}),
            json!({"verified":{"push":"yes"}}),
            json!({"chat":{"include":"follows"}}),
            json!({"unknown":{}}),
            json!([]),
        ] {
            assert!(!valid_atproto_notification_preferences(&value), "{value}");
        }
    }

    #[test]
    fn display_names_and_avatar_urls_are_validated() {
        use super::{normalize_avatar_url, normalize_display_name, protocol_handle_identifier};
        assert_eq!(
            normalize_display_name("  Alice  ").as_deref(),
            Some("Alice")
        );
        assert!(normalize_display_name("a\nb").is_none());
        assert!(normalize_display_name("  ").is_none());
        assert_eq!(
            normalize_display_name(&"é".repeat(81))
                .unwrap()
                .chars()
                .count(),
            80
        );
        assert!(normalize_avatar_url("https://avatars.githubusercontent.com/u/1").is_some());
        for url in [
            "http://avatars.githubusercontent.com/u/1",
            "https://github.com.evil.example/a",
            "https://user@github.com/a",
            "not a url",
        ] {
            assert!(normalize_avatar_url(url).is_none(), "{url}");
        }
        assert_eq!(
            protocol_handle_identifier(" @Alice.social.baudeberries.com "),
            "alice"
        );
    }
}

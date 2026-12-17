//! Autorização global do site: permissões RBAC e condições ABAC por recurso.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteRole {
    Member,
    Moderator,
    SiteAdmin,
}

impl SiteRole {
    pub fn from_database(value: &str) -> Option<Self> {
        match value {
            "member" => Some(Self::Member),
            "moderator" => Some(Self::Moderator),
            "site_admin" => Some(Self::SiteAdmin),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Moderator => "moderator",
            Self::SiteAdmin => "site_admin",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Permission {
    SocialPostCreate,
    SocialPostUpdateOwn,
    SocialPostDeleteOwn,
    SocialPostDeleteAny,
    SocialCommentCreate,
    SocialReportCreate,
    SocialReportManage,
    SocialMediaUpload,
    SocialMediaReadOwn,
    SocialProfileUpdateOwn,
    SocialFollowsManage,
    SocialReactionsManage,
    SocialBookmarksManage,
    SocialRepostsManage,
    SocialRelationshipsManage,
    SocialNotificationsReadOwn,
    SocialNotificationsManageOwn,
    SiteAccountsRead,
    SiteAccountsDelete,
    SiteRolesManage,
    SiteSettingsManage,
}

impl Permission {
    pub fn from_database(value: &str) -> Option<Self> {
        match value {
            "forum.posts.create" => Some(Self::SocialPostCreate),
            "forum.posts.update.own" => Some(Self::SocialPostUpdateOwn),
            "forum.posts.delete.own" => Some(Self::SocialPostDeleteOwn),
            "forum.posts.delete.any" => Some(Self::SocialPostDeleteAny),
            "forum.comments.create" => Some(Self::SocialCommentCreate),
            "forum.reports.create" => Some(Self::SocialReportCreate),
            "forum.reports.manage" => Some(Self::SocialReportManage),
            "forum.media.upload" => Some(Self::SocialMediaUpload),
            "forum.media.read.own" => Some(Self::SocialMediaReadOwn),
            "forum.profile.update.own" => Some(Self::SocialProfileUpdateOwn),
            "forum.follows.manage" => Some(Self::SocialFollowsManage),
            "forum.reactions.manage" => Some(Self::SocialReactionsManage),
            "forum.bookmarks.manage" => Some(Self::SocialBookmarksManage),
            "forum.reposts.manage" => Some(Self::SocialRepostsManage),
            "forum.relationships.manage" => Some(Self::SocialRelationshipsManage),
            "forum.notifications.read.own" => Some(Self::SocialNotificationsReadOwn),
            "forum.notifications.manage.own" => Some(Self::SocialNotificationsManageOwn),
            "site.accounts.read" => Some(Self::SiteAccountsRead),
            "site.accounts.delete" => Some(Self::SiteAccountsDelete),
            "site.roles.manage" => Some(Self::SiteRolesManage),
            "site.settings.manage" => Some(Self::SiteSettingsManage),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SubjectAttributes {
    pub account_id: String,
    pub active: bool,
    pub roles: HashSet<SiteRole>,
    pub permissions: HashSet<Permission>,
}

#[derive(Clone, Copy, Debug)]
pub struct PostAttributes<'a> {
    pub owner_account_id: Option<&'a str>,
    pub status: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct AccountAttributes<'a> {
    pub account_id: &'a str,
    pub is_last_site_admin: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MediaAttributes<'a> {
    pub owner_account_id: &'a str,
    pub is_published: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    CreatePost,
    UpdatePost,
    DeletePost,
    CreateComment,
    CreateReport,
    ManageReports,
    UploadMedia,
    UpdateOwnAccount,
    ReadAccounts,
    ManageAccountCredentials,
    DeleteAccount,
    ManageRoles,
    ReadMedia,
    UpdateOwnProfile,
    ManageFollows,
    ManageReactions,
    ManageBookmarks,
    ManageReposts,
    ManageRelationships,
    ReadOwnNotifications,
    ManageOwnNotifications,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecisionReason {
    AllowedByPermission,
    AllowedByOwnership,
    AccountInactive,
    MissingPermission,
    ResourceUnavailable,
    LastSiteAdministrator,
    UnsupportedContext,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decision {
    pub allowed: bool,
    pub reason: DecisionReason,
}

impl Decision {
    fn allow(reason: DecisionReason) -> Self {
        Self {
            allowed: true,
            reason,
        }
    }

    fn deny(reason: DecisionReason) -> Self {
        Self {
            allowed: false,
            reason,
        }
    }
}

/// Ponto único de decisão: verifica o estado do sujeito, a permissão RBAC e os
/// atributos do recurso. Chamadores verificam origem, sessão e CSRF como parte
/// do contexto ambiental antes de avaliar a política.
pub fn authorize(
    subject: &SubjectAttributes,
    action: Action,
    post: Option<PostAttributes<'_>>,
    account: Option<AccountAttributes<'_>>,
) -> Decision {
    if !subject.active {
        return Decision::deny(DecisionReason::AccountInactive);
    }

    let has = |permission| subject.permissions.contains(&permission);
    match action {
        Action::UpdateOwnAccount => {
            let Some(account) = account else {
                return Decision::deny(DecisionReason::UnsupportedContext);
            };
            if account.account_id == subject.account_id {
                Decision::allow(DecisionReason::AllowedByOwnership)
            } else {
                Decision::deny(DecisionReason::MissingPermission)
            }
        }
        Action::UpdateOwnProfile => {
            let Some(account) = account else {
                return Decision::deny(DecisionReason::UnsupportedContext);
            };
            if account.account_id == subject.account_id && has(Permission::SocialProfileUpdateOwn) {
                Decision::allow(DecisionReason::AllowedByOwnership)
            } else {
                Decision::deny(DecisionReason::MissingPermission)
            }
        }
        Action::ManageFollows if has(Permission::SocialFollowsManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageReactions if has(Permission::SocialReactionsManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageBookmarks if has(Permission::SocialBookmarksManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageReposts if has(Permission::SocialRepostsManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageRelationships if has(Permission::SocialRelationshipsManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ReadOwnNotifications if has(Permission::SocialNotificationsReadOwn) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageOwnNotifications if has(Permission::SocialNotificationsManageOwn) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::CreatePost if has(Permission::SocialPostCreate) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::UpdatePost => {
            let Some(post) = post else {
                return Decision::deny(DecisionReason::UnsupportedContext);
            };
            if post.status != "published" {
                return Decision::deny(DecisionReason::ResourceUnavailable);
            }
            if has(Permission::SocialPostUpdateOwn)
                && post.owner_account_id == Some(subject.account_id.as_str())
            {
                return Decision::allow(DecisionReason::AllowedByOwnership);
            }
            Decision::deny(DecisionReason::MissingPermission)
        }
        Action::CreateComment if has(Permission::SocialCommentCreate) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::CreateReport if has(Permission::SocialReportCreate) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageReports if has(Permission::SocialReportManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::UploadMedia if has(Permission::SocialMediaUpload) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageAccountCredentials if has(Permission::SiteAccountsDelete) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ReadAccounts if has(Permission::SiteAccountsRead) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::ManageRoles if has(Permission::SiteRolesManage) => {
            Decision::allow(DecisionReason::AllowedByPermission)
        }
        Action::DeletePost => {
            let Some(post) = post else {
                return Decision::deny(DecisionReason::UnsupportedContext);
            };
            if post.status != "published" {
                return Decision::deny(DecisionReason::ResourceUnavailable);
            }
            if has(Permission::SocialPostDeleteAny) {
                return Decision::allow(DecisionReason::AllowedByPermission);
            }
            if has(Permission::SocialPostDeleteOwn)
                && post.owner_account_id == Some(subject.account_id.as_str())
            {
                return Decision::allow(DecisionReason::AllowedByOwnership);
            }
            Decision::deny(DecisionReason::MissingPermission)
        }
        Action::DeleteAccount => {
            let Some(account) = account else {
                return Decision::deny(DecisionReason::UnsupportedContext);
            };
            if account.is_last_site_admin && account.account_id == subject.account_id {
                return Decision::deny(DecisionReason::LastSiteAdministrator);
            }
            if has(Permission::SiteAccountsDelete) {
                Decision::allow(DecisionReason::AllowedByPermission)
            } else {
                Decision::deny(DecisionReason::MissingPermission)
            }
        }
        _ => Decision::deny(DecisionReason::MissingPermission),
    }
}

/// Public media can be read anonymously; unpublished uploads are private and
/// require an active owner with the explicit own-media permission.
pub fn authorize_media_read(
    subject: Option<&SubjectAttributes>,
    media: MediaAttributes<'_>,
) -> Decision {
    if media.is_published {
        return Decision::allow(DecisionReason::AllowedByPermission);
    }
    let Some(subject) = subject else {
        return Decision::deny(DecisionReason::MissingPermission);
    };
    if !subject.active {
        return Decision::deny(DecisionReason::AccountInactive);
    }
    if subject
        .permissions
        .contains(&Permission::SocialMediaReadOwn)
        && subject.account_id == media.owner_account_id
    {
        Decision::allow(DecisionReason::AllowedByOwnership)
    } else {
        Decision::deny(DecisionReason::MissingPermission)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AccountAttributes, Action, DecisionReason, Permission, PostAttributes, SiteRole,
        SubjectAttributes, authorize,
    };
    use std::collections::HashSet;

    fn subject(id: &str, permissions: &[Permission]) -> SubjectAttributes {
        SubjectAttributes {
            account_id: id.to_owned(),
            active: true,
            roles: HashSet::from([SiteRole::Member]),
            permissions: permissions.iter().copied().collect(),
        }
    }

    #[test]
    fn resource_actions_require_explicit_attributes() {
        let admin = subject(
            "admin",
            &[
                Permission::SocialPostDeleteAny,
                Permission::SiteAccountsDelete,
            ],
        );
        for action in [
            Action::UpdatePost,
            Action::DeletePost,
            Action::DeleteAccount,
        ] {
            let decision = authorize(&admin, action, None, None);
            assert!(!decision.allowed);
            assert_eq!(decision.reason, DecisionReason::UnsupportedContext);
        }
    }

    #[test]
    fn permits_own_published_post_and_denies_other_owner() {
        let owner = subject("account-a", &[Permission::SocialPostDeleteOwn]);
        let own = authorize(
            &owner,
            Action::DeletePost,
            Some(PostAttributes {
                owner_account_id: Some("account-a"),
                status: "published",
            }),
            None,
        );
        let other = authorize(
            &owner,
            Action::DeletePost,
            Some(PostAttributes {
                owner_account_id: Some("account-b"),
                status: "published",
            }),
            None,
        );
        assert!(own.allowed);
        assert_eq!(own.reason, DecisionReason::AllowedByOwnership);
        assert!(!other.allowed);
        assert_eq!(other.reason, DecisionReason::MissingPermission);
    }

    #[test]
    fn permits_editing_only_own_published_posts() {
        let owner = subject("account-a", &[Permission::SocialPostUpdateOwn]);
        let own = authorize(
            &owner,
            Action::UpdatePost,
            Some(PostAttributes {
                owner_account_id: Some("account-a"),
                status: "published",
            }),
            None,
        );
        let other = authorize(
            &owner,
            Action::UpdatePost,
            Some(PostAttributes {
                owner_account_id: Some("account-b"),
                status: "published",
            }),
            None,
        );
        let deleted = authorize(
            &owner,
            Action::UpdatePost,
            Some(PostAttributes {
                owner_account_id: Some("account-a"),
                status: "deleted",
            }),
            None,
        );
        assert!(own.allowed);
        assert_eq!(own.reason, DecisionReason::AllowedByOwnership);
        assert_eq!(other.reason, DecisionReason::MissingPermission);
        assert_eq!(deleted.reason, DecisionReason::ResourceUnavailable);
    }

    #[test]
    fn denies_inactive_subjects_and_nonpublished_resources() {
        let mut inactive = subject("account-a", &[Permission::SocialPostDeleteAny]);
        inactive.active = false;
        let decision = authorize(
            &inactive,
            Action::DeletePost,
            Some(PostAttributes {
                owner_account_id: Some("account-b"),
                status: "published",
            }),
            None,
        );
        assert_eq!(decision.reason, DecisionReason::AccountInactive);

        let moderator = subject("account-m", &[Permission::SocialPostDeleteAny]);
        let pending = authorize(
            &moderator,
            Action::DeletePost,
            Some(PostAttributes {
                owner_account_id: Some("account-b"),
                status: "pending",
            }),
            None,
        );
        assert_eq!(pending.reason, DecisionReason::ResourceUnavailable);
    }

    #[test]
    fn site_account_actions_require_site_permissions() {
        let member = subject("account-a", &[Permission::SocialPostCreate]);
        let decision = authorize(&member, Action::ManageRoles, None, None);
        assert!(!decision.allowed);
        assert_eq!(decision.reason, DecisionReason::MissingPermission);
    }

    #[test]
    fn prevents_deleting_the_last_site_administrator() {
        let admin = subject("admin-a", &[Permission::SiteAccountsDelete]);
        let decision = authorize(
            &admin,
            Action::DeleteAccount,
            None,
            Some(AccountAttributes {
                account_id: "admin-a",
                is_last_site_admin: true,
            }),
        );
        assert!(!decision.allowed);
        assert_eq!(decision.reason, DecisionReason::LastSiteAdministrator);
    }

    #[test]
    fn media_policy_allows_public_media_and_only_the_active_owner_for_private_media() {
        use super::{MediaAttributes, authorize_media_read};

        assert!(
            authorize_media_read(
                None,
                MediaAttributes {
                    owner_account_id: "account-a",
                    is_published: true,
                },
            )
            .allowed
        );
        let owner = subject("account-a", &[Permission::SocialMediaReadOwn]);
        assert!(
            authorize_media_read(
                Some(&owner),
                MediaAttributes {
                    owner_account_id: "account-a",
                    is_published: false,
                },
            )
            .allowed
        );
        assert!(
            !authorize_media_read(
                Some(&owner),
                MediaAttributes {
                    owner_account_id: "account-b",
                    is_published: false,
                },
            )
            .allowed
        );
        let mut suspended = owner;
        suspended.active = false;
        assert_eq!(
            authorize_media_read(
                Some(&suspended),
                MediaAttributes {
                    owner_account_id: "account-a",
                    is_published: false,
                },
            )
            .reason,
            DecisionReason::AccountInactive
        );
    }
}

#[cfg(test)]
mod resource_context_tests {
    use super::*;

    #[test]
    fn account_actions_require_matching_ownership_and_permissions() {
        let mut subject = SubjectAttributes {
            account_id: "alice".into(),
            active: true,
            roles: HashSet::new(),
            permissions: HashSet::from([Permission::SocialProfileUpdateOwn]),
        };
        let own = Some(AccountAttributes {
            account_id: "alice",
            is_last_site_admin: false,
        });
        let other = Some(AccountAttributes {
            account_id: "bob",
            is_last_site_admin: false,
        });
        for action in [Action::UpdateOwnAccount, Action::UpdateOwnProfile] {
            assert_eq!(
                authorize(&subject, action, None, None).reason,
                DecisionReason::UnsupportedContext
            );
            assert!(authorize(&subject, action, None, own).allowed);
            assert_eq!(
                authorize(&subject, action, None, other).reason,
                DecisionReason::MissingPermission
            );
        }
        subject.permissions.clear();
        assert!(!authorize(&subject, Action::UpdateOwnProfile, None, own).allowed);
        subject.active = false;
        assert_eq!(
            authorize(&subject, Action::UpdateOwnAccount, None, own).reason,
            DecisionReason::AccountInactive
        );
        assert_eq!(SiteRole::from_database("unknown"), None);
        assert_eq!(Permission::from_database("unknown"), None);
    }
}

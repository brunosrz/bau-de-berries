import type * as Types from './schema-types';

/** Internal type. DO NOT USE DIRECTLY. */
type Exact<T extends { [key: string]: unknown }> = { [K in keyof T]: T[K] };
/** Internal type. DO NOT USE DIRECTLY. */
export type Incremental<T> =
  | T
  | {
      [P in keyof T]?: P extends ' $fragmentName' | '__typename' ? T[P] : never;
    };
export type BackendCapabilitiesQueryVariables = Exact<{ [key: string]: never }>;

export type BackendCapabilitiesQuery = {
  backendCapabilities: {
    api: string;
    persistence: string;
    objectStorage: string;
  };
};

export type BackendModulesQueryVariables = Exact<{
  first?: number | null | undefined;
  after?: string | null | undefined;
}>;

export type BackendModulesQuery = {
  backendModules: {
    nodes: Array<{ name: string; state: string }>;
    pageInfo: { hasNextPage: boolean; endCursor: string | null };
  };
};

export type EchoMutationVariables = Exact<{
  value: string;
}>;

export type EchoMutation = { echo: string };

export type SocialSessionQueryVariables = Exact<{ [key: string]: never }>;

export type SocialSessionQuery = {
  accountSession: {
    csrfToken: string | null;
    email: string | null;
    emailVerified: boolean | null;
    account: {
      id: string;
      displayName: string;
      avatarUrl: string | null;
      active: boolean;
      roles: Array<string>;
    } | null;
  };
};

export type SocialChatMutationVariables = Exact<{
  method: string;
  input: unknown;
}>;

export type SocialChatMutation = { socialChat: unknown };

export type SocialPeopleQueryVariables = Exact<{
  actor: string;
  kind: string;
  first?: number | null | undefined;
  after?: string | null | undefined;
}>;

export type SocialPeopleQuery = {
  socialPeople: {
    nodes: Array<{
      id: string;
      handle: string;
      displayName: string;
      avatarUrl: string | null;
      followedByViewer: boolean;
    }>;
    pageInfo: { hasNextPage: boolean; endCursor: string | null };
  };
};

export type SocialProfileQueryVariables = Exact<{
  handle: string;
}>;

export type SocialProfileQuery = {
  socialProfile: {
    profile: {
      id: string;
      handle: string;
      displayName: string;
      avatarUrl: string | null;
      bannerUrl: string | null;
      pronouns: string;
      bio: string;
      location: string;
      websiteUrl: string | null;
      postCount: number;
      followerCount: number;
      followingCount: number;
      followedByViewer: boolean;
      mutedByViewer: boolean;
      blockedByViewer: boolean;
      blockedByTarget: boolean;
      links: Array<{ url: string; title: string | null }>;
    };
    posts: {
      nodes: Array<{
        id: string;
        authorAccountId: string | null;
        authorHandle: string | null;
        title: string;
        bodyMarkdown: string;
        authorDisplayName: string;
        authorAvatarUrl: string | null;
        projectUrl: string | null;
        quotePostId: string | null;
        quotePostTitle: string | null;
        quotePostBodyMarkdown: string | null;
        quotePostAuthorAccountId: string | null;
        quotePostAuthorDisplayName: string | null;
        quotePostAuthorAvatarUrl: string | null;
        publishedAt: string;
        reactionCount: number;
        replyCount: number;
        repostCount: number;
        viewerReaction: string | null;
        viewerHasBookmarked: boolean;
        viewerHasReposted: boolean;
      }>;
      pageInfo: { hasNextPage: boolean; endCursor: string | null };
    };
  };
};

export type SocialSearchQueryVariables = Exact<{
  query: string;
}>;

export type SocialSearchQuery = {
  socialSearch: {
    people: Array<{
      id: string;
      handle: string;
      displayName: string;
      avatarUrl: string | null;
      followedByViewer: boolean;
    }>;
    posts: {
      nodes: Array<{
        id: string;
        authorAccountId: string | null;
        authorHandle: string | null;
        title: string;
        bodyMarkdown: string;
        authorDisplayName: string;
        authorAvatarUrl: string | null;
        projectUrl: string | null;
        quotePostId: string | null;
        quotePostTitle: string | null;
        quotePostBodyMarkdown: string | null;
        quotePostAuthorAccountId: string | null;
        quotePostAuthorDisplayName: string | null;
        quotePostAuthorAvatarUrl: string | null;
        publishedAt: string;
        reactionCount: number;
        replyCount: number;
        repostCount: number;
        viewerReaction: string | null;
        viewerHasBookmarked: boolean;
        viewerHasReposted: boolean;
      }>;
      pageInfo: { hasNextPage: boolean; endCursor: string | null };
    };
  };
};

export type SocialNotificationsQueryVariables = Exact<{
  after?: string | null | undefined;
  feed?: string | null | undefined;
}>;

export type SocialNotificationsQuery = {
  socialNotifications: {
    unreadCount: number;
    nodes: Array<{
      id: string;
      kind: string;
      createdAt: string;
      readAt: string | null;
      postId: string | null;
      commentId: string | null;
      actor: {
        id: string;
        handle: string;
        displayName: string;
        avatarUrl: string | null;
        followedByViewer: boolean;
      } | null;
    }>;
    pageInfo: { hasNextPage: boolean; endCursor: string | null };
  };
};

export type SocialPostQueryVariables = Exact<{
  id: string;
}>;

export type SocialPostQuery = {
  socialPost: {
    id: string;
    authorAccountId: string | null;
    authorHandle: string | null;
    title: string;
    bodyMarkdown: string;
    authorDisplayName: string;
    authorAvatarUrl: string | null;
    projectUrl: string | null;
    quotePostId: string | null;
    quotePostTitle: string | null;
    quotePostBodyMarkdown: string | null;
    quotePostAuthorAccountId: string | null;
    quotePostAuthorDisplayName: string | null;
    quotePostAuthorAvatarUrl: string | null;
    publishedAt: string;
    reactionCount: number;
    replyCount: number;
    repostCount: number;
    viewerReaction: string | null;
    viewerHasBookmarked: boolean;
    viewerHasReposted: boolean;
  };
};

export type SocialCommentsQueryVariables = Exact<{
  id: string;
}>;

export type SocialCommentsQuery = {
  socialComments: Array<{
    id: string;
    postId: string;
    authorAccountId: string;
    authorHandle: string;
    parentCommentId: string | null;
    quotePostId: string | null;
    quotePostTitle: string | null;
    quotePostBodyMarkdown: string | null;
    quotePostAuthorAccountId: string | null;
    quotePostAuthorDisplayName: string | null;
    quotePostAuthorAvatarUrl: string | null;
    bodyMarkdown: string;
    authorDisplayName: string;
    authorAvatarUrl: string | null;
    createdAt: string;
  }>;
};

export type SocialCreatePostMutationVariables = Exact<{
  input: Types.CreateSocialPostInput;
}>;

export type SocialCreatePostMutation = { createSocialPost: unknown };

export type SocialDeletePostMutationVariables = Exact<{
  id: string;
}>;

export type SocialDeletePostMutation = { deleteSocialPost: unknown };

export type SocialCreateCommentMutationVariables = Exact<{
  id: string;
  body: string;
  parent?: string | null | undefined;
  quote?: string | null | undefined;
}>;

export type SocialCreateCommentMutation = { createSocialComment: unknown };

export type SocialInteractionMutationVariables = Exact<{
  id: string;
  kind: string;
  enabled: boolean;
}>;

export type SocialInteractionMutation = { setSocialInteraction: unknown };

export type SocialRelationshipMutationVariables = Exact<{
  id: string;
  kind: string;
  enabled: boolean;
}>;

export type SocialRelationshipMutation = { setSocialRelationship: unknown };

export type SocialReadNotificationsMutationVariables = Exact<{
  [key: string]: never;
}>;

export type SocialReadNotificationsMutation = {
  markSocialNotificationsRead: unknown;
};

export type SocialUpdateProfileMutationVariables = Exact<{
  input: Types.UpdateSocialProfileInput;
}>;

export type SocialUpdateProfileMutation = { updateSocialProfile: unknown };

export type SocialReportPostMutationVariables = Exact<{
  id: string;
  reason: string;
}>;

export type SocialReportPostMutation = { reportSocialPost: unknown };

export type SocialNotificationPreferencesMutationVariables = Exact<{
  scope: string;
  input?: unknown;
}>;

export type SocialNotificationPreferencesMutation = {
  socialNotificationPreferences: unknown;
};

export type SocialPreferencesMutationVariables = Exact<{
  input?: unknown;
}>;

export type SocialPreferencesMutation = { socialPreferences: unknown };

export type SocialGraphMutationVariables = Exact<{
  method: string;
  input: unknown;
}>;

export type SocialGraphMutation = { socialGraph: unknown };

export type SocialRepositoryMutationVariables = Exact<{
  method: string;
  input: unknown;
}>;

export type SocialRepositoryMutation = { socialRepository: unknown };

export type SocialPostFieldsFragment = {
  id: string;
  authorAccountId: string | null;
  authorHandle: string | null;
  title: string;
  bodyMarkdown: string;
  authorDisplayName: string;
  authorAvatarUrl: string | null;
  projectUrl: string | null;
  quotePostId: string | null;
  quotePostTitle: string | null;
  quotePostBodyMarkdown: string | null;
  quotePostAuthorAccountId: string | null;
  quotePostAuthorDisplayName: string | null;
  quotePostAuthorAvatarUrl: string | null;
  publishedAt: string;
  reactionCount: number;
  replyCount: number;
  repostCount: number;
  viewerReaction: string | null;
  viewerHasBookmarked: boolean;
  viewerHasReposted: boolean;
};

export type SocialFeedQueryVariables = Exact<{
  first?: number | null | undefined;
  after?: string | null | undefined;
  feed?: string | null | undefined;
  search?: string | null | undefined;
  author?: string | null | undefined;
}>;

export type SocialFeedQuery = {
  socialPosts: {
    nodes: Array<{
      id: string;
      authorAccountId: string | null;
      authorHandle: string | null;
      title: string;
      bodyMarkdown: string;
      authorDisplayName: string;
      authorAvatarUrl: string | null;
      projectUrl: string | null;
      quotePostId: string | null;
      quotePostTitle: string | null;
      quotePostBodyMarkdown: string | null;
      quotePostAuthorAccountId: string | null;
      quotePostAuthorDisplayName: string | null;
      quotePostAuthorAvatarUrl: string | null;
      publishedAt: string;
      reactionCount: number;
      replyCount: number;
      repostCount: number;
      viewerReaction: string | null;
      viewerHasBookmarked: boolean;
      viewerHasReposted: boolean;
    }>;
    pageInfo: { hasNextPage: boolean; endCursor: string | null };
  };
};

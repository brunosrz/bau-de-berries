export type Maybe<T> = T | null;
export type InputMaybe<T> = Maybe<T>;
/** All built-in and custom scalars, mapped to their actual values */
export type Scalars = {
  ID: { input: string; output: string };
  String: { input: string; output: string };
  Boolean: { input: boolean; output: boolean };
  Int: { input: number; output: number };
  Float: { input: number; output: number };
  /** A scalar that can represent any JSON value. */
  JSON: { input: unknown; output: unknown };
};

export type AccountSessionView = {
  __typename?: 'AccountSessionView';
  account?: Maybe<AccountView>;
  csrfToken?: Maybe<Scalars['String']['output']>;
};

export type AccountView = {
  __typename?: 'AccountView';
  active: Scalars['Boolean']['output'];
  avatarUrl?: Maybe<Scalars['String']['output']>;
  displayName: Scalars['String']['output'];
  id: Scalars['String']['output'];
  roles: Array<Scalars['String']['output']>;
};

export type BackendCapabilities = {
  __typename?: 'BackendCapabilities';
  api: Scalars['String']['output'];
  objectStorage: Scalars['String']['output'];
  persistence: Scalars['String']['output'];
};

export type BackendModule = {
  __typename?: 'BackendModule';
  name: Scalars['String']['output'];
  state: Scalars['String']['output'];
};

export type BackendModulesPage = {
  __typename?: 'BackendModulesPage';
  nodes: Array<BackendModule>;
  pageInfo: PageInfo;
};

export type CreateSocialPostInput = {
  bodyMarkdown: Scalars['String']['input'];
  postType?: InputMaybe<Scalars['String']['input']>;
  projectUrl?: InputMaybe<Scalars['String']['input']>;
  quotePostId?: InputMaybe<Scalars['String']['input']>;
  title: Scalars['String']['input'];
  topic?: InputMaybe<Scalars['String']['input']>;
};

export type MutationRoot = {
  __typename?: 'MutationRoot';
  createSocialComment: Scalars['JSON']['output'];
  createSocialPost: Scalars['JSON']['output'];
  deleteSocialPost: Scalars['JSON']['output'];
  echo: Scalars['String']['output'];
  markSocialNotificationsRead: Scalars['JSON']['output'];
  reportSocialPost: Scalars['JSON']['output'];
  setSocialInteraction: Scalars['JSON']['output'];
  setSocialRelationship: Scalars['JSON']['output'];
  updateSocialProfile: Scalars['JSON']['output'];
};

export type MutationRootCreateSocialCommentArgs = {
  bodyMarkdown: Scalars['String']['input'];
  postId: Scalars['String']['input'];
};

export type MutationRootCreateSocialPostArgs = {
  input: CreateSocialPostInput;
};

export type MutationRootDeleteSocialPostArgs = {
  id: Scalars['String']['input'];
};

export type MutationRootEchoArgs = {
  value: Scalars['String']['input'];
};

export type MutationRootReportSocialPostArgs = {
  id: Scalars['String']['input'];
  reason: Scalars['String']['input'];
};

export type MutationRootSetSocialInteractionArgs = {
  enabled: Scalars['Boolean']['input'];
  kind: Scalars['String']['input'];
  postId: Scalars['String']['input'];
};

export type MutationRootSetSocialRelationshipArgs = {
  accountId: Scalars['String']['input'];
  enabled: Scalars['Boolean']['input'];
  kind: Scalars['String']['input'];
};

export type MutationRootUpdateSocialProfileArgs = {
  input: UpdateSocialProfileInput;
};

export type PageInfo = {
  __typename?: 'PageInfo';
  endCursor?: Maybe<Scalars['String']['output']>;
  hasNextPage: Scalars['Boolean']['output'];
};

export type QueryRoot = {
  __typename?: 'QueryRoot';
  accountSession: AccountSessionView;
  backendCapabilities: BackendCapabilities;
  backendModules: BackendModulesPage;
  foundationStatus: Scalars['String']['output'];
  socialComments: Array<SocialCommentView>;
  socialNotifications: SocialNotificationPage;
  socialPost: SocialPostView;
  socialPosts: SocialPostPage;
  socialProfile: SocialProfilePage;
  socialSearch: SocialSearchPage;
  socialSitemap: SocialSitemapPage;
};

export type QueryRootBackendModulesArgs = {
  after?: InputMaybe<Scalars['String']['input']>;
  first?: InputMaybe<Scalars['Int']['input']>;
};

export type QueryRootSocialCommentsArgs = {
  postId: Scalars['String']['input'];
};

export type QueryRootSocialNotificationsArgs = {
  after?: InputMaybe<Scalars['String']['input']>;
  filter?: InputMaybe<Scalars['String']['input']>;
};

export type QueryRootSocialPostArgs = {
  id: Scalars['String']['input'];
};

export type QueryRootSocialPostsArgs = {
  after?: InputMaybe<Scalars['String']['input']>;
  feed?: InputMaybe<Scalars['String']['input']>;
  first?: InputMaybe<Scalars['Int']['input']>;
  search?: InputMaybe<Scalars['String']['input']>;
};

export type QueryRootSocialProfileArgs = {
  handle: Scalars['String']['input'];
};

export type QueryRootSocialSearchArgs = {
  query: Scalars['String']['input'];
};

export type QueryRootSocialSitemapArgs = {
  page: Scalars['Int']['input'];
};

export type SocialCommentView = {
  __typename?: 'SocialCommentView';
  authorAvatarUrl?: Maybe<Scalars['String']['output']>;
  authorDisplayName: Scalars['String']['output'];
  bodyMarkdown: Scalars['String']['output'];
  createdAt: Scalars['String']['output'];
  id: Scalars['String']['output'];
  parentCommentId?: Maybe<Scalars['String']['output']>;
  postId: Scalars['String']['output'];
};

export type SocialNotificationPage = {
  __typename?: 'SocialNotificationPage';
  nodes: Array<SocialNotificationView>;
  pageInfo: SocialPageInfo;
  unreadCount: Scalars['Int']['output'];
};

export type SocialNotificationView = {
  __typename?: 'SocialNotificationView';
  actor?: Maybe<SocialPersonView>;
  commentId?: Maybe<Scalars['String']['output']>;
  createdAt: Scalars['String']['output'];
  id: Scalars['String']['output'];
  kind: Scalars['String']['output'];
  postId?: Maybe<Scalars['String']['output']>;
  readAt?: Maybe<Scalars['String']['output']>;
};

export type SocialPageInfo = {
  __typename?: 'SocialPageInfo';
  endCursor?: Maybe<Scalars['String']['output']>;
  hasNextPage: Scalars['Boolean']['output'];
};

export type SocialPersonView = {
  __typename?: 'SocialPersonView';
  avatarUrl?: Maybe<Scalars['String']['output']>;
  displayName: Scalars['String']['output'];
  followedByViewer: Scalars['Boolean']['output'];
  handle: Scalars['String']['output'];
  id: Scalars['String']['output'];
};

export type SocialPostPage = {
  __typename?: 'SocialPostPage';
  nodes: Array<SocialPostView>;
  pageInfo: SocialPageInfo;
};

export type SocialPostView = {
  __typename?: 'SocialPostView';
  authorAccountId?: Maybe<Scalars['String']['output']>;
  authorAvatarUrl?: Maybe<Scalars['String']['output']>;
  authorDisplayName: Scalars['String']['output'];
  bodyMarkdown: Scalars['String']['output'];
  id: Scalars['String']['output'];
  projectUrl?: Maybe<Scalars['String']['output']>;
  publishedAt: Scalars['String']['output'];
  reactionCount: Scalars['Int']['output'];
  replyCount: Scalars['Int']['output'];
  repostCount: Scalars['Int']['output'];
  title: Scalars['String']['output'];
  viewerHasBookmarked: Scalars['Boolean']['output'];
  viewerHasReposted: Scalars['Boolean']['output'];
  viewerReaction?: Maybe<Scalars['String']['output']>;
};

export type SocialProfilePage = {
  __typename?: 'SocialProfilePage';
  posts: SocialPostPage;
  profile: SocialProfileView;
};

export type SocialProfileView = {
  __typename?: 'SocialProfileView';
  avatarUrl?: Maybe<Scalars['String']['output']>;
  bio: Scalars['String']['output'];
  displayName: Scalars['String']['output'];
  followedByViewer: Scalars['Boolean']['output'];
  followerCount: Scalars['Int']['output'];
  followingCount: Scalars['Int']['output'];
  handle: Scalars['String']['output'];
  id: Scalars['String']['output'];
  location: Scalars['String']['output'];
  postCount: Scalars['Int']['output'];
  websiteUrl?: Maybe<Scalars['String']['output']>;
};

export type SocialSearchPage = {
  __typename?: 'SocialSearchPage';
  people: Array<SocialPersonView>;
  posts: SocialPostPage;
};

export type SocialSitemapEntry = {
  __typename?: 'SocialSitemapEntry';
  id: Scalars['String']['output'];
  publishedAt: Scalars['String']['output'];
};

export type SocialSitemapPage = {
  __typename?: 'SocialSitemapPage';
  entries: Array<SocialSitemapEntry>;
  total: Scalars['Int']['output'];
};

export type UpdateSocialProfileInput = {
  bio?: InputMaybe<Scalars['String']['input']>;
  displayName: Scalars['String']['input'];
  handle?: InputMaybe<Scalars['String']['input']>;
  location?: InputMaybe<Scalars['String']['input']>;
  websiteUrl?: InputMaybe<Scalars['String']['input']>;
};

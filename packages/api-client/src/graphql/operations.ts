import type {
  BackendCapabilitiesQuery,
  BackendModulesQuery,
  EchoMutation,
  EchoMutationVariables,
} from '@baudeberries/types/graphql';
import backendCapabilitiesDocument from './backend-capabilities.graphql?raw';
import backendModulesDocument from './backend-modules.graphql?raw';
import echoDocument from './echo.graphql?raw';
import { requestGraphQL } from './client.js';

export function getBackendCapabilities(): Promise<BackendCapabilitiesQuery> {
  return requestGraphQL({ query: backendCapabilitiesDocument });
}

export function getBackendModules(variables: {
  first: number;
  after?: string | null;
}): Promise<BackendModulesQuery> {
  return requestGraphQL({ query: backendModulesDocument, variables });
}

export function echoValue(value: string): Promise<EchoMutation> {
  return requestGraphQL({
    query: echoDocument,
    variables: { value } satisfies EchoMutationVariables,
  });
}

export type ForumPost = {
  id: string;
  authorAccountId: string | null;
  title: string;
  bodyMarkdown: string;
  authorDisplayName: string;
  authorAvatarUrl: string | null;
  projectUrl: string | null;
  publishedAt: string;
};

export type ForumPostsPage = {
  nodes: ForumPost[];
  pageInfo: { hasNextPage: boolean; endCursor: string | null };
};

export type ForumSocialAccount = {
  id: string;
  handle: string;
  displayName: string;
  avatarUrl: string | null;
  followedByViewer: boolean;
};

export type ForumProfile = ForumSocialAccount & {
  bio: string;
  location: string;
  websiteUrl: string | null;
  postCount: number;
  followerCount: number;
  followingCount: number;
};

export type ForumConnectionsPage = {
  nodes: ForumSocialAccount[];
  pageInfo: { hasNextPage: boolean; endCursor: string | null };
};

export type ForumNotification = {
  id: string;
  kind: string;
  createdAt: string;
  readAt: string | null;
  actor: ForumSocialAccount | null;
  postId: string | null;
  commentId: string | null;
};

export type ForumNotifications = {
  nodes: ForumNotification[];
  unreadCount: number;
  pageInfo: { hasNextPage: boolean; endCursor: string | null };
};

export type ForumNotificationPreferences = {
  followsEnabled: boolean;
  commentsEnabled: boolean;
  reactionsEnabled: boolean;
  repostsEnabled: boolean;
  mentionsEnabled: boolean;
};

export type ForumMedia = {
  id: string;
  originalName: string;
  contentType: string;
  byteSize: number;
  sha256: string;
  url: string;
  createdAt?: string;
};

export type ForumSession = {
  account: {
    id: string;
    displayName: string;
    avatarUrl: string | null;
    active: boolean;
    roles: SiteRole[];
  } | null;
  csrfToken: string | null;
};

export type SiteRole = 'member' | 'moderator' | 'site_admin';

export type SiteAccount = {
  id: string;
  email: string | null;
  displayName: string;
  roles: SiteRole[];
};

export type ForumComment = {
  id: string;
  postId: string;
  bodyMarkdown: string;
  authorDisplayName: string;
  authorAvatarUrl: string | null;
  createdAt: string;
};

const apiEndpoint =
  import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql';

export class ForumApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string | null,
  ) {
    super(`Forum API request failed with status ${status}`);
    this.name = 'ForumApiError';
  }
}

async function forumApiError(response: Response): Promise<ForumApiError> {
  let code: string | null = null;
  try {
    const value: unknown = await response.json();
    if (
      value &&
      typeof value === 'object' &&
      'code' in value &&
      typeof value.code === 'string'
    ) {
      code = value.code;
    }
  } catch {
    // Error bodies are intentionally not surfaced; only a stable code is used.
  }
  return new ForumApiError(response.status, code);
}

export async function getForumPosts(variables: {
  first: number;
  after?: string | null;
  search?: string;
  feed?: 'recent' | 'following' | 'hot';
  topic?: string;
  postType?: 'project' | 'insight' | 'question' | 'discussion';
}): Promise<ForumPostsPage> {
  const url = new URL(apiEndpoint);
  url.pathname = `${forumApiPathPrefix()}/forum/posts`;
  url.searchParams.set('first', String(variables.first));
  if (variables.after) url.searchParams.set('after', variables.after);
  if (variables.search) url.searchParams.set('q', variables.search);
  if (variables.feed) url.searchParams.set('feed', variables.feed);
  if (variables.topic) url.searchParams.set('topic', variables.topic);
  if (variables.postType) url.searchParams.set('post_type', variables.postType);

  const response = await fetch(url, {
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw new Error(`Forum request failed: ${response.status}`);

  const value: unknown = await response.json();
  if (!isForumPostsPage(value)) throw new Error('Invalid forum response');
  return value;
}

export async function getForumSession(): Promise<ForumSession> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/auth/session`,
    {
      credentials: 'include',
      headers: { Accept: 'application/json' },
    },
  );
  if (!response.ok)
    throw new Error(`Session request failed: ${response.status}`);
  const value: unknown = await response.json();
  if (!isForumSession(value)) throw new Error('Invalid session response');
  return value;
}

export async function startLocalForumSession(
  account: 'alice' | 'bob',
): Promise<ForumSession> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/__local/test-session`,
    {
      method: 'POST',
      credentials: 'include',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
      },
      body: JSON.stringify({ account }),
    },
  );
  if (!response.ok) throw new Error(`Local session failed: ${response.status}`);
  const value: unknown = await response.json();
  if (!isForumSession(value)) throw new Error('Invalid session response');
  return value;
}

export async function registerEmailForumAccount(input: {
  email: string;
  password: string;
  displayName: string;
  ageConfirmed: boolean;
  termsAccepted: boolean;
  termsVersion: string;
  confirmationSubject: string;
  confirmationBody: string;
  mobile?: boolean;
}): Promise<{ localVerifyUrl: string | null }> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/auth/email/register`,
    {
      method: 'POST',
      credentials: 'include',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
      },
      body: JSON.stringify(input),
    },
  );
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (
    !value ||
    typeof value !== 'object' ||
    !('ok' in value) ||
    value.ok !== true ||
    !('localVerifyUrl' in value) ||
    (typeof value.localVerifyUrl !== 'string' && value.localVerifyUrl !== null)
  )
    throw new Error('Invalid email login response');
  return { localVerifyUrl: value.localVerifyUrl };
}

export async function loginEmailForumAccount(input: {
  email: string;
  password: string;
}): Promise<ForumSession> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/auth/email/login`,
    {
      method: 'POST',
      credentials: 'include',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
      },
      body: JSON.stringify(input),
    },
  );
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumSession(value) || !value.account || !value.csrfToken) {
    throw new Error('Invalid email login response');
  }
  return value;
}

export async function exchangeMobileOAuthCode(
  code: string,
): Promise<ForumSession> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/auth/mobile/exchange`,
    {
      method: 'POST',
      credentials: 'include',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
      },
      body: JSON.stringify({ code }),
    },
  );
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumSession(value) || !value.account || !value.csrfToken) {
    throw new Error('Invalid mobile authentication response');
  }
  return value;
}

export async function createForumPost(
  input: {
    title: string;
    bodyMarkdown: string;
    projectUrl?: string;
    postType?: 'project' | 'insight' | 'question' | 'discussion';
    topic?: string;
  },
  csrfToken: string,
): Promise<string> {
  const value = await forumWrite('/forum/posts', input, csrfToken);
  if (!isCreatedId(value)) throw new Error('Invalid publication response');
  return value.id;
}

export async function searchForum(query: string): Promise<{
  posts: ForumPostsPage;
  people: ForumSocialAccount[];
}> {
  const url = new URL(`${forumApiBase()}${forumApiPathPrefix()}/forum/search`);
  url.searchParams.set('q', query);
  url.searchParams.set('first', '20');
  const response = await fetch(url, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumSearch(value)) throw new Error('Invalid search response');
  return value;
}

export async function getForumProfile(handle: string): Promise<{
  profile: ForumProfile;
  posts: ForumPostsPage;
}> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/profiles/${encodeURIComponent(handle)}`,
    { credentials: 'include', headers: { Accept: 'application/json' } },
  );
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumProfileResponse(value))
    throw new Error('Invalid profile response');
  return value;
}

export async function getForumProfileConnections(
  handle: string,
  section: 'followers' | 'following',
  first = 20,
  after?: string,
): Promise<ForumConnectionsPage> {
  const url = new URL(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/profiles/${encodeURIComponent(handle)}/${section}`,
  );
  url.searchParams.set('first', String(first));
  if (after) url.searchParams.set('after', after);
  const response = await fetch(url, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumConnectionsPage(value))
    throw new Error('Invalid profile connections response');
  return value;
}

export async function getForumNotifications(
  first = 20,
  after?: string,
  filter: 'all' | 'unread' | 'history' = 'all',
): Promise<ForumNotifications> {
  const url = new URL(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/notifications`,
  );
  url.searchParams.set('first', String(first));
  url.searchParams.set('filter', filter);
  if (after) url.searchParams.set('after', after);
  const response = await fetch(url, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumNotifications(value))
    throw new Error('Invalid notifications response');
  return value;
}

export async function getForumNotificationPreferences(): Promise<ForumNotificationPreferences> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/notifications/preferences`,
    { credentials: 'include', headers: { Accept: 'application/json' } },
  );
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!isForumNotificationPreferences(value))
    throw new Error('Invalid notification preferences response');
  return value;
}

export async function updateForumNotificationPreferences(
  preferences: ForumNotificationPreferences,
  csrfToken: string,
): Promise<ForumNotificationPreferences> {
  const value = await forumRequest(
    '/forum/notifications/preferences',
    'PATCH',
    csrfToken,
    preferences,
  );
  if (!isForumNotificationPreferences(value))
    throw new Error('Invalid notification preferences response');
  return value;
}

export async function setForumRelationship(
  accountId: string,
  relationship: 'follow' | 'block' | 'mute',
  enabled: boolean,
  csrfToken: string,
): Promise<void> {
  await forumRequest(
    `/forum/accounts/${encodeURIComponent(accountId)}/${relationship}`,
    enabled ? 'POST' : 'DELETE',
    csrfToken,
  );
}

export async function setForumPostInteraction(
  postId: string,
  interaction: 'reaction' | 'bookmark' | 'repost',
  enabled: boolean,
  csrfToken: string,
  reaction = 'love',
): Promise<void> {
  await forumRequest(
    `/forum/posts/${encodeURIComponent(postId)}/${interaction}`,
    enabled ? 'POST' : 'DELETE',
    csrfToken,
    interaction === 'reaction' && enabled ? { reaction } : undefined,
  );
}

export async function markForumNotification(
  notificationId: string,
  read: boolean,
  csrfToken: string,
): Promise<void> {
  await forumRequest(
    `/forum/notifications/${encodeURIComponent(notificationId)}/read`,
    'PATCH',
    csrfToken,
    { read },
  );
}

export async function markAllForumNotificationsRead(
  csrfToken: string,
): Promise<void> {
  await forumRequest('/forum/notifications/read-all', 'POST', csrfToken);
}

export async function deleteForumPost(
  postId: string,
  csrfToken: string,
): Promise<void> {
  await forumRequest(
    `/forum/posts/${encodeURIComponent(postId)}`,
    'DELETE',
    csrfToken,
  );
}

export async function getSiteAccounts(): Promise<SiteAccount[]> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/site/admin/accounts`,
    {
      credentials: 'include',
      headers: { Accept: 'application/json' },
    },
  );
  if (!response.ok) throw await forumApiError(response);
  const value: unknown = await response.json();
  if (!Array.isArray(value) || !value.every(isSiteAccount))
    throw new Error('Invalid site account list');
  return value;
}

export async function deleteSiteAccount(
  accountId: string,
  csrfToken: string,
): Promise<void> {
  await forumRequest(
    `/site/admin/accounts/${encodeURIComponent(accountId)}`,
    'DELETE',
    csrfToken,
  );
}

export async function updateSiteAccountRoles(
  accountId: string,
  roles: SiteRole[],
  csrfToken: string,
): Promise<SiteRole[]> {
  const value = await forumRequest(
    `/site/admin/accounts/${encodeURIComponent(accountId)}/roles`,
    'PATCH',
    csrfToken,
    { roles },
  );
  if (!isSiteRoleArray(value)) throw new Error('Invalid site role response');
  return value;
}

export async function getForumMedia(): Promise<ForumMedia[]> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/media`,
    {
      credentials: 'include',
      headers: { Accept: 'application/json' },
    },
  );
  if (!response.ok) throw new Error(`Media library failed: ${response.status}`);
  const value: unknown = await response.json();
  if (
    !Array.isArray(value) ||
    !value.every(
      (item) =>
        item &&
        typeof item === 'object' &&
        'id' in item &&
        typeof item.id === 'string' &&
        'originalName' in item &&
        typeof item.originalName === 'string' &&
        'contentType' in item &&
        typeof item.contentType === 'string' &&
        'byteSize' in item &&
        typeof item.byteSize === 'number' &&
        'sha256' in item &&
        typeof item.sha256 === 'string' &&
        'url' in item &&
        typeof item.url === 'string' &&
        'createdAt' in item &&
        typeof item.createdAt === 'string',
    )
  ) {
    throw new Error('Invalid media library response');
  }
  return value as ForumMedia[];
}

export async function uploadForumMedia(
  file: File,
  csrfToken: string,
): Promise<ForumMedia> {
  const formData = new FormData();
  formData.set('file', file, file.name);
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/media`,
    {
      method: 'POST',
      credentials: 'include',
      headers: { Accept: 'application/json', 'X-CSRF-Token': csrfToken },
      body: formData,
    },
  );
  if (!response.ok) throw new Error(`Image upload failed: ${response.status}`);
  const value: unknown = await response.json();
  if (
    !value ||
    typeof value !== 'object' ||
    !('id' in value) ||
    typeof value.id !== 'string' ||
    !('originalName' in value) ||
    typeof value.originalName !== 'string' ||
    !('contentType' in value) ||
    typeof value.contentType !== 'string' ||
    !('byteSize' in value) ||
    typeof value.byteSize !== 'number' ||
    !('sha256' in value) ||
    typeof value.sha256 !== 'string' ||
    !('url' in value) ||
    typeof value.url !== 'string'
  ) {
    throw new Error('Invalid media upload response');
  }
  return value as ForumMedia;
}

export async function getForumComments(
  postId: string,
): Promise<ForumComment[]> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/forum/posts/${encodeURIComponent(postId)}/comments`,
    { credentials: 'include', headers: { Accept: 'application/json' } },
  );
  if (!response.ok)
    throw new Error(`Comments request failed: ${response.status}`);
  const value: unknown = await response.json();
  if (!isForumComments(value)) throw new Error('Invalid comments response');
  return value;
}

export async function createForumComment(
  postId: string,
  bodyMarkdown: string,
  csrfToken: string,
): Promise<string> {
  const value = await forumWrite(
    `/forum/posts/${encodeURIComponent(postId)}/comments`,
    { bodyMarkdown },
    csrfToken,
  );
  if (!isCreatedId(value)) throw new Error('Invalid comment response');
  return value.id;
}

export async function reportForumPost(
  postId: string,
  reason: string,
  csrfToken: string,
): Promise<string> {
  const value = await forumWrite(
    `/forum/posts/${encodeURIComponent(postId)}/report`,
    { reason },
    csrfToken,
  );
  if (!isCreatedId(value)) throw new Error('Invalid report response');
  return value.id;
}

export async function logoutForumSession(csrfToken: string): Promise<void> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}/auth/logout`,
    {
      method: 'POST',
      credentials: 'include',
      headers: { 'X-CSRF-Token': csrfToken },
    },
  );
  if (!response.ok) throw new Error(`Logout failed: ${response.status}`);
}

export async function updateForumProfile(
  profile: {
    displayName: string;
    handle?: string;
    bio?: string;
    location?: string;
    websiteUrl?: string;
  },
  csrfToken: string,
): Promise<ForumSession> {
  const value = await forumRequest(
    '/auth/account',
    'PATCH',
    csrfToken,
    profile,
  );
  if (!isForumSession(value)) throw new Error('Invalid profile response');
  return value;
}

async function forumWrite(
  path: string,
  body: object,
  csrfToken: string,
): Promise<unknown> {
  return forumRequest(path, 'POST', csrfToken, body);
}

async function forumRequest(
  path: string,
  method: 'POST' | 'DELETE' | 'PATCH',
  csrfToken: string,
  body?: object,
): Promise<unknown> {
  const response = await fetch(
    `${forumApiBase()}${forumApiPathPrefix()}${path}`,
    {
      method,
      credentials: 'include',
      headers: {
        'Content-Type': 'application/json',
        'X-CSRF-Token': csrfToken,
      },
      ...(body ? { body: JSON.stringify(body) } : {}),
    },
  );
  const responseText = await response.text();
  const value: unknown = responseText ? JSON.parse(responseText) : null;
  if (!response.ok) {
    const code = isApiError(value) ? value.code : 'REQUEST_FAILED';
    throw new Error(code);
  }
  return value;
}

function forumApiBase(): string {
  return new URL(apiEndpoint).origin;
}

function forumApiPathPrefix(): string {
  const pathname = new URL(apiEndpoint).pathname.replace(/\/$/, '');
  return pathname.endsWith('/graphql') ? pathname.slice(0, -8) : pathname;
}

function isForumPostsPage(value: unknown): value is ForumPostsPage {
  if (!value || typeof value !== 'object') return false;
  const page = value as Partial<ForumPostsPage>;
  return (
    Array.isArray(page.nodes) &&
    page.nodes.every(
      (post) =>
        typeof post.id === 'string' &&
        (typeof post.authorAccountId === 'string' ||
          post.authorAccountId === null) &&
        typeof post.title === 'string' &&
        typeof post.bodyMarkdown === 'string' &&
        typeof post.authorDisplayName === 'string' &&
        (typeof post.authorAvatarUrl === 'string' ||
          post.authorAvatarUrl === null) &&
        (typeof post.projectUrl === 'string' || post.projectUrl === null) &&
        typeof post.publishedAt === 'string',
    ) &&
    typeof page.pageInfo?.hasNextPage === 'boolean' &&
    (typeof page.pageInfo.endCursor === 'string' ||
      page.pageInfo.endCursor === null)
  );
}

function isForumSocialAccount(value: unknown): value is ForumSocialAccount {
  if (!value || typeof value !== 'object') return false;
  const account = value as Partial<ForumSocialAccount>;
  return (
    typeof account.id === 'string' &&
    typeof account.handle === 'string' &&
    typeof account.displayName === 'string' &&
    (typeof account.avatarUrl === 'string' || account.avatarUrl === null) &&
    typeof account.followedByViewer === 'boolean'
  );
}

function isForumConnectionsPage(value: unknown): value is ForumConnectionsPage {
  if (
    !value ||
    typeof value !== 'object' ||
    !('nodes' in value) ||
    !('pageInfo' in value)
  )
    return false;
  const page = value as Partial<ForumConnectionsPage>;
  return (
    Array.isArray(page.nodes) &&
    page.nodes.every(isForumSocialAccount) &&
    typeof page.pageInfo?.hasNextPage === 'boolean' &&
    (typeof page.pageInfo.endCursor === 'string' ||
      page.pageInfo.endCursor === null)
  );
}

function isForumProfileResponse(
  value: unknown,
): value is { profile: ForumProfile; posts: ForumPostsPage } {
  if (
    !value ||
    typeof value !== 'object' ||
    !('profile' in value) ||
    !('posts' in value)
  )
    return false;
  const profile = value.profile;
  if (!isForumSocialAccount(profile) || !isForumPostsPage(value.posts))
    return false;
  const candidate = profile as Partial<ForumProfile>;
  return (
    typeof candidate.bio === 'string' &&
    typeof candidate.location === 'string' &&
    (typeof candidate.websiteUrl === 'string' ||
      candidate.websiteUrl === null) &&
    typeof candidate.postCount === 'number' &&
    typeof candidate.followerCount === 'number' &&
    typeof candidate.followingCount === 'number'
  );
}

function isForumSearch(
  value: unknown,
): value is { posts: ForumPostsPage; people: ForumSocialAccount[] } {
  return (
    !!value &&
    typeof value === 'object' &&
    'posts' in value &&
    'people' in value &&
    isForumPostsPage(value.posts) &&
    Array.isArray(value.people) &&
    value.people.every(isForumSocialAccount)
  );
}

function isForumNotifications(value: unknown): value is ForumNotifications {
  if (!value || typeof value !== 'object' || !('nodes' in value)) return false;
  const candidate = value as Partial<ForumNotifications>;
  return (
    Array.isArray(candidate.nodes) &&
    candidate.nodes.every(
      (notification) =>
        !!notification &&
        typeof notification.id === 'string' &&
        typeof notification.kind === 'string' &&
        typeof notification.createdAt === 'string' &&
        (typeof notification.readAt === 'string' ||
          notification.readAt === null) &&
        (notification.actor === null ||
          isForumSocialAccount(notification.actor)) &&
        (typeof notification.postId === 'string' ||
          notification.postId === null) &&
        (typeof notification.commentId === 'string' ||
          notification.commentId === null),
    ) &&
    typeof candidate.unreadCount === 'number' &&
    !!candidate.pageInfo &&
    typeof candidate.pageInfo.hasNextPage === 'boolean' &&
    (typeof candidate.pageInfo.endCursor === 'string' ||
      candidate.pageInfo.endCursor === null)
  );
}

function isForumNotificationPreferences(
  value: unknown,
): value is ForumNotificationPreferences {
  if (!value || typeof value !== 'object') return false;
  const preferences = value as Partial<ForumNotificationPreferences>;
  return (
    typeof preferences.followsEnabled === 'boolean' &&
    typeof preferences.commentsEnabled === 'boolean' &&
    typeof preferences.reactionsEnabled === 'boolean' &&
    typeof preferences.repostsEnabled === 'boolean' &&
    typeof preferences.mentionsEnabled === 'boolean'
  );
}

function isForumSession(value: unknown): value is ForumSession {
  if (!value || typeof value !== 'object') return false;
  const session = value as Partial<ForumSession>;
  const account = session.account;
  return (
    (account === null ||
      (typeof account === 'object' &&
        typeof account.id === 'string' &&
        typeof account.displayName === 'string' &&
        typeof account.active === 'boolean' &&
        isSiteRoleArray(account.roles) &&
        (typeof account.avatarUrl === 'string' ||
          account.avatarUrl === null))) &&
    (typeof session.csrfToken === 'string' || session.csrfToken === null)
  );
}

function isSiteAccount(value: unknown): value is SiteAccount {
  if (!value || typeof value !== 'object') return false;
  const account = value as Partial<SiteAccount>;
  return (
    typeof account.id === 'string' &&
    (typeof account.email === 'string' || account.email === null) &&
    typeof account.displayName === 'string' &&
    isSiteRoleArray(account.roles)
  );
}

function isSiteRoleArray(value: unknown): value is SiteRole[] {
  return (
    Array.isArray(value) &&
    value.every(
      (role) =>
        role === 'member' || role === 'moderator' || role === 'site_admin',
    )
  );
}

function isForumComments(value: unknown): value is ForumComment[] {
  return (
    Array.isArray(value) &&
    value.every(
      (comment) =>
        typeof comment.id === 'string' &&
        typeof comment.postId === 'string' &&
        typeof comment.bodyMarkdown === 'string' &&
        typeof comment.authorDisplayName === 'string' &&
        (typeof comment.authorAvatarUrl === 'string' ||
          comment.authorAvatarUrl === null) &&
        typeof comment.createdAt === 'string',
    )
  );
}

function isCreatedId(value: unknown): value is { id: string } {
  return (
    !!value &&
    typeof value === 'object' &&
    'id' in value &&
    typeof value.id === 'string'
  );
}

function isApiError(value: unknown): value is { code: string } {
  return (
    !!value &&
    typeof value === 'object' &&
    'code' in value &&
    typeof value.code === 'string'
  );
}

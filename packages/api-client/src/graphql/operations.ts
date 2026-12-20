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

export type SocialPost = {
  id: string;
  authorAccountId: string | null;
  title: string;
  bodyMarkdown: string;
  authorDisplayName: string;
  authorAvatarUrl: string | null;
  projectUrl: string | null;
  publishedAt: string;
};

export type SocialPostsPage = {
  nodes: SocialPost[];
  pageInfo: { hasNextPage: boolean; endCursor: string | null };
};

export type SocialAccount = {
  id: string;
  handle: string;
  displayName: string;
  avatarUrl: string | null;
  followedByViewer: boolean;
};

export type SocialProfile = SocialAccount & {
  bio: string;
  location: string;
  websiteUrl: string | null;
  postCount: number;
  followerCount: number;
  followingCount: number;
};

export type SocialConnectionsPage = {
  nodes: SocialAccount[];
  pageInfo: { hasNextPage: boolean; endCursor: string | null };
};

export type SocialNotification = {
  id: string;
  kind: string;
  createdAt: string;
  readAt: string | null;
  actor: SocialAccount | null;
  postId: string | null;
  commentId: string | null;
};

export type SocialNotifications = {
  nodes: SocialNotification[];
  unreadCount: number;
  pageInfo: { hasNextPage: boolean; endCursor: string | null };
};

export type SocialNotificationPreferences = {
  followsEnabled: boolean;
  commentsEnabled: boolean;
  reactionsEnabled: boolean;
  repostsEnabled: boolean;
  mentionsEnabled: boolean;
};

export type SocialMedia = {
  id: string;
  originalName: string;
  contentType: string;
  byteSize: number;
  sha256: string;
  url: string;
  createdAt?: string;
};

export type AccountSession = {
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

export type SocialComment = {
  id: string;
  postId: string;
  bodyMarkdown: string;
  authorDisplayName: string;
  authorAvatarUrl: string | null;
  createdAt: string;
};

const apiEndpoint =
  import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql';

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string | null,
  ) {
    super(`API request failed with status ${status}`);
    this.name = 'ApiError';
  }
}

async function apiError(response: Response): Promise<ApiError> {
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
  return new ApiError(response.status, code);
}

export async function getSocialPosts(variables: {
  first: number;
  after?: string | null;
  search?: string;
  feed?: 'recent' | 'following' | 'hot';
  topic?: string;
  postType?: 'project' | 'insight' | 'question' | 'discussion';
}): Promise<SocialPostsPage> {
  const url = new URL(apiEndpoint);
  url.pathname = `${apiPathPrefix()}/social/posts`;
  url.searchParams.set('first', String(variables.first));
  if (variables.after) url.searchParams.set('after', variables.after);
  if (variables.search) url.searchParams.set('q', variables.search);
  if (variables.feed) url.searchParams.set('feed', variables.feed);
  if (variables.topic) url.searchParams.set('topic', variables.topic);
  if (variables.postType) url.searchParams.set('post_type', variables.postType);

  const response = await fetch(url, {
    headers: { Accept: 'application/json' },
  });
  if (!response.ok)
    throw new Error(`Social request failed: ${response.status}`);

  const value: unknown = await response.json();
  if (!isSocialPostsPage(value)) throw new Error('Invalid social response');
  return value;
}

export async function getAccountSession(): Promise<AccountSession> {
  const response = await fetch(`${apiBase()}${apiPathPrefix()}/auth/session`, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok)
    throw new Error(`Session request failed: ${response.status}`);
  const value: unknown = await response.json();
  if (!isAccountSession(value)) throw new Error('Invalid session response');
  return value;
}

export async function startLocalAccountSession(
  account: 'alice' | 'bob',
): Promise<AccountSession> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/__local/test-session`,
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
  if (!isAccountSession(value)) throw new Error('Invalid session response');
  return value;
}

export async function registerEmailAccount(input: {
  email: string;
  password: string;
  displayName: string;
  ageConfirmed: boolean;
  termsAccepted: boolean;
  termsVersion: string;
  confirmationSubject: string;
  confirmationBody: string;
  mobile?: boolean;
  mobileApp?: 'site' | 'store' | 'social';
  returnTo?: string;
}): Promise<{ localVerifyUrl: string | null }> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/auth/email/register`,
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
  if (!response.ok) throw await apiError(response);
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

export async function loginEmailAccount(input: {
  email: string;
  password: string;
}): Promise<AccountSession> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/auth/email/login`,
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
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isAccountSession(value) || !value.account || !value.csrfToken) {
    throw new Error('Invalid email login response');
  }
  return value;
}

export async function exchangeMobileAccountOAuthCode(
  code: string,
): Promise<AccountSession> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/auth/mobile/exchange`,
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
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isAccountSession(value) || !value.account || !value.csrfToken) {
    throw new Error('Invalid mobile authentication response');
  }
  return value;
}

export async function createSocialPost(
  input: {
    title: string;
    bodyMarkdown: string;
    projectUrl?: string;
    postType?: 'project' | 'insight' | 'question' | 'discussion';
    topic?: string;
  },
  csrfToken: string,
): Promise<string> {
  const value = await socialWrite('/social/posts', input, csrfToken);
  if (!isCreatedId(value)) throw new Error('Invalid publication response');
  return value.id;
}

export async function searchSocial(query: string): Promise<{
  posts: SocialPostsPage;
  people: SocialAccount[];
}> {
  const url = new URL(`${apiBase()}${apiPathPrefix()}/social/search`);
  url.searchParams.set('q', query);
  url.searchParams.set('first', '20');
  const response = await fetch(url, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isSocialSearch(value)) throw new Error('Invalid search response');
  return value;
}

export async function getSocialProfile(handle: string): Promise<{
  profile: SocialProfile;
  posts: SocialPostsPage;
}> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/social/profiles/${encodeURIComponent(handle)}`,
    { credentials: 'include', headers: { Accept: 'application/json' } },
  );
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isSocialProfileResponse(value))
    throw new Error('Invalid profile response');
  return value;
}

export async function getSocialProfileConnections(
  handle: string,
  section: 'followers' | 'following',
  first = 20,
  after?: string,
): Promise<SocialConnectionsPage> {
  const url = new URL(
    `${apiBase()}${apiPathPrefix()}/social/profiles/${encodeURIComponent(handle)}/${section}`,
  );
  url.searchParams.set('first', String(first));
  if (after) url.searchParams.set('after', after);
  const response = await fetch(url, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isSocialConnectionsPage(value))
    throw new Error('Invalid profile connections response');
  return value;
}

export async function getSocialNotifications(
  first = 20,
  after?: string,
  filter: 'all' | 'unread' | 'history' = 'all',
): Promise<SocialNotifications> {
  const url = new URL(`${apiBase()}${apiPathPrefix()}/social/notifications`);
  url.searchParams.set('first', String(first));
  url.searchParams.set('filter', filter);
  if (after) url.searchParams.set('after', after);
  const response = await fetch(url, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isSocialNotifications(value))
    throw new Error('Invalid notifications response');
  return value;
}

export async function getSocialNotificationPreferences(): Promise<SocialNotificationPreferences> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/social/notifications/preferences`,
    { credentials: 'include', headers: { Accept: 'application/json' } },
  );
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!isSocialNotificationPreferences(value))
    throw new Error('Invalid notification preferences response');
  return value;
}

export async function updateSocialNotificationPreferences(
  preferences: SocialNotificationPreferences,
  csrfToken: string,
): Promise<SocialNotificationPreferences> {
  const value = await socialRequest(
    '/social/notifications/preferences',
    'PATCH',
    csrfToken,
    preferences,
  );
  if (!isSocialNotificationPreferences(value))
    throw new Error('Invalid notification preferences response');
  return value;
}

export async function setSocialRelationship(
  accountId: string,
  relationship: 'follow' | 'block' | 'mute',
  enabled: boolean,
  csrfToken: string,
): Promise<void> {
  await socialRequest(
    `/social/accounts/${encodeURIComponent(accountId)}/${relationship}`,
    enabled ? 'POST' : 'DELETE',
    csrfToken,
  );
}

export async function setSocialPostInteraction(
  postId: string,
  interaction: 'reaction' | 'bookmark' | 'repost',
  enabled: boolean,
  csrfToken: string,
  reaction = 'love',
): Promise<void> {
  await socialRequest(
    `/social/posts/${encodeURIComponent(postId)}/${interaction}`,
    enabled ? 'POST' : 'DELETE',
    csrfToken,
    interaction === 'reaction' && enabled ? { reaction } : undefined,
  );
}

export async function markSocialNotification(
  notificationId: string,
  read: boolean,
  csrfToken: string,
): Promise<void> {
  await socialRequest(
    `/social/notifications/${encodeURIComponent(notificationId)}/read`,
    'PATCH',
    csrfToken,
    { read },
  );
}

export async function markAllSocialNotificationsRead(
  csrfToken: string,
): Promise<void> {
  await socialRequest('/social/notifications/read-all', 'POST', csrfToken);
}

export async function deleteSocialPost(
  postId: string,
  csrfToken: string,
): Promise<void> {
  await socialRequest(
    `/social/posts/${encodeURIComponent(postId)}`,
    'DELETE',
    csrfToken,
  );
}

export async function getSiteAccounts(): Promise<SiteAccount[]> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/site/admin/accounts`,
    {
      credentials: 'include',
      headers: { Accept: 'application/json' },
    },
  );
  if (!response.ok) throw await apiError(response);
  const value: unknown = await response.json();
  if (!Array.isArray(value) || !value.every(isSiteAccount))
    throw new Error('Invalid site account list');
  return value;
}

export async function deleteSiteAccount(
  accountId: string,
  csrfToken: string,
): Promise<void> {
  await socialRequest(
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
  const value = await socialRequest(
    `/site/admin/accounts/${encodeURIComponent(accountId)}/roles`,
    'PATCH',
    csrfToken,
    { roles },
  );
  if (!isSiteRoleArray(value)) throw new Error('Invalid site role response');
  return value;
}

export async function getSocialMedia(): Promise<SocialMedia[]> {
  const response = await fetch(`${apiBase()}${apiPathPrefix()}/social/media`, {
    credentials: 'include',
    headers: { Accept: 'application/json' },
  });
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
  return value as SocialMedia[];
}

export async function uploadSocialMedia(
  file: File,
  csrfToken: string,
): Promise<SocialMedia> {
  const formData = new FormData();
  formData.set('file', file, file.name);
  const response = await fetch(`${apiBase()}${apiPathPrefix()}/social/media`, {
    method: 'POST',
    credentials: 'include',
    headers: { Accept: 'application/json', 'X-CSRF-Token': csrfToken },
    body: formData,
  });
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
  return value as SocialMedia;
}

export async function getSocialComments(
  postId: string,
): Promise<SocialComment[]> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/social/posts/${encodeURIComponent(postId)}/comments`,
    { credentials: 'include', headers: { Accept: 'application/json' } },
  );
  if (!response.ok)
    throw new Error(`Comments request failed: ${response.status}`);
  const value: unknown = await response.json();
  if (!isSocialComments(value)) throw new Error('Invalid comments response');
  return value;
}

export async function createSocialComment(
  postId: string,
  bodyMarkdown: string,
  csrfToken: string,
): Promise<string> {
  const value = await socialWrite(
    `/social/posts/${encodeURIComponent(postId)}/comments`,
    { bodyMarkdown },
    csrfToken,
  );
  if (!isCreatedId(value)) throw new Error('Invalid comment response');
  return value.id;
}

export async function reportSocialPost(
  postId: string,
  reason: string,
  csrfToken: string,
): Promise<string> {
  const value = await socialWrite(
    `/social/posts/${encodeURIComponent(postId)}/report`,
    { reason },
    csrfToken,
  );
  if (!isCreatedId(value)) throw new Error('Invalid report response');
  return value.id;
}

export async function logoutAccountSession(csrfToken: string): Promise<void> {
  const response = await fetch(`${apiBase()}${apiPathPrefix()}/auth/logout`, {
    method: 'POST',
    credentials: 'include',
    headers: { 'X-CSRF-Token': csrfToken },
  });
  if (!response.ok) throw new Error(`Logout failed: ${response.status}`);
}

export async function updateSocialProfile(
  profile: {
    displayName: string;
    handle?: string;
    bio?: string;
    location?: string;
    websiteUrl?: string;
  },
  csrfToken: string,
): Promise<AccountSession> {
  const value = await socialRequest(
    '/auth/account',
    'PATCH',
    csrfToken,
    profile,
  );
  if (!isAccountSession(value)) throw new Error('Invalid profile response');
  return value;
}

async function socialWrite(
  path: string,
  body: object,
  csrfToken: string,
): Promise<unknown> {
  return socialRequest(path, 'POST', csrfToken, body);
}

async function socialRequest(
  path: string,
  method: 'POST' | 'DELETE' | 'PATCH',
  csrfToken: string,
  body?: object,
): Promise<unknown> {
  const response = await fetch(`${apiBase()}${apiPathPrefix()}${path}`, {
    method,
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      'X-CSRF-Token': csrfToken,
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
  });
  const responseText = await response.text();
  const value: unknown = responseText ? JSON.parse(responseText) : null;
  if (!response.ok) {
    const code = isApiError(value) ? value.code : 'REQUEST_FAILED';
    throw new Error(code);
  }
  return value;
}

function apiBase(): string {
  return new URL(apiEndpoint).origin;
}

function apiPathPrefix(): string {
  const pathname = new URL(apiEndpoint).pathname.replace(/\/$/, '');
  return pathname.endsWith('/graphql') ? pathname.slice(0, -8) : pathname;
}

function isSocialPostsPage(value: unknown): value is SocialPostsPage {
  if (!value || typeof value !== 'object') return false;
  const page = value as Partial<SocialPostsPage>;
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

function isSocialAccount(value: unknown): value is SocialAccount {
  if (!value || typeof value !== 'object') return false;
  const account = value as Partial<SocialAccount>;
  return (
    typeof account.id === 'string' &&
    typeof account.handle === 'string' &&
    typeof account.displayName === 'string' &&
    (typeof account.avatarUrl === 'string' || account.avatarUrl === null) &&
    typeof account.followedByViewer === 'boolean'
  );
}

function isSocialConnectionsPage(
  value: unknown,
): value is SocialConnectionsPage {
  if (
    !value ||
    typeof value !== 'object' ||
    !('nodes' in value) ||
    !('pageInfo' in value)
  )
    return false;
  const page = value as Partial<SocialConnectionsPage>;
  return (
    Array.isArray(page.nodes) &&
    page.nodes.every(isSocialAccount) &&
    typeof page.pageInfo?.hasNextPage === 'boolean' &&
    (typeof page.pageInfo.endCursor === 'string' ||
      page.pageInfo.endCursor === null)
  );
}

function isSocialProfileResponse(
  value: unknown,
): value is { profile: SocialProfile; posts: SocialPostsPage } {
  if (
    !value ||
    typeof value !== 'object' ||
    !('profile' in value) ||
    !('posts' in value)
  )
    return false;
  const profile = value.profile;
  if (!isSocialAccount(profile) || !isSocialPostsPage(value.posts))
    return false;
  const candidate = profile as Partial<SocialProfile>;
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

function isSocialSearch(
  value: unknown,
): value is { posts: SocialPostsPage; people: SocialAccount[] } {
  return (
    !!value &&
    typeof value === 'object' &&
    'posts' in value &&
    'people' in value &&
    isSocialPostsPage(value.posts) &&
    Array.isArray(value.people) &&
    value.people.every(isSocialAccount)
  );
}

function isSocialNotifications(value: unknown): value is SocialNotifications {
  if (!value || typeof value !== 'object' || !('nodes' in value)) return false;
  const candidate = value as Partial<SocialNotifications>;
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
        (notification.actor === null || isSocialAccount(notification.actor)) &&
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

function isSocialNotificationPreferences(
  value: unknown,
): value is SocialNotificationPreferences {
  if (!value || typeof value !== 'object') return false;
  const preferences = value as Partial<SocialNotificationPreferences>;
  return (
    typeof preferences.followsEnabled === 'boolean' &&
    typeof preferences.commentsEnabled === 'boolean' &&
    typeof preferences.reactionsEnabled === 'boolean' &&
    typeof preferences.repostsEnabled === 'boolean' &&
    typeof preferences.mentionsEnabled === 'boolean'
  );
}

function isAccountSession(value: unknown): value is AccountSession {
  if (!value || typeof value !== 'object') return false;
  const session = value as Partial<AccountSession>;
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

function isSocialComments(value: unknown): value is SocialComment[] {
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

export async function requestPasswordReset(email: string): Promise<void> {
  await passwordRecoveryRequest('requestPasswordReset', { email });
}

export async function resetAccountPassword(
  token: string,
  password: string,
): Promise<void> {
  await passwordRecoveryRequest('resetPassword', { token, password });
}

async function passwordRecoveryRequest(
  method: 'requestPasswordReset' | 'resetPassword',
  payload: Record<string, string>,
): Promise<void> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/xrpc/com.atproto.server.${method}`,
    {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
      },
      body: JSON.stringify(payload),
    },
  );
  if (!response.ok) throw await apiError(response);
}

export async function beginAccountOAuthLink(
  provider: 'google' | 'github',
  csrfToken: string,
  returnTo: string,
): Promise<string> {
  const query = new URLSearchParams({ returnTo, returnPath: '/dashboard' });
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/auth/${provider}/link?${query}`,
    {
      method: 'POST',
      credentials: 'include',
      headers: { 'X-CSRF-Token': csrfToken },
    },
  );
  if (!response.ok) throw new Error(`OAuth link failed: ${response.status}`);
  const value: unknown = await response.json();
  if (
    !value ||
    typeof value !== 'object' ||
    !('authorizationUrl' in value) ||
    typeof value.authorizationUrl !== 'string'
  )
    throw new Error('Invalid OAuth response');
  const url = new URL(value.authorizationUrl);
  const expected = provider === 'google' ? 'accounts.google.com' : 'github.com';
  if (url.protocol !== 'https:' || url.hostname !== expected)
    throw new Error('Invalid OAuth destination');
  return url.href;
}

export async function authorizeSocialMobileSession(
  csrfToken: string,
): Promise<string> {
  const response = await fetch(
    `${apiBase()}${apiPathPrefix()}/auth/mobile/authorize`,
    {
      method: 'POST',
      credentials: 'include',
      headers: { 'X-CSRF-Token': csrfToken, Accept: 'application/json' },
    },
  );
  if (!response.ok) throw await apiError(response);
  const value: { code?: string } = await response.json();
  if (!value.code) throw new Error('Código de acesso móvel inválido');
  return value.code;
}

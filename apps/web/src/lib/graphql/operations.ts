import type {
  BackendCapabilitiesQuery,
  BackendModulesQuery,
  EchoMutation,
  EchoMutationVariables,
} from '@baudeberries/types/graphql';
import backendCapabilitiesDocument from '../../graphql/backend-capabilities.graphql?raw';
import backendModulesDocument from '../../graphql/backend-modules.graphql?raw';
import echoDocument from '../../graphql/echo.graphql?raw';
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
}): Promise<ForumPostsPage> {
  const url = new URL(apiEndpoint);
  url.pathname = `${forumApiPathPrefix()}/forum/posts`;
  url.searchParams.set('first', String(variables.first));
  if (variables.after) url.searchParams.set('after', variables.after);
  if (variables.search) url.searchParams.set('q', variables.search);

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

export async function createForumPost(
  input: { title: string; bodyMarkdown: string; projectUrl?: string },
  csrfToken: string,
): Promise<string> {
  const value = await forumWrite('/forum/posts', input, csrfToken);
  if (!isCreatedId(value)) throw new Error('Invalid publication response');
  return value.id;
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
  displayName: string,
  csrfToken: string,
): Promise<ForumSession> {
  const value = await forumRequest('/auth/account', 'PATCH', csrfToken, {
    displayName,
  });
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

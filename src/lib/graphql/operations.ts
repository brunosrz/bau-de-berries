import type {
  BackendCapabilitiesQuery,
  BackendModulesQuery,
  EchoMutation,
  EchoMutationVariables,
} from '../../graphql/generated.js';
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

const apiEndpoint =
  import.meta.env.VITE_API_URL ?? 'http://localhost:8787/graphql';

export async function getForumPosts(variables: {
  first: number;
  after?: string | null;
}): Promise<ForumPostsPage> {
  const url = new URL(apiEndpoint);
  url.pathname = '/forum/posts';
  url.searchParams.set('first', String(variables.first));
  if (variables.after) url.searchParams.set('after', variables.after);

  const response = await fetch(url, {
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) throw new Error(`Forum request failed: ${response.status}`);

  const value: unknown = await response.json();
  if (!isForumPostsPage(value)) throw new Error('Invalid forum response');
  return value;
}

function isForumPostsPage(value: unknown): value is ForumPostsPage {
  if (!value || typeof value !== 'object') return false;
  const page = value as Partial<ForumPostsPage>;
  return (
    Array.isArray(page.nodes) &&
    page.nodes.every(
      (post) =>
        typeof post.id === 'string' &&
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

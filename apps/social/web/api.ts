import type {
  SocialFeedQuery,
  SocialSessionQuery,
  SocialProfileQuery,
  SocialSearchQuery,
  SocialCommentsQuery,
  SocialNotificationsQuery,
} from '@baudeberries/types/graphql';

export type Page = SocialFeedQuery['socialPosts'];
export type Post = Page['nodes'][number];
export type Session = SocialSessionQuery['accountSession'];
export type Profile = SocialProfileQuery['socialProfile']['profile'];
export type Person = SocialSearchQuery['socialSearch']['people'][number];
export type Comment = SocialCommentsQuery['socialComments'][number];
export type Notification =
  SocialNotificationsQuery['socialNotifications']['nodes'][number];

export class SocialApiError extends Error {
  constructor(public code: string) {
    super(code);
  }
}

export async function graphql<T>(
  query: SocialOperation,
  variables: Record<string, unknown> = {},
  csrf?: string | null,
): Promise<T> {
  const response = await fetch(import.meta.env.VITE_SOCIAL_API_URL, {
    method: 'POST',
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...(csrf ? { 'X-CSRF-Token': csrf } : {}),
    },
    body: JSON.stringify({
      query: query.document,
      variables,
      operationName: query.name,
    }),
  });
  if (!response.ok) throw new SocialApiError('HTTP_' + response.status);
  const result: { data?: T; errors?: { extensions?: { code?: string } }[] } =
    await response.json();
  if (result.errors?.length)
    throw new SocialApiError(
      result.errors[0].extensions?.code ?? 'GRAPHQL_ERROR',
    );
  if (!result.data) throw new SocialApiError('INVALID_RESPONSE');
  return result.data;
}

import feedDocument from '@baudeberries/api-client/social/feed.graphql?raw';
import communityDocument from '@baudeberries/api-client/social/community.graphql?raw';

import { selectGraphqlOperation } from '@baudeberries/api-client/select-operation';

// O Worker valida a complexidade do documento completo.
const documents = feedDocument + '\n' + communityDocument;
type SocialOperation = { document: string; name: string };
function operation(name: string): SocialOperation {
  return { document: selectGraphqlOperation(documents, name), name };
}
export const feedQuery = operation('SocialFeed');
export const sessionQuery = operation('SocialSession');
export const profileQuery = operation('SocialProfile');
export const searchQuery = operation('SocialSearch');
export const notificationsQuery = operation('SocialNotifications');
export const commentsQuery = operation('SocialComments');
export const postQuery = operation('SocialPost');
export const createPostMutation = operation('SocialCreatePost');
export const deletePostMutation = operation('SocialDeletePost');
export const commentMutation = operation('SocialCreateComment');
export const interactionMutation = operation('SocialInteraction');
export const relationshipMutation = operation('SocialRelationship');

export async function uploadImage(file: File, csrf: string): Promise<string> {
  const form = new FormData();
  form.set('file', file);
  const response = await fetch(
    import.meta.env.VITE_SOCIAL_API_URL.replace(/\/graphql$/, '/social/media'),
    {
      method: 'POST',
      credentials: 'include',
      headers: { 'X-CSRF-Token': csrf },
      body: form,
    },
  );
  if (!response.ok) throw new SocialApiError('UPLOAD_FAILED');
  const data: { url?: string } = await response.json();
  if (!data.url || !/^https?:\/\//.test(data.url))
    throw new SocialApiError('INVALID_RESPONSE');
  return data.url;
}

export const readNotificationsMutation = operation('SocialReadNotifications');

export const updateProfileMutation = operation('SocialUpdateProfile');
export const reportPostMutation = operation('SocialReportPost');

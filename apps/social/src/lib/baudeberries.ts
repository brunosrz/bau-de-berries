import type {
  SocialProfileQuery,
  SocialSessionQuery,
  SocialSearchQuery,
  SocialUpdateProfileMutationVariables,
} from '@baudeberries/types/graphql';

import { operations } from '../../native/operations.generated';

const api = (
  process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com'
).replace(/\/$/, '');

export async function socialRequest<T>(
  operation: keyof typeof operations,
  variables: Record<string, unknown> = {},
  csrf?: string | null,
): Promise<T> {
  const response = await fetch(api + '/graphql', {
    method: 'POST',
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...(csrf ? { 'X-CSRF-Token': csrf } : {}),
    },
    body: JSON.stringify({
      query: operations[operation],
      operationName: operation,
      variables,
    }),
  });
  if (!response.ok) throw new Error('SOCIAL_HTTP_ERROR');
  const result: { data?: T; errors?: unknown[] } = await response.json();
  if (result.errors?.length || !result.data) throw new Error('SOCIAL_GRAPHQL_ERROR');
  return result.data;
}

export async function getSocialProfile(handle: string) {
  const result = await socialRequest<SocialProfileQuery>('SocialProfile', { handle });
  return result.socialProfile;
}

export async function updateSocialProfile(input: SocialUpdateProfileMutationVariables['input']) {
  const session = await socialRequest<SocialSessionQuery>('SocialSession');
  if (!session.accountSession.account || !session.accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED');
  }
  return socialRequest('SocialUpdateProfile', { input }, session.accountSession.csrfToken);
}

export async function searchSocial(query: string) {
  const result = await socialRequest<SocialSearchQuery>('SocialSearch', { query });
  return result.socialSearch;
}

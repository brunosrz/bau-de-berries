import type {
  SocialPeopleQuery,
  SocialProfileQuery,
  SocialSessionQuery,
  SocialSearchQuery,
  SocialUpdateProfileMutationVariables,
} from '@baudeberries/types/graphql';

import { operations } from '../../native/operations.generated';
import {socialActorDid, socialActorId, socialPostId} from './social-views';
import type {app} from '#/lexicons';

const api = (
  process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com'
).replace(/\/$/, '');

export async function socialRequest<T>(
  operation: keyof typeof operations,
  variables: Record<string, unknown> = {},
  csrf?: string | null,
  signal?: AbortSignal,
): Promise<T> {
  const response = await fetch(api + '/graphql', {
    method: 'POST',
    credentials: 'include',
    signal,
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
  const result: { data?: T; errors?: {extensions?: {code?: string}}[] } = await response.json();
  if (result.errors?.length || !result.data) {
    throw new Error(result.errors?.[0]?.extensions?.code || 'SOCIAL_GRAPHQL_ERROR');
  }
  return result.data;
}

export async function getSocialProfile(handle: string) {
  const result = await socialRequest<SocialProfileQuery>('SocialProfile', { handle });
  return result.socialProfile;
}

export function socialPerson(value: SocialPeopleQuery['socialPeople']['nodes'][number]) {
  return {
    did: socialActorDid(value.id),
    handle: value.handle,
    displayName: value.displayName,
    avatar: value.avatarUrl ?? undefined,
    viewer: {following: value.followedByViewer ? socialActorDid(value.id) : undefined},
  } as unknown as app.bsky.actor.defs.ProfileView;
}

export async function getSocialPostActors(
  uri: string,
  kind: 'likes' | 'reposts',
  first: number,
  after?: string,
) {
  const page = await socialRequest<SocialPeopleQuery>('SocialPeople', {
    actor: socialPostId(uri), kind, first, after,
  });
  return {
    people: page.socialPeople.nodes.map(socialPerson),
    cursor: page.socialPeople.pageInfo.hasNextPage
      ? page.socialPeople.pageInfo.endCursor ?? undefined : undefined,
  };
}

export async function getSocialPeople(
  actor: string,
  kind: 'followers' | 'following',
  first: number,
  after?: string,
) {
  const [result, {profile}] = await Promise.all([
    socialRequest<SocialPeopleQuery>('SocialPeople', {
      actor: socialActorId(actor), kind, first, after,
    }),
    getSocialProfile(socialActorId(actor)),
  ]);
  return {
    people: result.socialPeople.nodes.map(socialPerson),
    subject: socialPerson(profile),
    cursor: result.socialPeople.pageInfo.hasNextPage
      ? result.socialPeople.pageInfo.endCursor ?? undefined : undefined,
  };
}

export async function updateSocialProfile(input: SocialUpdateProfileMutationVariables['input']) {
  const session = await socialRequest<SocialSessionQuery>('SocialSession');
  if (!session.accountSession.account || !session.accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED');
  }
  return socialRequest('SocialUpdateProfile', { input }, session.accountSession.csrfToken);
}

/** Atualiza a fixação sem sobrescrever os demais dados do registro de perfil. */
export async function setSocialPinnedPost(repo: string, pinnedPost?: {uri: string; cid: string}) {
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  }
  const input = {repo, collection: 'app.bsky.actor.profile', rkey: 'self'}
  for (let attempt = 0; attempt < 3; attempt++) {
    let existing: {cid: string; value: Record<string, unknown>} | undefined
    try {
      const result = await socialRequest<{
        socialRepository: {cid: string; value: Record<string, unknown>}
      }>('SocialRepository', {method: 'getRecord', input})
      existing = result.socialRepository
    } catch (error) {
      if (!(error instanceof Error) || error.message !== 'NOT_FOUND') throw error
    }
    const record = {...existing?.value, $type: 'app.bsky.actor.profile', pinnedPost}
    try {
      await socialRequest('SocialRepository', {
        method: 'putRecord',
        input: {...input, record, swapRecord: existing?.cid},
      }, accountSession.csrfToken)
      return
    } catch (error) {
      if (!(error instanceof Error) || error.message !== 'CONFLICT' || attempt === 2) throw error
    }
  }
}

export async function searchSocial(query: string) {
  const result = await socialRequest<SocialSearchQuery>('SocialSearch', { query });
  return result.socialSearch;
}

export async function getSocialFeed(
  first: number,
  after?: string,
  feed: 'recent' | 'following' | 'hot' | 'bookmarks' = 'recent',
  author?: string,
) {
  const result = await socialRequest<import('@baudeberries/types/graphql').SocialFeedQuery>(
    'SocialFeed', {first: Math.min(10, Math.max(1, first)), after: after || undefined, feed, author},
  )
  return result.socialPosts
}

export async function setSocialInteraction(
  id: string,
  kind: 'reaction' | 'repost' | 'bookmark',
  enabled: boolean,
) {
  const session = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!session.accountSession.account || !session.accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  }
  return socialRequest('SocialInteraction', {id, kind, enabled}, session.accountSession.csrfToken)
}

export async function deleteSocialPost(id: string) {
  const session = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!session.accountSession.account || !session.accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  }
  return socialRequest('SocialDeletePost', {id}, session.accountSession.csrfToken)
}

export async function getSocialPost(id: string) {
  const result = await socialRequest<import('@baudeberries/types/graphql').SocialPostQuery>('SocialPost', {id})
  if (!result.socialPost) throw new Error('SOCIAL_POST_NOT_FOUND')
  return result.socialPost
}

export async function setSocialRelationship(id: string, kind: 'follow' | 'block' | 'mute', enabled: boolean) {
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  return socialRequest('SocialRelationship', {id, kind, enabled}, accountSession.csrfToken)
}

export async function getSocialComments(id: string) {
  const result = await socialRequest<import('@baudeberries/types/graphql').SocialCommentsQuery>('SocialComments', {id})
  return result.socialComments
}

export async function createSocialComment(id: string, body: string, parent?: string, quote?: string) {
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  const result = await socialRequest<import('@baudeberries/types/graphql').SocialCreateCommentMutation>(
    'SocialCreateComment', {id, body, parent, quote}, accountSession.csrfToken,
  )
  return result.createSocialComment as {id: string}
}

export async function createSocialPost(title: string, bodyMarkdown: string, quotePostId?: string) {
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  const result = await socialRequest<import('@baudeberries/types/graphql').SocialCreatePostMutation>(
    'SocialCreatePost', {input: {title, bodyMarkdown, quotePostId}}, accountSession.csrfToken,
  )
  return result.createSocialPost as {id: string}
}

export async function uploadSocialBlob(init: RequestInit, csrf: string) {
  const headers = new Headers(init.headers)
  headers.set('X-CSRF-Token', csrf)
  const response = await fetch(api + '/social/blob', {
    method: 'POST', credentials: 'include', headers, body: init.body,
  })
  return response
}

export class SocialVideoSizeError extends Error {
  constructor(readonly maxBytes: number) {
    super('SOCIAL_VIDEO_LIMIT_EXCEEDED')
  }
}

export async function uploadSocialVideo(video: import('#/lib/media/video/types').CompressedVideo, csrf: string, signal: AbortSignal) {
  const {socialGraph: limits} = await socialRequest<{socialGraph: {
    videoMaxBytes: number
    videoMimeTypes: string[]
  }}>('SocialGraph', {method: 'social.mediaLimits', input: {}}, csrf)
  if (video.size > limits.videoMaxBytes) throw new SocialVideoSizeError(limits.videoMaxBytes)
  if (!limits.videoMimeTypes.includes(video.mimeType)) throw new Error('Formato de vídeo não suportado')
  const mime = video.mimeType
  if (mime !== 'video/mp4' && mime !== 'video/webm') throw new Error('Formato de vídeo não suportado')
  const form = new FormData()
  const name = mime === 'video/mp4' ? 'video.mp4' : 'video.webm'
  if (typeof navigator !== 'undefined' && navigator.product !== 'ReactNative') {
    const blob = video.bytes ? new Blob([video.bytes], {type: mime}) : await fetch(video.uri, {signal}).then(r => {
      if (!r.ok) throw new Error('SOCIAL_VIDEO_READ_FAILED')
      return r.blob()
    })
    form.append('file', blob, name)
  } else {
    form.append('file', {uri: video.uri, type: mime, name} as unknown as Blob)
  }
  const response = await fetch(api + '/social/media', {
    method: 'POST', credentials: 'include', headers: {'X-CSRF-Token': csrf}, body: form, signal,
  })
  if (!response.ok) throw new Error('SOCIAL_VIDEO_UPLOAD_FAILED')
  const result: {url?: string} = await response.json()
  if (!result.url || !/^https?:\/\//.test(result.url)) throw new Error('SOCIAL_INVALID_VIDEO_URL')
  return result.url
}

export async function uploadSocialImage(uri: string, mime: string, csrf: string) {
  const form = new FormData()
  if (typeof navigator !== 'undefined' && navigator.product !== 'ReactNative') {
    const image = await fetch(uri).then(response => {
      if (!response.ok) throw new Error('SOCIAL_IMAGE_READ_FAILED')
      return response.blob()
    })
    form.append('file', image, 'image.' + (mime.split('/')[1] || 'png'))
  } else {
    form.append('file', {uri, type: mime, name: 'image.' + (mime.split('/')[1] || 'png')} as unknown as Blob)
  }
  const response = await fetch(api + '/social/media', {
    method: 'POST', credentials: 'include', headers: {'X-CSRF-Token': csrf}, body: form,
  })
  if (!response.ok) throw new Error('SOCIAL_IMAGE_UPLOAD_FAILED')
  const result: {url?: string} = await response.json()
  if (!result.url || !/^https?:\/\//.test(result.url)) throw new Error('SOCIAL_INVALID_IMAGE_URL')
  return result.url
}

export async function getSocialNotifications(after?: string, feed?: string) {
  const result = await socialRequest<import('@baudeberries/types/graphql').SocialNotificationsQuery>(
    'SocialNotifications', {after, feed},
  )
  return result.socialNotifications
}

export async function markSocialNotificationsRead() {
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  return socialRequest('SocialReadNotifications', {}, accountSession.csrfToken)
}

export async function uploadSocialProfileImage(uri: string, mime: string) {
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  }
  return uploadSocialImage(uri, mime, accountSession.csrfToken)
}

export async function uploadSocialCaption(file: File, csrf: string) {
  const form = new FormData()
  const caption = new Blob([file], {type: 'text/vtt'})
  form.append('file', caption, 'caption.vtt')
  const response = await fetch(api + '/social/media', {
    method: 'POST', credentials: 'include', headers: {'X-CSRF-Token': csrf}, body: form,
  })
  if (!response.ok) throw new Error('SOCIAL_CAPTION_UPLOAD_FAILED')
  const result: {url?: string} = await response.json()
  if (!result.url || !/^https?:\/\//.test(result.url)) throw new Error('SOCIAL_INVALID_CAPTION_URL')
  return result.url
}

/** Consulta um gerador específico do Baú, preservando seu cursor. */
export async function getSocialGeneratedFeed(
  feed: string,
  limit: number,
  cursor?: string,
  signal?: AbortSignal,
): Promise<{feed: app.bsky.feed.defs.FeedViewPost[]; cursor?: string}> {
  const result = await socialRequest<{
    socialGraph: {feed: app.bsky.feed.defs.FeedViewPost[]; cursor?: string}
  }>(
    'SocialGraph',
    {method: 'app.bsky.feed.getFeed', input: {feed, limit: Math.min(100, Math.max(1, limit)), cursor}},
    undefined,
    signal,
  )
  return result.socialGraph
}

/** Consulta o feed do autor, incluindo as projeções de resposta e republicação. */
export async function getSocialAuthorFeed(
  actor: string,
  limit: number,
  cursor?: string,
  filter?: string,
) {
  const result = await socialRequest<{
    socialGraph: {feed: app.bsky.feed.defs.FeedViewPost[]; cursor?: string}
  }>('SocialGraph', {
    method: 'app.bsky.feed.getAuthorFeed',
    input: {actor, limit: Math.min(100, Math.max(1, limit)), cursor, filter},
  })
  return result.socialGraph
}

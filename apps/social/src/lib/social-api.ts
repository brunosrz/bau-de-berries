import {type SocialChatMutation, type SocialSessionQuery} from '@baudeberries/types/graphql'

import {getSocialFeed, searchSocial, socialPerson, socialRequest} from './baudeberries'
import {socialActorId, socialPostView} from './social-views'
import {getSocialProfileView} from './social-profile'

function jsonResponse(value: unknown) {
  return new Response(JSON.stringify(value), {headers: {'Content-Type': 'application/json'}})
}

// A interface mantém seus modelos. Todas as operações são enviadas ao GraphQL do Baú.
export async function socialApiFetch(path: `/${string}`, init: RequestInit) {
  const url = new URL(path, 'https://social.baudeberries.com')
  const nsid = url.pathname.slice('/xrpc/'.length)
  if (nsid === 'app.bsky.feed.getTimeline' || nsid === 'app.bsky.feed.getFeed') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    const feed = nsid === 'app.bsky.feed.getTimeline'
      ? accountSession.account ? 'following' : 'recent'
      : 'hot'
    const page = await getSocialFeed(
      Number(url.searchParams.get('limit')) || 10, url.searchParams.get('cursor') || undefined, feed,
    )
    return jsonResponse({
      feed: page.nodes.map(post => ({post: socialPostView(post)})),
      cursor: page.pageInfo.hasNextPage ? page.pageInfo.endCursor : undefined,
    })
  }
  if (nsid === 'app.bsky.feed.searchPostsV2' || nsid === 'app.bsky.feed.searchPosts') {
    const search = url.searchParams.get('query') || url.searchParams.get('q') || undefined
    const authors = url.searchParams.getAll('authors')
    const result = await socialRequest<import('@baudeberries/types/graphql').SocialFeedQuery>('SocialFeed', {
      first: Math.max(1, Math.min(10, Number(url.searchParams.get('limit')) || 10)),
      after: url.searchParams.get('cursor') || undefined,
      search,
      author: authors[0] ? socialActorId(authors[0]) : undefined,
    })
    return jsonResponse({
      posts: result.socialPosts.nodes.map(socialPostView),
      cursor: result.socialPosts.pageInfo.hasNextPage ? result.socialPosts.pageInfo.endCursor : undefined,
    })
  }
  if (nsid === 'app.bsky.actor.getProfile') {
    return jsonResponse(await getSocialProfileView(url.searchParams.get('actor') || ''))
  }
  if (nsid === 'app.bsky.actor.getProfiles') {
    const profiles = await Promise.allSettled(
      url.searchParams.getAll('actors').map(getSocialProfileView),
    )
    return jsonResponse({profiles: profiles.flatMap(p => p.status === 'fulfilled' ? [p.value] : [])})
  }
  if (nsid === 'com.atproto.identity.resolveHandle') {
    const profile = await getSocialProfileView(url.searchParams.get('handle') || '')
    return jsonResponse({did: profile.did})
  }
  if (nsid === 'app.bsky.actor.searchActors' || nsid === 'app.bsky.actor.searchActorsTypeahead') {
    const result = await searchSocial(url.searchParams.get('q') || '')
    const limit = Math.max(1, Math.min(100, Number(url.searchParams.get('limit')) || 25))
    return jsonResponse({actors: result.people.slice(0, limit).map(socialPerson)})
  }
  if (nsid === 'app.bsky.actor.getPreferences' || nsid === 'app.bsky.actor.putPreferences') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    let input: unknown
    if (nsid === 'app.bsky.actor.putPreferences') {
      if (typeof init.body !== 'string') throw new Error('SOCIAL_INVALID_PREFERENCES')
      input = JSON.parse(init.body).preferences
    }
    const result = await socialRequest<{socialPreferences: unknown}>(
      'SocialPreferences', {input}, accountSession.csrfToken,
    )
    return nsid === 'app.bsky.actor.getPreferences' ? jsonResponse({preferences: result.socialPreferences}) : jsonResponse({})
  }
  const preference = /^(app|chat)\.bsky\.notification\.(getPreferences|putPreferencesV2|putPreferences)$/.exec(nsid)
  if (preference) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) {
      throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    }
    let input: unknown
    if (preference[2] !== 'getPreferences') {
      if (typeof init.body !== 'string') throw new Error('SOCIAL_INVALID_PREFERENCES')
      input = JSON.parse(init.body)
    }
    const result = await socialRequest<{socialNotificationPreferences: unknown}>(
      'SocialNotificationPreferences', {scope: preference[1], input}, accountSession.csrfToken,
    )
    return jsonResponse({preferences: result.socialNotificationPreferences})
  }
  const match = /^\/xrpc\/chat\.bsky\.convo\.([A-Za-z]+)$/.exec(url.pathname)
  if (!match) throw new Error('SOCIAL_OPERATION_UNAVAILABLE')
  const input: Record<string, unknown> = {}
  if (init.method === 'POST') {
    if (typeof init.body !== 'string') throw new Error('SOCIAL_INVALID_CHAT_INPUT')
    Object.assign(input, JSON.parse(init.body))
  } else {
    for (const [key, value] of url.searchParams) {
      if (key === 'members') {
        const members = (input[key] ??= []) as string[]
        members.push(value)
      } else {
        input[key] = value
      }
    }
  }
  const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
  if (!accountSession.account || !accountSession.csrfToken) {
    throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
  }
  const result = await socialRequest<SocialChatMutation>(
    'SocialChat', {method: match[1], input}, accountSession.csrfToken,
  )
  return jsonResponse(result.socialChat)
}

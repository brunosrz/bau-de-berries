import {socialModerationServices} from './social-moderation'
import {type SocialChatMutation, type SocialSessionQuery} from '@baudeberries/types/graphql'

import {getSocialComments, getSocialFeed, getSocialPeople, getSocialPost, searchSocial, socialPerson, socialRequest, uploadSocialBlob} from './baudeberries'
import {socialActorId, socialPostId, socialPostView, socialTarget, socialThread} from './social-views'
import {selectSocialThread} from './social-thread-selection'
import {getSocialProfileView} from './social-profile'

function jsonResponse(value: unknown) {
  return new Response(JSON.stringify(value), {headers: {'Content-Type': 'application/json'}})
}

// A interface mantém seus modelos. Todas as operações são enviadas ao GraphQL do Baú.
export async function socialApiFetch(path: `/${string}`, init: RequestInit) {
  const url = new URL(path, 'https://social.baudeberries.com')
  const nsid = url.pathname.slice('/xrpc/'.length)
  if (nsid === 'app.bsky.unspecced.getAtmosphereApps' || nsid === 'app.bsky.unspecced.getAtmosphereExploreTab') {
    const input: Record<string, unknown> = Object.fromEntries(url.searchParams)
    if (url.searchParams.has('langs')) input.langs = url.searchParams.getAll('langs')
    const session = nsid.endsWith('getAtmosphereExploreTab')
      ? (await socialRequest<SocialSessionQuery>('SocialSession')).accountSession
      : undefined
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph', {method: nsid, input}, session?.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (nsid === 'app.bsky.unspecced.getAtmosphereRecordView' || nsid === 'app.bsky.unspecced.getAtmosphereRecordViews') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const input = typeof init.body === 'string' ? JSON.parse(init.body) : Object.fromEntries(url.searchParams)
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (nsid === 'app.bsky.unspecced.getAtmosphereTimelineV2') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: Object.fromEntries(url.searchParams)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^com\.atproto\.server\.(createAppPassword|listAppPasswords|revokeAppPassword)$/.test(nsid) || nsid === 'chat.bsky.actor.getStatus') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const input = typeof init.body === 'string' ? JSON.parse(init.body) : {}
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph', {method: nsid, input}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.notification\.(listActivitySubscriptions|putActivitySubscription|registerPush|unregisterPush)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const input = init.method === 'POST' && typeof init.body === 'string' ? JSON.parse(init.body) : Object.fromEntries(url.searchParams)
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph', {method: nsid, input}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (nsid === 'app.bsky.labeler.getServices') {
    return jsonResponse({views: socialModerationServices(url.searchParams.getAll('dids'))})
  }
  if (nsid === 'com.atproto.moderation.createReport') {
    if (typeof init.body !== 'string') throw new Error('SOCIAL_INVALID_REPORT')
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: JSON.parse(init.body)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.contact\.(getSyncStatus|getMatches|startPhoneVerification|verifyPhone|importContacts|dismissMatch|removeData)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const input = typeof init.body === 'string' ? JSON.parse(init.body) : Object.fromEntries(url.searchParams)
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph', {method: nsid, input}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (nsid === 'app.bsky.ageassurance.getConfig' || nsid === 'app.bsky.unspecced.getConfig') {
    return jsonResponse(nsid.includes('ageassurance') ? {regions: []} : {checkEmailConfirmed: true, liveNow: []})
  }
  if (nsid === 'app.bsky.ageassurance.getState' || nsid === 'app.bsky.unspecced.getAgeAssuranceState') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: Object.fromEntries(url.searchParams)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (nsid === 'com.atproto.repo.uploadBlob') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    return uploadSocialBlob(init, accountSession.csrfToken)
  }
  if (nsid === 'app.bsky.feed.sendInteractions') {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken || typeof init.body !== 'string') {
      throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    }
    await socialRequest('SocialGraph', {method: nsid, input: JSON.parse(init.body)}, accountSession.csrfToken)
    return jsonResponse({})
  }
  if (nsid === 'app.bsky.feed.getTimeline' || (nsid === 'app.bsky.feed.getFeed' && !url.searchParams.get('feed'))) {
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
  if (nsid === 'app.bsky.feed.getPosts') {
    const posts = await Promise.allSettled(url.searchParams.getAll('uris').slice(0, 25).map(async uri =>
      socialPostView(await getSocialPost(socialPostId(uri)))))
    return jsonResponse({posts: posts.flatMap(post => post.status === 'fulfilled' ? [post.value] : [])})
  }
  if (nsid === 'app.bsky.unspecced.getPostThreadV2' || nsid === 'app.bsky.unspecced.getPostThreadOtherV2') {
    const target = socialTarget(url.searchParams.get('anchor') || '')
    const [root, comments] = await Promise.all([
      getSocialPost(target.postId),
      getSocialComments(target.postId),
    ])
    const thread = socialThread(root, comments, target.parent)
    const below = Math.max(0, Math.min(100, Number(url.searchParams.get('below') ?? 10) || 0))
    const branching = Math.max(0, Math.min(100, Number(url.searchParams.get('branchingFactor') ?? 10) || 0))
    const above = url.searchParams.get('above') !== 'false'
    if (nsid.endsWith('OtherV2')) {
      return jsonResponse({thread: thread.filter(item => item.depth > 0)})
    }
    const selected = selectSocialThread(thread, {above, below, branching})
    return jsonResponse({thread: selected, hasOtherReplies: selected.length < thread.filter(item => above || item.depth >= 0).length})
  }
  if (nsid === 'app.bsky.actor.getProfile') {
    return jsonResponse(await getSocialProfileView(url.searchParams.get('actor') || '', true))
  }
  if (nsid === 'app.bsky.actor.getProfiles') {
    const profiles = await Promise.allSettled(
      url.searchParams.getAll('actors').map(actor => getSocialProfileView(actor)),
    )
    return jsonResponse({profiles: profiles.flatMap(p => p.status === 'fulfilled' ? [p.value] : [])})
  }
  if (nsid === 'com.atproto.identity.resolveHandle') {
    const profile = await getSocialProfileView(url.searchParams.get('handle') || '')
    return jsonResponse({did: profile.did})
  }
  if (nsid === 'app.bsky.graph.getFollowers' || nsid === 'app.bsky.graph.getFollows') {
    const followers = nsid.endsWith('getFollowers')
    const page = await getSocialPeople(
      url.searchParams.get('actor') || '', followers ? 'followers' : 'following',
      Math.max(1, Math.min(100, Number(url.searchParams.get('limit')) || 50)),
      url.searchParams.get('cursor') || undefined,
    )
    return jsonResponse({
      subject: page.subject, [followers ? 'followers' : 'follows']: page.people, cursor: page.cursor,
    })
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
  if (/^app\.bsky\.(draft\.(getDrafts|createDraft|updateDraft|deleteDraft)|bookmark\.(getBookmarks|createBookmark|deleteBookmark))$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const input = init.method === 'POST' && typeof init.body === 'string' ? JSON.parse(init.body) : Object.fromEntries(url.searchParams)
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph', {method: nsid, input}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.graph\.(muteActorList|unmuteActorList|muteThread|unmuteThread)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account || !accountSession.csrfToken || typeof init.body !== 'string') throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    await socialRequest('SocialGraph', {method: nsid, input: JSON.parse(init.body)}, accountSession.csrfToken)
    return jsonResponse({})
  }
  if (/^app\.bsky\.feed\.(getQuotes|getActorLikes|getPostVersions|getListFeed)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: Object.fromEntries(url.searchParams)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.graph\.(getKnownFollowers|getSuggestedFollowsByActor)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account) throw new Error('SOCIAL_AUTHENTICATION_REQUIRED')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: Object.fromEntries(url.searchParams)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.unspecced\.(getSuggestedStarterPacks|getOnboardingSuggestedStarterPacks)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: Object.fromEntries(url.searchParams)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.(feed\.(getFeed|getFeedGenerator|getFeedGenerators|getActorFeeds)|unspecced\.(getSuggestedFeeds|getPopularFeedGenerators|getTrends|getTrendingTopics))$/.test(nsid)) {
    const params: Record<string, string | string[]> = {}
    for (const [key, value] of url.searchParams) {
      const previous = params[key]
      params[key] = previous === undefined ? value : Array.isArray(previous) ? [...previous, value] : [previous, value]
    }
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: params}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^app\.bsky\.(unspecced\.getSuggested(Users|OnboardingUsers|UsersForDiscover|UsersForExplore|UsersForSeeMore)|actor\.getSuggestions)$/.test(nsid)) {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method: nsid, input: Object.fromEntries(url.searchParams)}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  if (/^com\.atproto\.repo\.(getRecord|listRecords|createRecord|putRecord|deleteRecord|applyWrites)$/.test(nsid)) {
    const method = nsid.split('.').at(-1)!
    const params: Record<string, unknown> = init.method === 'POST' && typeof init.body === 'string'
      ? JSON.parse(init.body) : Object.fromEntries(url.searchParams)
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    try {
      const result = await socialRequest<{socialRepository: unknown}>('SocialRepository',
        {method, input: params}, accountSession.csrfToken)
      return jsonResponse(result.socialRepository)
    } catch (error) {
      if (error instanceof Error && error.message === 'NOT_FOUND') {
        return new Response(JSON.stringify({error: 'RecordNotFound', message: 'Record not found'}), {
          status: 400, headers: {'Content-Type': 'application/json'},
        })
      }
      throw error
    }
  }
  if (/^app\.bsky\.graph\.(getList|getLists|getActorStarterPacks|getStarterPack|getStarterPacks|searchStarterPacksV2|searchStarterPacks|getListsWithMembership|getStarterPacksWithMembership|getListMutes|getListBlocks|getMutes|getBlocks)$/.test(nsid)) {
    const method = nsid.split('.').at(-1)!
    const params: Record<string, string | string[]> = {}
    for (const [key, value] of url.searchParams) {
      const previous = params[key]
      params[key] = previous === undefined ? value : Array.isArray(previous) ? [...previous, value] : [previous, value]
    }
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    const result = await socialRequest<{socialGraph: unknown}>('SocialGraph',
      {method, input: params}, accountSession.csrfToken)
    return jsonResponse(result.socialGraph)
  }
  const match = /^\/xrpc\/chat\.bsky\.(?:convo|group)\.([A-Za-z]+)$/.exec(url.pathname)
  if (!match) throw new Error('SOCIAL_OPERATION_UNAVAILABLE')
  const input: Record<string, unknown> = {}
  if (init.method === 'POST') {
    if (typeof init.body !== 'string') throw new Error('SOCIAL_INVALID_CHAT_INPUT')
    Object.assign(input, JSON.parse(init.body))
  } else {
    for (const [key, value] of url.searchParams) {
      if (key === 'members' || key === 'codes') {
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

import {RichText} from '@bsky/sdk/richtext'
import type {SocialPostFieldsFragment} from '@baudeberries/types/graphql'

import type {app} from '#/lexicons'
import {youtubeVideoId} from './social-youtube'

// Identificadores locais usados apenas para navegação e caches da interface.
// Nenhuma operação é enviada ao protocolo AT.
const ACTOR_PREFIX = 'did:web:social.baudeberries.com:accounts:'
const LEGACY_PREFIX = 'did:web:social.baudeberries.com:legacy:'
const POST_COLLECTION = '/app.bsky.feed.post/'

export function socialActorDid(id: string) {
  return (ACTOR_PREFIX + id) as app.bsky.actor.defs.ProfileView['did']
}

export function socialActorId(did: string) {
  return did.startsWith(ACTOR_PREFIX) ? did.slice(ACTOR_PREFIX.length) : did
}

export function socialPostId(uri: string) {
  const index = uri.lastIndexOf(POST_COLLECTION)
  if (index < 0 || !/^at:\/\/(?:did:web:social\.baudeberries\.com:[^/]+|[a-zA-Z0-9.-]+)\/app\.bsky\.feed\.post\//.test(uri)) {
    throw new Error('SOCIAL_INVALID_POST_URI')
  }
  const id = uri.slice(index + POST_COLLECTION.length)
  if (!id || /[/?#]/.test(id)) throw new Error('SOCIAL_INVALID_POST_URI')
  return id
}

// Datas do D1 são UTC e podem vir no formato SQL. A interface valida RFC 3339.
export function socialDateTime(value: string) {
  const normalized = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/.test(value)
    ? value.replace(' ', 'T') + 'Z' : value
  const date = new Date(normalized)
  if (Number.isNaN(date.getTime())) throw new Error('SOCIAL_INVALID_DATE')
  return date.toISOString()
}

// Converte anexos Markdown gravados pelo Baú para os componentes de mídia da interface.
export function socialTextMedia(markdown: string) {
  const images: {alt: string; thumb: string; fullsize: string}[] = []
  let localVideo: {alt: string; playlist: string} | undefined
  const captions: {lang: string; url: string}[] = []
  const withoutCaptions = markdown.replace(/\[caption:([a-zA-Z0-9-]{2,35})\]\((https?:\/\/[^\s)]+\/social\/media\/[0-9a-f-]{36})\)/gi, (match, lang: string, url: string) => {
    const api = (process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com').replace(/\/$/, '')
    if (!url.startsWith(api + '/social/media/') || captions.length >= 10) return match
    captions.push({lang, url})
    return ''
  })
  const withoutVideo = withoutCaptions.replace(/\[video:([^\]]*)\]\((https?:\/\/[^\s)]+\/social\/media\/[0-9a-f-]{36})\)/gi, (match, alt: string, url: string) => {
    if (localVideo) return match
    const api = (process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com').replace(/\/$/, '')
    if (!url.startsWith(api + '/social/media/')) return match
    localVideo = {alt, playlist: url}
    return ''
  })
  const text = withoutVideo.replace(/!\[([^\]]*)\]\((https?:\/\/[^\s)]+)\)/gi, (match, alt: string, url: string) => {
    if (images.length >= 4) return match
    images.push({alt, thumb: url, fullsize: url})
    return ''
  }).replace(/\n{3,}/g, '\n\n').trim()
  const video = text.match(/https?:\/\/[^\s<>]+/g)?.find(url => youtubeVideoId(url))
  return {
    text,
    embed: localVideo
      ? {$type: 'app.bsky.embed.video#view' as const, cid: localVideo.playlist, playlist: localVideo.playlist, alt: localVideo.alt, captions}
      : images.length
      ? {$type: 'app.bsky.embed.images#view' as const, images}
      : video ? {$type: 'app.bsky.embed.external#view' as const,
          external: {uri: video, title: 'YouTube', description: ''}} : undefined,
  }
}

function socialQuote(post: Pick<SocialPostFieldsFragment, 'quotePostId' | 'quotePostTitle' | 'quotePostBodyMarkdown' | 'quotePostAuthorAccountId' | 'quotePostAuthorDisplayName' | 'quotePostAuthorAvatarUrl'>, date: string) {
  const quoteDid = post.quotePostAuthorAccountId ? socialActorDid(post.quotePostAuthorAccountId) : undefined
  const quote = post.quotePostId && post.quotePostTitle && quoteDid ? {
    $type: 'app.bsky.embed.record#view' as const,
    record: {
      $type: 'app.bsky.embed.record#viewRecord' as const,
      uri: `at://${quoteDid}${POST_COLLECTION}${post.quotePostId}`,
      cid: post.quotePostId,
      author: {did: quoteDid, handle: `member-${post.quotePostAuthorAccountId}.social.baudeberries.com`,
        displayName: post.quotePostAuthorDisplayName ?? undefined, avatar: post.quotePostAuthorAvatarUrl ?? undefined},
      value: {$type: 'app.bsky.feed.post', text: [post.quotePostTitle, post.quotePostBodyMarkdown].filter(Boolean).join('\n\n'),
        createdAt: socialDateTime(date)},
      indexedAt: socialDateTime(date),
    },
  } : undefined
  return quote
}

// Links e hashtags são reconstruídos a partir do texto armazenado no Baú.
// Menções sem identificador resolvido permanecem texto simples.
export function socialFacets(text: string) {
  const richText = new RichText({text})
  richText.detectFacetsWithoutResolution()
  return richText.facets?.filter(facet =>
    facet.features.every(feature => !feature.$type.endsWith('#mention')),
  )
}

export function socialPostView(post: SocialPostFieldsFragment): app.bsky.feed.defs.PostView {
  const did = post.authorAccountId
    ? socialActorDid(post.authorAccountId)
    : (LEGACY_PREFIX + post.id)
  const uri = `at://${did}${POST_COLLECTION}${post.id}`
  const media = socialTextMedia(post.quotePostId && !post.bodyMarkdown.trim()
    ? ''
    : post.bodyMarkdown.startsWith(post.title + '\n') || post.bodyMarkdown === post.title
    ? post.bodyMarkdown
    : [post.title, post.bodyMarkdown].filter(Boolean).join('\n\n'))
  const quote = socialQuote(post, post.publishedAt)
  const embed = quote
    ? media.embed ? {$type: 'app.bsky.embed.recordWithMedia#view', record: quote, media: media.embed} : quote
    : media.embed
  return {
    uri,
    embed,
    // A interface usa este valor como chave de cache, sem validação de conteúdo AT.
    cid: post.id,
    author: {
      did,
      handle: post.authorHandle ?? `legacy-${post.id}.social.baudeberries.com`,
      displayName: post.authorDisplayName,
      avatar: post.authorAvatarUrl ?? undefined,
    },
    record: {
      $type: 'app.bsky.feed.post',
      text: media.text,
      facets: socialFacets(media.text),
      createdAt: socialDateTime(post.publishedAt),
    },
    indexedAt: socialDateTime(post.publishedAt),
    likeCount: post.reactionCount,
    replyCount: post.replyCount,
    repostCount: post.repostCount,
    viewer: {
      like: post.viewerReaction ? uri : undefined,
      repost: post.viewerHasReposted ? uri : undefined,
      bookmarked: post.viewerHasBookmarked,
    },
  } as unknown as app.bsky.feed.defs.PostView
}

export function socialTarget(uri: string) {
  const key = socialPostId(uri)
  if (!key.startsWith('c_')) return {postId: key, parent: undefined}
  const [, postId, parent] = key.split('_')
  if (!postId || !parent) throw new Error('SOCIAL_INVALID_COMMENT_URI')
  return {postId, parent}
}

export function socialCommentView(
  comment: import('@baudeberries/types/graphql').SocialCommentsQuery['socialComments'][number],
  rootUri: string,
  parentUri = rootUri,
): app.bsky.feed.defs.PostView {
  const did = socialActorDid(comment.authorAccountId)
  const uri = `at://${did}${POST_COLLECTION}c_${comment.postId}_${comment.id}`
  const media = socialTextMedia(comment.bodyMarkdown)
  const quote = socialQuote(comment, comment.createdAt)
  const embed = quote ? media.embed ? {$type: 'app.bsky.embed.recordWithMedia#view', record: quote, media: media.embed} : quote : media.embed
  return {
    embed,
    uri,
    cid: comment.id,
    author: {did, handle: comment.authorHandle, displayName: comment.authorDisplayName, avatar: comment.authorAvatarUrl ?? undefined},
    record: {
      $type: 'app.bsky.feed.post',
      text: media.text,
      facets: socialFacets(media.text),
      createdAt: socialDateTime(comment.createdAt),
      reply: {
        root: {uri: rootUri, cid: comment.postId},
        parent: {uri: parentUri, cid: comment.parentCommentId ?? comment.postId},
      },
    },
    indexedAt: socialDateTime(comment.createdAt),
  } as unknown as app.bsky.feed.defs.PostView
}

export function socialThread(
  root: SocialPostFieldsFragment,
  comments: import('@baudeberries/types/graphql').SocialCommentsQuery['socialComments'],
  target: string | undefined,
) {
  const rootPost = socialPostView(root)
  const byId = new Map(comments.map(comment => [comment.id, comment]))
  const uriFor = (id: string) => {
    const comment = byId.get(id)
    if (!comment) return rootPost.uri
    return `at://${socialActorDid(comment.authorAccountId)}${POST_COLLECTION}c_${root.id}_${id}`
  }
  const ancestors: string[] = []
  const seen = new Set<string>()
  let current = target
  while (current) {
    if (seen.has(current) || !byId.has(current)) throw new Error('SOCIAL_COMMENT_NOT_FOUND')
    seen.add(current)
    ancestors.unshift(current)
    current = byId.get(current)?.parentCommentId ?? undefined
  }
  const makeItem = (id: string, depth: number) => {
    const comment = byId.get(id)!
    const post = socialCommentView(comment, rootPost.uri, comment.parentCommentId ? uriFor(comment.parentCommentId) : rootPost.uri)
    return {uri: post.uri, depth, value: {
      $type: 'app.bsky.unspecced.defs#threadItemPost', post,
      moreParents: false, moreReplies: 0, opThread: false,
      hiddenByThreadgate: false, mutedByViewer: false,
    }}
  }
  const thread = [{uri: rootPost.uri, depth: -ancestors.length, value: {
    $type: 'app.bsky.unspecced.defs#threadItemPost', post: rootPost,
    moreParents: false, moreReplies: 0, opThread: false,
    hiddenByThreadgate: false, mutedByViewer: false,
  }}]
  ancestors.forEach((id, index) => thread.push(makeItem(id, index + 1 - ancestors.length)))
  const visited = new Set(ancestors)
  const append = (parent: string | undefined, depth: number) => {
    for (const comment of comments) {
      if ((comment.parentCommentId ?? undefined) !== parent || visited.has(comment.id)) continue
      visited.add(comment.id)
      thread.push(makeItem(comment.id, depth))
      append(comment.id, depth + 1)
    }
  }
  append(target, 1)
  return thread
}

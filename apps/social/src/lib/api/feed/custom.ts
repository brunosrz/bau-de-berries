import {type Client, type XrpcRequestParams} from '@atproto/lex'

import {getSocialFeed, getSocialGeneratedFeed} from '#/lib/baudeberries'
import {DISCOVER_FEED_URI} from '#/lib/constants'
import {socialPostView} from '#/lib/social-views'
import {app} from '#/lexicons'
import {type FeedAPI, type FeedAPIResponse} from './types'

type GetCustomFeedParams = XrpcRequestParams<typeof app.bsky.feed.getFeed.main>

// A interface mantém seus descritores de feed. A seleção de posts vem da API do Baú.
export class CustomFeedAPI implements FeedAPI {
  private readonly feedUri: string

  constructor(options: {
    client: Client
    feedParams: GetCustomFeedParams
    userInterests?: string
  }) {
    this.feedUri = options.feedParams.feed
  }

  async peekLatest(): Promise<app.bsky.feed.defs.FeedViewPost> {
    if (this.feedUri && this.feedUri !== DISCOVER_FEED_URI) {
      const page = await getSocialGeneratedFeed(this.feedUri, 1)
      if (!page.feed[0]) throw new Error('SOCIAL_FEED_EMPTY')
      return page.feed[0]
    }
    const page = await getSocialFeed(1, undefined, 'hot')
    if (!page.nodes[0]) throw new Error('SOCIAL_FEED_EMPTY')
    return {post: socialPostView(page.nodes[0])}
  }

  async fetch({cursor, limit, signal}: {
    cursor: string | undefined
    limit: number
    signal?: AbortSignal
  }): Promise<FeedAPIResponse> {
    if (this.feedUri && this.feedUri !== DISCOVER_FEED_URI) return getSocialGeneratedFeed(this.feedUri, limit, cursor, signal)
    const page = await getSocialFeed(limit, cursor, 'hot')
    return {
      cursor: page.pageInfo.hasNextPage ? page.pageInfo.endCursor ?? undefined : undefined,
      feed: page.nodes.map(post => ({post: socialPostView(post)})),
    }
  }
}

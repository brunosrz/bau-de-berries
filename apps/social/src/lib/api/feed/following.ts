import {type Client} from '@atproto/lex'

import {getSocialFeed} from '#/lib/baudeberries'
import {socialPostView} from '#/lib/social-views'
import {type app} from '#/lexicons'
import {type FeedAPI, type FeedAPIResponse} from './types'

export class FollowingFeedAPI implements FeedAPI {
  constructor(private options: {client: Client}) {}

  async peekLatest(): Promise<app.bsky.feed.defs.FeedViewPost> {
    const page = await getSocialFeed(1, undefined, this.options.client.did ? 'following' : 'recent')
    if (!page.nodes[0]) throw new Error('SOCIAL_FEED_EMPTY')
    return {post: socialPostView(page.nodes[0])}
  }

  async fetch({cursor, limit}: {cursor: string | undefined; limit: number}): Promise<FeedAPIResponse> {
    const page = await getSocialFeed(limit, cursor, this.options.client.did ? 'following' : 'recent')
    return {
      cursor: page.pageInfo.hasNextPage ? page.pageInfo.endCursor ?? undefined : undefined,
      feed: page.nodes.map(post => ({post: socialPostView(post)})),
    }
  }
}

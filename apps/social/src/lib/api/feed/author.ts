import {type Client, type XrpcRequestParams} from '@atproto/lex'

import {app} from '#/lexicons'
import {getSocialAuthorFeed, getSocialPost} from '#/lib/baudeberries'
import {getSocialProfileView} from '#/lib/social-profile'
import {socialActorId, socialPostId, socialPostView} from '#/lib/social-views'
import * as bsky from '#/types/bsky'
import {type FeedAPI, type FeedAPIResponse} from './types'

type GetAuthorFeedParams = XrpcRequestParams<
  typeof app.bsky.feed.getAuthorFeed.main
>

export class AuthorFeedAPI implements FeedAPI {
  client: Client
  _params: GetAuthorFeedParams

  constructor({
    client,
    feedParams,
  }: {
    client: Client
    feedParams: GetAuthorFeedParams
  }) {
    this.client = client
    this._params = feedParams
  }

  get params() {
    const params = {...this._params}
    params.includePins = params.filter === 'posts_and_author_threads'
    return params
  }

  async peekLatest(): Promise<app.bsky.feed.defs.FeedViewPost> {
    const page = await getSocialAuthorFeed(socialActorId(this.params.actor), 1, undefined, this.params.filter)
    if (!page.feed[0]) throw new Error('SOCIAL_FEED_EMPTY')
    return page.feed[0]
  }

  async fetch({
    cursor,
    limit,
  }: {
    cursor: string | undefined
    limit: number
  }): Promise<FeedAPIResponse> {
    /*
     * A failed request rejects rather than resolving, so the error propagates
     * to the query and drives the feed error UI (blocked actor, rate limit).
     * The agent behaved the same way - its `success` flag was only ever true -
     * so the empty-page branch this replaces was unreachable.
     */
    const page = await getSocialAuthorFeed(socialActorId(this.params.actor), limit, cursor, this.params.filter)
    const feed = this._filter(page.feed)
    if (!cursor && this.params.includePins) {
      const profile = await getSocialProfileView(this.params.actor, true)
      const pinned = profile.pinnedPost?.uri
      if (pinned) {
        const source = await getSocialPost(socialPostId(pinned)).catch(error => {
          if (error instanceof Error && error.message === 'SOCIAL_POST_NOT_FOUND') return undefined
          throw error
        })
        if (source) {
          const post = socialPostView(source)
          return {
            cursor: page.cursor,
            feed: [
              {post, reason: {$type: 'app.bsky.feed.defs#reasonPin'}},
              ...feed.filter(item => item.post.uri !== pinned),
            ],
          }
        }
      }
    }
    return {
      cursor: page.cursor,
      feed,
    }
  }

  _filter(feed: app.bsky.feed.defs.FeedViewPost[]) {
    if (this.params.filter === 'posts_and_author_threads') {
      return feed.filter(post => {
        const isReply = post.reply
        const isRepost = bsky.isType(
          app.bsky.feed.defs.reasonRepost,
          post.reason,
        )
        const isPin = bsky.isType(app.bsky.feed.defs.reasonPin, post.reason)
        if (!isReply) return true
        if (isRepost || isPin) return true
        return isReply && isAuthorReplyChain(this.params.actor, post, feed)
      })
    }

    return feed
  }
}

function isAuthorReplyChain(
  actor: string,
  post: app.bsky.feed.defs.FeedViewPost,
  posts: app.bsky.feed.defs.FeedViewPost[],
): boolean {
  // current post is by a different user (shouldn't happen)
  if (post.post.author.did !== actor) return false

  const replyParent = post.reply?.parent

  if (bsky.isType(app.bsky.feed.defs.postView, replyParent)) {
    // reply parent is by a different user
    if (replyParent.author.did !== actor) return false

    // A top-level post that matches the parent of the current post.
    const parentPost = posts.find(p => p.post.uri === replyParent.uri)

    /*
     * Either we haven't fetched the parent at the top level, or the only
     * record we have is on feedItem.reply.parent, which we've already checked
     * above.
     */
    if (!parentPost) return true

    // Walk up to parent
    return isAuthorReplyChain(actor, parentPost, posts)
  }

  // Just default to showing it
  return true
}

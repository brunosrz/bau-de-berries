import {getSocialComments, getSocialNotifications, getSocialPost} from '#/lib/baudeberries'
import {socialActorDid, socialCommentView, socialPostView} from '#/lib/social-views'
import type {GroupedNotificationsFeed, NotificationView} from '#/state/queries/notifications/grouped/types'
import type {app} from '#/lexicons'

export async function loadSocialNotificationPage(feed: GroupedNotificationsFeed, after?: string) {
  const page = await getSocialNotifications(after, feed)
  const posts = new Map<string, ReturnType<typeof getSocialPost>>()
  const comments = new Map<string, ReturnType<typeof getSocialComments>>()
  const notifications = await Promise.all(page.nodes.map(async (node): Promise<NotificationView | undefined> => {
    if (!node.actor) return
    if (feed === 'activity' && node.kind !== 'subscribed-post') return
    if (feed !== 'activity' && node.kind === 'subscribed-post' && feed !== 'all') return
    if (feed === 'people-i-follow' && !node.actor.followedByViewer) return
    if (feed === 'followers' && node.kind !== 'follow') return
    if (feed === 'conversations' && !['comment', 'mention'].includes(node.kind)) return
    const actor: app.bsky.actor.defs.ProfileViewBasic = {
      did: socialActorDid(node.actor.id),
      handle: node.actor.handle as app.bsky.actor.defs.ProfileViewBasic['handle'],
      displayName: node.actor.displayName,
      avatar: node.actor.avatarUrl ? node.actor.avatarUrl as NonNullable<app.bsky.actor.defs.ProfileViewBasic['avatar']> : undefined,
      viewer: {following: node.actor.followedByViewer ? node.actor.id as NonNullable<NonNullable<app.bsky.actor.defs.ProfileViewBasic['viewer']>['following']> : undefined},
    }
    const base = {id: node.id, isRead: !!node.readAt, indexedAt: node.createdAt, count: 1}
    if (node.kind === 'follow') return {...base, type: 'follow', actors: [actor], actorDids: [actor.did]}
    if (!node.postId) return
    try {
      let postRequest = posts.get(node.postId)
      if (!postRequest) {
        postRequest = getSocialPost(node.postId)
        posts.set(node.postId, postRequest)
      }
      const post = socialPostView(await postRequest)
      if (node.kind === 'subscribed-post') return {...base, type: 'subscribedPost', items: [{actor, post}], postUris: [post.uri]}
      if (node.kind === 'reaction' || node.kind === 'repost') {
        return {...base, type: node.kind === 'reaction' ? 'like' : 'repost', post, actors: [actor], actorDids: [actor.did]}
      }
      if (['comment', 'mention'].includes(node.kind) && node.commentId) {
        let commentRequest = comments.get(node.postId)
        if (!commentRequest) {
          commentRequest = getSocialComments(node.postId)
          comments.set(node.postId, commentRequest)
        }
        const comment = (await commentRequest).find(item => item.id === node.commentId)
        if (!comment) return
        const reply = socialCommentView(comment, post.uri)
        const parent = {type: 'post' as const, post}
        return node.kind === 'mention'
          ? {...base, type: 'mention', post: reply, parent}
          : {...base, type: 'reply', post: reply, parent}
      }
    } catch {
      // O conteúdo pode ter sido removido depois da notificação.
    }
  }))
  return {
    notifications: notifications.filter((item): item is NotificationView => !!item),
    cursor: page.pageInfo.hasNextPage ? page.pageInfo.endCursor ?? undefined : undefined,
    newestAt: page.nodes[0] ? Date.parse(page.nodes[0].createdAt) : undefined,
  }
}

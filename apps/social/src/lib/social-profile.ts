import {type AtUriString} from '@atproto/syntax'

import type {app} from '#/lexicons'
import {getSocialProfile, socialRequest} from './baudeberries'
import {socialActorDid, socialActorId} from './social-views'

export async function getSocialProfileView(
  actor: string,
): Promise<app.bsky.actor.defs.ProfileViewDetailed> {
  const [page, declarations] = await Promise.all([
    getSocialProfile(socialActorId(actor)),
    socialRequest<{socialGraph: {chat: {allowIncoming?: 'all' | 'none' | 'following'; allowGroupInvites?: 'all' | 'none' | 'following'}; notifications: {allowSubscriptions?: 'followers' | 'mutuals' | 'none'}}}>(
      'SocialGraph', {method: 'getActorDeclarations', input: {actor: socialActorId(actor)}},
    ),
  ])
  const {profile} = page
  const {chat, notifications} = declarations.socialGraph
  const did = socialActorDid(profile.id)
  return {
    did,
    handle: profile.handle as app.bsky.actor.defs.ProfileViewDetailed['handle'],
    displayName: profile.displayName,
    description: profile.bio,
    banner: profile.bannerUrl as app.bsky.actor.defs.ProfileViewDetailed['banner'],
    pronouns: profile.pronouns || undefined,
    links: profile.links.map((link, index) => ({
      ...link,
      uri: `at://${did}/app.bsky.actor.link/${index}` as AtUriString,
      cid: `local-${index}`,
    })) as app.bsky.actor.defs.ProfileViewDetailed['links'],
    avatar: profile.avatarUrl ? profile.avatarUrl as NonNullable<app.bsky.actor.defs.ProfileViewDetailed['avatar']> : undefined,
    website: profile.websiteUrl ? profile.websiteUrl as NonNullable<app.bsky.actor.defs.ProfileViewDetailed['website']> : undefined,
    associated: {
      chat: chat.allowIncoming ? {allowIncoming: chat.allowIncoming, allowGroupInvites: chat.allowGroupInvites} : undefined,
      activitySubscription: notifications.allowSubscriptions ? {allowSubscriptions: notifications.allowSubscriptions} : undefined,
    },
    postsCount: profile.postCount,
    followersCount: profile.followerCount,
    followsCount: profile.followingCount,
    viewer: {
      following: profile.followedByViewer ? did as AtUriString : undefined,
      muted: profile.mutedByViewer,
      blocking: profile.blockedByViewer ? did as AtUriString : undefined,
      blockedBy: profile.blockedByTarget,
    },
  }
}

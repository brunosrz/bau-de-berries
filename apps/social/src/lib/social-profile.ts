import {type AtUriString} from '@atproto/syntax'

import type {app} from '#/lexicons'
import {getSocialProfile, socialRequest} from './baudeberries'
import {socialActorDid, socialActorId} from './social-views'

export async function getSocialProfileView(
  actor: string,
  includePinned = false,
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
  // A fixação é guardada no registro de perfil do próprio usuário.
  const record = includePinned ? await socialRequest<{
    socialRepository: {uri: string; value: {pinnedPost?: {uri: string; cid: string}}}
  }>('SocialRepository', {
    method: 'getRecord',
    input: {repo: did, collection: 'app.bsky.actor.profile', rkey: 'self'},
  }).catch(error => {
    if (error instanceof Error && error.message === 'NOT_FOUND') return undefined
    throw error
  }) : undefined
  const pinned = record?.socialRepository.value.pinnedPost
  const recordOwner = record?.socialRepository.uri.split('/')[2]
  const pinnedPost = pinned && {
    ...pinned,
    uri: recordOwner && pinned.uri.startsWith(`at://${recordOwner}/`)
      ? pinned.uri.replace(`at://${recordOwner}/`, `at://${did}/`)
      : pinned.uri,
  }
  return {
    did,
    handle: profile.handle as app.bsky.actor.defs.ProfileViewDetailed['handle'],
    displayName: profile.displayName,
    pinnedPost: pinnedPost as app.bsky.actor.defs.ProfileViewDetailed['pinnedPost'],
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

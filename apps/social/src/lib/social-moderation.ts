// Identidade da moderação local usada pelos componentes da interface.
export const SOCIAL_MODERATION_DID = 'did:web:social.baudeberries.com:moderation' as const

export function socialModerationServices(dids: string[]) {
  return dids.includes(SOCIAL_MODERATION_DID) ? [{
    $type: 'app.bsky.labeler.defs#labelerViewDetailed',
    uri: 'at://did:web:social.baudeberries.com:moderation/app.bsky.labeler.service/self',
    cid: 'baudeberries-moderation',
    creator: {
      did: SOCIAL_MODERATION_DID,
      handle: 'social.baudeberries.com',
      displayName: 'Baú de Berries',
    },
    policies: {labelValues: []},
    indexedAt: '2026-01-01T00:00:00.000Z',
  }] : []
}

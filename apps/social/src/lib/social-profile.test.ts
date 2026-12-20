import {getSocialProfile, socialRequest} from './baudeberries'
import {getSocialProfileView} from './social-profile'

jest.mock('./baudeberries', () => ({
  getSocialProfile: jest.fn(),
  socialRequest: jest.fn(),
}))

beforeEach(() => {
  jest.resetAllMocks()
  jest.mocked(getSocialProfile).mockResolvedValue({
    profile: {
      id: 'alice', handle: 'alice.social.baudeberries.com', displayName: 'Alice',
      bio: '', links: [], postCount: 1, followerCount: 0, followingCount: 0,
    },
  } as never)
  jest.mocked(socialRequest).mockResolvedValue({socialGraph: {chat: {}, notifications: {}}})
})

it('consulta a fixação apenas no perfil detalhado', async () => {
  const view = await getSocialProfileView('alice')
  expect(view.pinnedPost).toBeUndefined()
  expect(socialRequest).toHaveBeenCalledTimes(1)
})

it('restitui a publicação fixada do registro', async () => {
  jest.mocked(socialRequest).mockImplementation(async (_operation, variables) => {
    if (variables?.method === 'getRecord') return {
      socialRepository: {
        uri: 'at://did:example:alice/app.bsky.actor.profile/self',
        value: {pinnedPost: {uri: 'at://did:example:alice/app.bsky.feed.post/one', cid: 'cid'}},
      },
    } as never
    return {socialGraph: {chat: {}, notifications: {}}} as never
  })
  const view = await getSocialProfileView('alice', true)
  expect(view.pinnedPost?.uri).toBe(
    'at://did:web:social.baudeberries.com:accounts:alice/app.bsky.feed.post/one',
  )
})

it('aceita perfil sem registro de fixação', async () => {
  jest.mocked(socialRequest).mockImplementation(async (_operation, variables) => {
    if (variables?.method === 'getRecord') throw new Error('NOT_FOUND')
    return {socialGraph: {chat: {}, notifications: {}}} as never
  })
  expect((await getSocialProfileView('alice', true)).pinnedPost).toBeUndefined()
})

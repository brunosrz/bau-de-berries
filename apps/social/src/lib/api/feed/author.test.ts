import {type Client} from '@atproto/lex'

import {getSocialAuthorFeed, getSocialPost} from '#/lib/baudeberries'
import {getSocialProfileView} from '#/lib/social-profile'
import {socialPostId, socialPostView} from '#/lib/social-views'
import {AuthorFeedAPI} from './author'

jest.mock('#/lib/baudeberries', () => ({
  getSocialAuthorFeed: jest.fn(),
  getSocialPost: jest.fn(),
}))
jest.mock('#/lib/social-profile', () => ({getSocialProfileView: jest.fn()}))
jest.mock('#/lib/social-views', () => ({
  socialActorId: (id: string) => id,
  socialPostId: jest.fn(),
  socialPostView: jest.fn(),
}))

const uri = 'at://did:example:alice/app.bsky.feed.post/one'
const other = 'at://did:example:alice/app.bsky.feed.post/two'
const create = () => new AuthorFeedAPI({
  client: {} as Client,
  feedParams: {actor: 'did:example:alice', filter: 'posts_and_author_threads'},
})

beforeEach(() => {
  jest.resetAllMocks()
  jest.mocked(getSocialAuthorFeed).mockResolvedValue({
    feed: [{post: {uri}}, {post: {uri: other}}],
    cursor: 'next',
  } as never)
  jest.mocked(getSocialProfileView).mockResolvedValue({pinnedPost: {uri}} as never)
  jest.mocked(socialPostId).mockReturnValue('one')
  jest.mocked(getSocialPost).mockResolvedValue({} as never)
  jest.mocked(socialPostView).mockReturnValue({uri} as never)
})

it('fixa a publicação no início sem duplicá-la', async () => {
  const page = await create().fetch({cursor: undefined, limit: 20})
  expect(page).toEqual({
    cursor: 'next',
    feed: [
      {post: {uri}, reason: {$type: 'app.bsky.feed.defs#reasonPin'}},
      {post: {uri: other}},
    ],
  })
  expect(getSocialPost).toHaveBeenCalledWith('one')
})

it('não repete a fixação nas páginas seguintes', async () => {
  await create().fetch({cursor: 'next', limit: 20})
  expect(getSocialProfileView).not.toHaveBeenCalled()
  expect(getSocialAuthorFeed).toHaveBeenCalledWith(
    'did:example:alice', 20, 'next', 'posts_and_author_threads',
  )
})

it('mantém o feed disponível quando a publicação fixada foi excluída', async () => {
  jest.mocked(getSocialPost).mockRejectedValue(new Error('SOCIAL_POST_NOT_FOUND'))
  const page = await create().fetch({cursor: undefined, limit: 20})
  expect(page.feed).toEqual([{post: {uri}}, {post: {uri: other}}])
})

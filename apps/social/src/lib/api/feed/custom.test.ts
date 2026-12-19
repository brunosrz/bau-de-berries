import {type Client} from '@atproto/lex'

import {getSocialFeed, getSocialGeneratedFeed} from '#/lib/baudeberries'
import {DISCOVER_FEED_URI} from '#/lib/constants'
import {CustomFeedAPI} from './custom'

jest.mock('#/lib/baudeberries', () => ({
  getSocialFeed: jest.fn(),
  getSocialGeneratedFeed: jest.fn(),
}))

const feedUri = 'at://did:example:alice/app.bsky.feed.generator/test'
const create = (feed?: string) => new CustomFeedAPI({
  client: {} as Client,
  feedParams: {feed: feed ?? ''},
})

beforeEach(() => jest.resetAllMocks())

it('consulta o gerador escolhido e preserva cursor e cancelamento', async () => {
  const feed = [{post: {uri: 'post'}}] as never
  jest.mocked(getSocialGeneratedFeed).mockResolvedValue({feed, cursor: 'next'})
  const signal = new AbortController().signal
  await expect(create(feedUri).fetch({cursor: 'previous', limit: 20, signal}))
    .resolves.toEqual({feed, cursor: 'next'})
  expect(getSocialGeneratedFeed).toHaveBeenCalledWith(feedUri, 20, 'previous', signal)
  expect(getSocialFeed).not.toHaveBeenCalled()
})

it('propaga erros do gerador e informa feed vazio ao buscar a primeira publicação', async () => {
  jest.mocked(getSocialGeneratedFeed).mockResolvedValue({feed: []})
  await expect(create(feedUri).peekLatest()).rejects.toThrow('SOCIAL_FEED_EMPTY')
  jest.mocked(getSocialGeneratedFeed).mockRejectedValue(new Error('offline'))
  await expect(create(feedUri).fetch({cursor: undefined, limit: 10})).rejects.toThrow('offline')
})

it('usa o feed popular quando nenhum gerador é selecionado', async () => {
  jest.mocked(getSocialFeed).mockResolvedValue({
    nodes: [], pageInfo: {hasNextPage: false, endCursor: null},
  } as never)
  await expect(create().fetch({cursor: undefined, limit: 5})).resolves.toEqual({
    feed: [], cursor: undefined,
  })
  expect(getSocialFeed).toHaveBeenCalledWith(5, undefined, 'hot')
})

it('resolve o feed padrão pelo backend do Baú', async () => {
  jest.mocked(getSocialFeed).mockResolvedValue({
    nodes: [], pageInfo: {hasNextPage: false, endCursor: null},
  } as never)
  await expect(create(DISCOVER_FEED_URI).fetch({cursor: undefined, limit: 5}))
    .resolves.toEqual({feed: [], cursor: undefined})
  expect(getSocialFeed).toHaveBeenCalledWith(5, undefined, 'hot')
  expect(getSocialGeneratedFeed).not.toHaveBeenCalled()
})

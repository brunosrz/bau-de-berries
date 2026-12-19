import {type Client} from '@atproto/lex'

import {getSocialFeed, getSocialGeneratedFeed} from '#/lib/baudeberries'
import {MergeFeedAPI} from './merge'

jest.mock('#/lib/baudeberries', () => ({
  getSocialFeed: jest.fn(),
  getSocialGeneratedFeed: jest.fn(),
}))

it('consulta a timeline seguida do Baú ao buscar a última publicação', async () => {
  jest.mocked(getSocialFeed).mockResolvedValue({
    nodes: [], pageInfo: {hasNextPage: false, endCursor: null},
  } as never)
  const api = new MergeFeedAPI({
    client: {} as Client,
    feedParams: {mergeFeedEnabled: true, mergeFeedSources: []},
    feedTuners: [],
  })
  await expect(api.peekLatest()).rejects.toThrow('SOCIAL_FEED_EMPTY')
  expect(getSocialFeed).toHaveBeenCalledWith(1, undefined, 'following')
})

it('propaga falhas da timeline', async () => {
  jest.mocked(getSocialFeed).mockRejectedValue(new Error('offline'))
  const api = new MergeFeedAPI({
    client: {} as Client,
    feedParams: {mergeFeedEnabled: true, mergeFeedSources: []},
    feedTuners: [],
  })
  await expect(api.peekLatest()).rejects.toThrow('offline')
})

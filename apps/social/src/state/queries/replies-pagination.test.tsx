import {type Client} from '@atproto/lex'

import {getSocialAuthorFeed} from '#/lib/baudeberries'
import {AuthorFeedAPI} from '#/lib/api/feed/author'

jest.mock('#/lib/baudeberries', () => ({getSocialAuthorFeed: jest.fn()}))

it('mantém o filtro e o cursor do perfil ao paginar', async () => {
  jest.mocked(getSocialAuthorFeed).mockResolvedValue({feed: [], cursor: 'next'})
  const api = new AuthorFeedAPI({
    client: {} as Client,
    feedParams: {actor: 'did:plc:alice', filter: 'posts_with_replies'},
  })
  await expect(api.fetch({cursor: 'previous', limit: 20})).resolves.toEqual({
    feed: [], cursor: 'next',
  })
  expect(getSocialAuthorFeed).toHaveBeenCalledWith(
    'did:plc:alice', 20, 'previous', 'posts_with_replies',
  )
})

it('propaga erros do perfil e sinaliza ausência de publicações', async () => {
  const api = new AuthorFeedAPI({
    client: {} as Client, feedParams: {actor: 'did:plc:alice'},
  })
  jest.mocked(getSocialAuthorFeed).mockResolvedValue({feed: []})
  await expect(api.peekLatest()).rejects.toThrow('SOCIAL_FEED_EMPTY')
  jest.mocked(getSocialAuthorFeed).mockRejectedValue(new Error('offline'))
  await expect(api.fetch({cursor: undefined, limit: 10})).rejects.toThrow('offline')
})

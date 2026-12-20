import {setSocialPinnedPost} from './baudeberries'

const reply = (body: unknown) => Promise.resolve({
  ok: true,
  json: async () => body,
} as Response)
const session = {data: {accountSession: {account: {id: 'alice'}, csrfToken: 'csrf'}}}
const profile = {data: {socialRepository: {cid: 'old', value: {
  $type: 'app.bsky.actor.profile', description: 'Preservar',
}}}}
const pin = {uri: 'at://did:example:alice/app.bsky.feed.post/one', cid: 'post'}

afterEach(() => jest.restoreAllMocks())

it('preserva o perfil e usa CSRF e swap ao fixar', async () => {
  const fetchMock = jest.spyOn(global, 'fetch')
    .mockImplementationOnce(() => reply(session))
    .mockImplementationOnce(() => reply(profile))
    .mockImplementationOnce(() => reply({data: {socialRepository: {}}}))
  await setSocialPinnedPost('alice', pin)
  const [, init] = fetchMock.mock.calls[2]
  const body = JSON.parse(init!.body as string)
  expect(init!.headers).toMatchObject({'X-CSRF-Token': 'csrf'})
  expect(body.variables.input).toMatchObject({
    swapRecord: 'old', record: {description: 'Preservar', pinnedPost: pin},
  })
})

it('não grava sem sessão', async () => {
  const fetchMock = jest.spyOn(global, 'fetch')
    .mockImplementationOnce(() => reply({data: {accountSession: {account: null}}}))
  await expect(setSocialPinnedPost('alice', pin)).rejects.toThrow('SOCIAL_AUTHENTICATION_REQUIRED')
  expect(fetchMock).toHaveBeenCalledTimes(1)
})

it('repete a leitura após conflito e remove a fixação', async () => {
  const fetchMock = jest.spyOn(global, 'fetch')
    .mockImplementationOnce(() => reply(session))
    .mockImplementationOnce(() => reply(profile))
    .mockImplementationOnce(() => reply({errors: [{extensions: {code: 'CONFLICT'}}]}))
    .mockImplementationOnce(() => reply(profile))
    .mockImplementationOnce(() => reply({data: {socialRepository: {}}}))
  await setSocialPinnedPost('alice')
  const body = JSON.parse(fetchMock.mock.calls[4][1]!.body as string)
  expect(body.variables.input.record).toEqual({
    $type: 'app.bsky.actor.profile', description: 'Preservar',
  })
})

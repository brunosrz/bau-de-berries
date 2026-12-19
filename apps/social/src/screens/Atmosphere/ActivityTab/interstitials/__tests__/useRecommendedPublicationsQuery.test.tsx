import {QueryClient, QueryClientProvider} from '@tanstack/react-query'
import {renderHook, waitFor} from '@testing-library/react-native'

import {useApplyProfileShadow} from '#/state/cache/profile-shadow'
import {castAsShadow} from '#/state/cache/types'
import {useLanguagePrefs} from '#/state/preferences/languages'
import {useModerationOpts} from '#/state/preferences/moderation-opts'
import {usePreferencesQuery} from '#/state/queries/preferences'
import {useAppviewClient} from '#/state/session'
import {
  article,
  label,
  moderationOpts,
  paul,
  publication,
} from '#/screens/Atmosphere/activity/__tests__/fixtures'
import {app} from '#/lexicons'
import {
  findAllProfilesInQueryData,
  useRecommendedPublicationsQuery,
} from '../useRecommendedPublicationsQuery'

jest.mock('#/state/cache/profile-shadow', () => ({
  useApplyProfileShadow: jest.fn(),
}))
jest.mock('#/state/preferences/languages', () => ({
  useLanguagePrefs: jest.fn(),
}))
jest.mock('#/state/preferences/moderation-opts', () => ({
  useModerationOpts: jest.fn(),
}))
jest.mock('#/state/queries/preferences', () => ({
  usePreferencesQuery: jest.fn(),
}))
jest.mock('#/state/session', () => ({useAppviewClient: jest.fn()}))
jest.mock('#/env', () => ({IS_WEB: false}))
jest.mock('#/storage', () => ({device: {get: jest.fn()}}))

jest.unmock('multiformats/cid')

const first = {
  ...publication(),
  description: '',
  associatedProfiles: [paul],
  associatedRefs: [
    {
      uri: `at://${paul.did}/site.standard.publication/1` as const,
      cid: 'bafyreiaxduxpwdpjgvve3klfs4flkwjwfqiurszw4o6jvjarpqqmeqwiza',
    },
  ],
}
const second = {
  ...publication(),
  uri: 'https://second.test' as const,
  description: 'A much longer description that must not affect Iris ordering.',
}
const response = {
  publications: {items: [{view: first, featured: false}, {view: second, featured: false}]},
  articles: {items: []},
  photos: {items: []},
  livestreams: {items: []},
  apps: [],
}

function setup() {
  const queryClient = new QueryClient({
    defaultOptions: {queries: {gcTime: Infinity, retry: false}},
  })
  const client = {
    did: 'did:plc:viewer',
    call: jest.fn().mockResolvedValue(response),
  }
  jest.mocked(useAppviewClient).mockReturnValue(client as never)
  const wrapper = ({children}: {children: React.ReactNode}) => (
    <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
  )
  return {client, queryClient, wrapper}
}

beforeEach(() => {
  jest.clearAllMocks()
  jest
    .mocked(useApplyProfileShadow)
    .mockReturnValue(profile => castAsShadow(profile))
  jest.mocked(useModerationOpts).mockReturnValue(moderationOpts)
  jest
    .mocked(useLanguagePrefs)
    .mockReturnValue({contentLanguages: ['en', 'fr']} as ReturnType<
      typeof useLanguagePrefs
    >)
  jest
    .mocked(usePreferencesQuery)
    .mockReturnValue({data: undefined} as ReturnType<
      typeof usePreferencesQuery
    >)
})

it('uses local publications in discovery order without external feedback', async () => {
  const {client, wrapper} = setup()
  const {result} = renderHook(() => useRecommendedPublicationsQuery(), {wrapper})
  await waitFor(() => expect(result.current.isSuccess).toBe(true))
  expect(client.call).toHaveBeenCalledWith(
    app.bsky.unspecced.getAtmosphereExploreTab,
    {langs: ['en', 'fr']},
    {signal: expect.any(AbortSignal)},
  )
  expect(result.current.data).toMatchObject({recIdStr: '', feedUri: '', feedDid: ''})
  expect(result.current.data?.items.map(item => item.content.view.uri)).toEqual([first.uri, second.uri])
})

it('drops duplicates, non-publications, and publications that would need a blur', async () => {
  const {client, wrapper} = setup()
  client.call.mockResolvedValue({
    ...response,
    publications: {items: [
      response.publications.items[0],
      response.publications.items[0],
      {view: article()},
      {view: {...publication(), uri: 'https://hidden.test', labels: [label('porn')]}},
      response.publications.items[1],
    ]},
  })
  const {result} = renderHook(() => useRecommendedPublicationsQuery(), {
    wrapper,
  })
  await waitFor(() => expect(result.current.isSuccess).toBe(true))
  expect(result.current.data?.items.map(item => item.content.view.uri)).toEqual(
    [first.uri, second.uri],
  )
})

it('waits for moderation options before loading', async () => {
  const {client, wrapper} = setup()
  jest.mocked(useModerationOpts).mockReturnValue(undefined)
  const {result, rerender} = renderHook(
    () => useRecommendedPublicationsQuery(),
    {wrapper},
  )
  expect(result.current.isPending).toBe(true)
  expect(client.call).not.toHaveBeenCalled()

  jest.mocked(useModerationOpts).mockReturnValue(moderationOpts)
  rerender({})
  await waitFor(() => expect(result.current.isSuccess).toBe(true))
})

it('applies profile shadows without mutating the response and exposes cached profiles', async () => {
  const {queryClient, wrapper} = setup()
  const {result, rerender} = renderHook(
    () => useRecommendedPublicationsQuery(),
    {wrapper},
  )
  await waitFor(() => expect(result.current.isSuccess).toBe(true))
  expect([...findAllProfilesInQueryData(queryClient, paul.did)]).toEqual([paul])

  jest.mocked(useApplyProfileShadow).mockReturnValue(profile =>
    castAsShadow({
      ...profile,
      viewer: {...profile.viewer, muted: true},
    }),
  )
  rerender({})
  await waitFor(() => expect(result.current.data?.items).toHaveLength(1))
  expect(result.current.data?.items[0].content.view.uri).toBe(second.uri)
  expect(first.associatedProfiles[0]).toBe(paul)
  expect(paul.viewer?.muted).not.toBe(true)
})

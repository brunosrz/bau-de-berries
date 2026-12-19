import {QueryClient, QueryClientProvider} from '@tanstack/react-query'
import {renderHook, waitFor} from '@testing-library/react-native'

import {
  article,
  moderationOpts as mockModerationOpts,
} from '#/screens/Atmosphere/activity/__tests__/fixtures'
import {app} from '#/lexicons'
import {useActivityFeedQuery} from '../useActivityFeedQuery'

const mockCall = jest.fn()
jest.mock('#/state/session', () => ({
  useAppviewClient: () => ({call: mockCall}),
  useSession: () => ({currentAccount: {did: 'did:plc:viewer'}}),
}))
jest.mock('#/state/cache/profile-shadow', () => ({
  useApplyProfileShadow: () => (profile: unknown) => profile,
}))
jest.mock('#/state/preferences/languages', () => ({
  useLanguagePrefs: () => ({contentLanguages: ['en']}),
}))
jest.mock('#/state/preferences/moderation-opts', () => ({
  useModerationOpts: () => mockModerationOpts,
}))
jest.mock('#/state/queries/preferences', () => ({
  usePreferencesQuery: () => ({data: undefined}),
}))
jest.mock('#/screens/Atmosphere/activity/components/LivestreamCard', () => ({
  isLive: () => false,
}))
jest.mock('#/env', () => ({IS_WEB: false}))
jest.mock('#/storage', () => ({device: {get: jest.fn()}}))

const response = {
  articles: {items: [{view: article(), featured: false}]},
  publications: {items: []},
  photos: {items: []},
  livestreams: {items: []},
  apps: [],
}

function wrapper({children}: {children: React.ReactNode}) {
  const queryClient = new QueryClient({
    defaultOptions: {queries: {retry: false, gcTime: Infinity}},
  })
  return (
    <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
  )
}

beforeEach(() => {
  mockCall.mockReset()
  mockCall.mockImplementation(endpoint => {
    if (endpoint === app.bsky.unspecced.getAtmosphereTimelineV2) {
      return Promise.resolve({feed: [], relatedViews: []})
    }
    return Promise.resolve(response)
  })
})

it('uses local discovery without an external feedback destination', async () => {
  const endpoint = app.bsky.unspecced.getAtmosphereExploreTab
  const {result} = renderHook(() => useActivityFeedQuery(), {wrapper})
  await waitFor(() => expect(result.current.isSuccess).toBe(true))
  expect(mockCall).toHaveBeenCalledWith(
    endpoint,
    {langs: ['en']},
    {signal: expect.any(AbortSignal)},
  )
  expect(result.current.data?.recommendations).toMatchObject({
    recIdStr: '',
    feedUri: '',
    feedDid: '',
    items: [
      {
        reqId: '',
        feedContext: undefined,
        content: {type: 'article'},
      },
    ],
  })
})

it('does not invent a feedback destination if recommendations fail', async () => {
  mockCall.mockImplementation(endpoint =>
    endpoint === app.bsky.unspecced.getAtmosphereTimelineV2
      ? Promise.resolve({feed: [], relatedViews: []})
      : Promise.reject(new Error('not deployed yet')),
  )
  const {result} = renderHook(() => useActivityFeedQuery(), {wrapper})
  await waitFor(() => expect(result.current.isSuccess).toBe(true))
  expect(result.current.data?.recommendations).toBeUndefined()
})

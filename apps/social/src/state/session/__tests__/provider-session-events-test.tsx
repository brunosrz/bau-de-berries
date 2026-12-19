import React from 'react'
import {act, renderHook, waitFor} from '@testing-library/react-native'

import {
  Provider,
  useAppviewClient,
  useChatClient,
  useMaybePdsClient,
  useSession,
  useSessionApi,
} from '#/state/session'

const mockRequest = jest.fn()
const mockProfile = jest.fn()
jest.mock('#/lib/baudeberries', () => ({
  socialRequest: (...args: unknown[]) => mockRequest(...args),
  getSocialProfile: (...args: unknown[]) => mockProfile(...args),
}))
jest.mock('#/lib/lexClient', () => ({createLexClient: () => ({})}))
jest.mock('#/lib/social-api', () => ({socialApiFetch: jest.fn()}))

const wrapper = ({children}: React.PropsWithChildren) => <Provider>{children}</Provider>
const accountSession = {
  account: {id: 'account-1', active: true},
  csrfToken: 'csrf-1',
  email: 'alice@example.com',
  emailVerified: true,
}

beforeEach(() => {
  jest.clearAllMocks()
  mockRequest.mockResolvedValue({accountSession})
  mockProfile.mockResolvedValue({profile: {handle: 'alice.social.baudeberries.com'}})
})

it('restaura a conta compartilhada e usa o mesmo cliente em todas as superfícies', async () => {
  const {result} = renderHook(() => ({
    session: useSession(),
    appview: useAppviewClient(),
    chat: useChatClient(),
    maybe: useMaybePdsClient(),
  }), {wrapper})
  await waitFor(() => expect(result.current.session.hasSession).toBe(true))
  expect(result.current.session.currentAccount).toMatchObject({
    handle: 'alice.social.baudeberries.com',
    email: 'alice@example.com',
    emailConfirmed: true,
  })
  expect(result.current.appview).toBe(result.current.chat)
  expect(result.current.maybe).toBe(result.current.appview)
  expect(mockProfile).toHaveBeenCalledWith('account-1')
})

it('mantém visitantes desconectados sem consultar perfil privado', async () => {
  mockRequest.mockResolvedValue({accountSession: {account: null}})
  const {result} = renderHook(() => ({session: useSession(), maybe: useMaybePdsClient()}), {wrapper})
  await waitFor(() => expect(mockRequest).toHaveBeenCalledWith('SocialSession'))
  expect(result.current.session.hasSession).toBe(false)
  expect(result.current.maybe).toBeNull()
  expect(mockProfile).not.toHaveBeenCalled()
})

it('atualiza e encerra a sessão com proteção CSRF', async () => {
  const fetchMock = jest.spyOn(globalThis, 'fetch').mockResolvedValue({ok: true} as Response)
  const {result} = renderHook(() => ({session: useSession(), api: useSessionApi()}), {wrapper})
  await waitFor(() => expect(result.current.session.hasSession).toBe(true))
  await act(async () => { await result.current.api.refreshSession() })
  act(() => result.current.api.logoutCurrentAccount('Settings'))
  await waitFor(() => expect(result.current.session.hasSession).toBe(false))
  expect(fetchMock).toHaveBeenCalledWith(expect.stringContaining('/auth/logout'), expect.objectContaining({
    method: 'POST', credentials: 'include', headers: {'X-CSRF-Token': 'csrf-1'},
  }))
  fetchMock.mockRestore()
})

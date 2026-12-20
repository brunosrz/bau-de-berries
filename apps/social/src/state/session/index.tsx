import {createContext, useCallback, useContext, useEffect, useMemo, useState} from 'react'
import {type Client} from '@atproto/lex'
import {Linking, Platform} from 'react-native'
import * as WebBrowser from 'expo-web-browser'

import {getSocialProfile, socialRequest} from '#/lib/baudeberries'
import {createLexClient} from '#/lib/lexClient'
import {socialApiFetch} from '#/lib/social-api'
import {socialActorDid} from '#/lib/social-views'
import {type SocialSessionQuery} from '@baudeberries/types/graphql'
import {type SessionAccount, type SessionApiContext, type SessionStateContext} from './types'

export type {SessionAccount} from './types'
export {isSignupQueued} from './session-data'

const StateContext = createContext<SessionStateContext>({
  accounts: [], currentAccount: undefined, hasSession: false,
})
const ApiContext = createContext<SessionApiContext | null>(null)
const ClientContext = createContext<Client | null>(null)

let mobileExchange: Promise<void> | undefined
const mobileAuthListeners = new Set<() => void>()
let lastMobileCode = ''

async function exchangeSocialCode(value: string) {
  let callback: URL
  try { callback = new URL(value) } catch { return }
  if (callback.protocol !== 'baudeberries-social:' || callback.hostname !== 'auth') return
  const code = callback.searchParams.get('code')
  if (!code || code === lastMobileCode) return
  if (!mobileExchange) {
    mobileExchange = (async () => {
      const api = (process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com').replace(/\/$/, '')
      const response = await fetch(api + '/auth/mobile/exchange', {
        method: 'POST', credentials: 'include',
        headers: {'Content-Type': 'application/json'}, body: JSON.stringify({code}),
      })
      if (!response.ok) throw new Error('SOCIAL_MOBILE_AUTH_FAILED')
      lastMobileCode = code
      mobileAuthListeners.forEach(listener => listener())
    })().finally(() => { mobileExchange = undefined })
  }
  await mobileExchange
}

export function openAccountPage(register = false) {
  const base = 'https://www.baudeberries.com/' + (register ? 'register' : 'login')
  if (Platform.OS !== 'web') {
    void WebBrowser.openAuthSessionAsync(base + '?mobileApp=social', 'baudeberries-social://auth/callback')
      .then(result => result.type === 'success' ? exchangeSocialCode(result.url) : undefined)
      .catch(() => undefined)
    return
  }
  window.location.assign(base + '?returnTo=' + encodeURIComponent(window.location.href))
}

export function Provider({children}: React.PropsWithChildren) {
  const [account, setAccount] = useState<SessionAccount>()
  const refresh = useCallback(async () => {
    const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
    if (!accountSession.account) {
      setAccount(undefined)
      return undefined
    }
    const profile = await getSocialProfile(accountSession.account.id)
    const next: SessionAccount = {
      did: socialActorDid(profile.profile.id),
      handle: profile.profile.handle,
      service: 'https://api.baudeberries.com',
      active: accountSession.account.active,
      email: accountSession.email ?? undefined,
      emailConfirmed: accountSession.emailVerified ?? false,
    }
    setAccount(next)
    return next
  }, [])
  useEffect(() => {
    void refresh().catch(() => setAccount(undefined))
    if (Platform.OS === 'web') return
    const handleUrl = (url: string) => {
      void exchangeSocialCode(url).then(() => refresh()).catch(() => undefined)
    }
    const onAuthenticated = () => { void refresh().catch(() => setAccount(undefined)) }
    mobileAuthListeners.add(onAuthenticated)
    const listener = Linking.addEventListener('url', ({url}) => handleUrl(url))
    void Linking.getInitialURL().then(url => { if (url) handleUrl(url) })
    return () => { listener.remove(); mobileAuthListeners.delete(onAuthenticated) }
  }, [refresh])

  const logout = useCallback(() => {
    void (async () => {
      const {accountSession} = await socialRequest<SocialSessionQuery>('SocialSession')
      if (accountSession.csrfToken) {
        const api = (process.env.EXPO_PUBLIC_API_URL || 'https://api.baudeberries.com').replace(/\/$/, '')
        const response = await fetch(api + '/auth/logout', {
          method: 'POST', credentials: 'include',
          headers: {'X-CSRF-Token': accountSession.csrfToken},
        })
        if (!response.ok) throw new Error('SOCIAL_LOGOUT_FAILED')
      }
      setAccount(undefined)
    })().catch(() => {})
  }, [])
  const api = useMemo<SessionApiContext>(() => ({
    createAccount: async () => openAccountPage(true),
    login: async () => openAccountPage(),
    logoutCurrentAccount: logout,
    logoutEveryAccount: logout,
    resumeSession: async () => { await refresh() },
    removeAccount: logout,
    partialRefreshSession: async () => { await refresh() },
    refreshSession: refresh,
  }), [logout, refresh])
  const state = useMemo(() => ({
    accounts: account ? [account] : [],
    currentAccount: account,
    hasSession: !!account,
  }), [account])
  // O adaptador de conversas usa somente o GraphQL autenticado do Baú.
  const client = useMemo(() => createLexClient({
    did: account?.did,
    fetchHandler: socialApiFetch,
  }), [account?.did])
  return (
    <ClientContext.Provider value={client}>
      <StateContext.Provider value={state}>
        <ApiContext.Provider value={api}>{children}</ApiContext.Provider>
      </StateContext.Provider>
    </ClientContext.Provider>
  )
}

export function useSession() { return useContext(StateContext) }
export function useSessionApi() {
  const api = useContext(ApiContext)
  if (!api) throw new Error('Session provider missing')
  return api
}
export function useRequireAuth() {
  const {hasSession} = useSession()
  return useCallback((fn: () => unknown) => {
    if (hasSession) fn()
    else openAccountPage()
  }, [hasSession])
}
export function useAppviewClient(): Client {
  const client = useContext(ClientContext)
  if (!client) throw new Error('Session provider missing')
  return client
}
export const usePdsClient = useAppviewClient
export const useChatClient = useAppviewClient
export function useMaybePdsClient() {
  const {hasSession} = useSession()
  const client = useAppviewClient()
  return hasSession ? client : null
}
export const useMaybeChatClient = useMaybePdsClient
export function usePublicAppviewClient() { return useAppviewClient() }

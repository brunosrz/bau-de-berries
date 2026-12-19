import {socialRequest} from '#/lib/baudeberries'
import type {com} from '#/lexicons'
import {useQuery} from '@tanstack/react-query'

import {useDebouncedValue} from '#/lib/hooks/useDebouncedValue'
import {createFullHandle} from '#/lib/strings/handles'
import {useAnalytics} from '#/analytics'

export const RQKEY_handleAvailability = (
  handle: string,
  domain: string,
  serviceDid: string,
) => ['handle-availability', {handle, domain, serviceDid}]

export function useHandleAvailabilityQuery(
  {
    username,
    serviceDomain,
    serviceDid,
    enabled,
    birthDate,
    email,
  }: {
    username: string
    serviceDomain: string
    serviceDid: string
    enabled: boolean
    birthDate?: string
    email?: string
  },
  debounceDelayMs = 500,
) {
  const ax = useAnalytics()
  const name = username.trim()
  const debouncedHandle = useDebouncedValue(name, debounceDelayMs)

  return {
    debouncedUsername: debouncedHandle,
    enabled: enabled && name === debouncedHandle,
    query: useQuery({
      enabled: enabled && name === debouncedHandle,
      queryKey: RQKEY_handleAvailability(
        debouncedHandle,
        serviceDomain,
        serviceDid,
      ),
      queryFn: async () => {
        const handle = createFullHandle(name, serviceDomain)
        const res = await checkHandleAvailability(handle, serviceDid, {
          email,
          birthDate,
        })
        if (res.available) {
          ax.metric('signup:handleAvailable', {typeahead: true})
        } else {
          ax.metric('signup:handleTaken', {typeahead: true})
        }
        return res
      },
    }),
  }
}

export async function checkHandleAvailability(
  handle: string,
  serviceDid: string,
  {
    email,
    birthDate,
  }: {
    email?: string
    birthDate?: string
  },
) {
  // A conta compartilhada usa exclusivamente o domínio gerenciado pelo Baú.
  void serviceDid
  void email
  void birthDate
  const result = await socialRequest<{socialGraph: {
    result: {$type: string; suggestions?: com.atproto.temp.checkHandleAvailability.Suggestion[]}
  }}>('SocialGraph', {method: 'social.handleAvailability', input: {handle}})
  if (result.socialGraph.result.$type.endsWith('#resultAvailable')) {
    return {available: true} as const
  }
  if (result.socialGraph.result.$type.endsWith('#resultUnavailable')) {
    return {available: false, suggestions: result.socialGraph.result.suggestions} as const
  }
  throw new Error('SOCIAL_INVALID_HANDLE_AVAILABILITY')
}

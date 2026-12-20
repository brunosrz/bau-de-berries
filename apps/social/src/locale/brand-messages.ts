import {type Messages} from '@lingui/core'

/** Preserve Lingui placeholders and plural/select structures while branding text. */
export function brandMessages(messages: Messages): Messages {
  const brandValue = (value: unknown): unknown => {
    if (typeof value === 'string') {
      return value.replace(/\bBluesky(?: Social)?\b/gi, 'Baú de Berries Social')
    }
    if (Array.isArray(value)) return value.map(brandValue)
    if (value && typeof value === 'object') {
      return Object.fromEntries(
        Object.entries(value).map(([key, entry]) => [key, brandValue(entry)]),
      )
    }
    return value
  }
  return Object.fromEntries(
    Object.entries(messages).map(([id, value]) => [id, brandValue(value)]),
  ) as Messages
}

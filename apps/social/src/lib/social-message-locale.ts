import {useLanguagePrefs} from '#/state/preferences'
import {resolveMessageLocale} from '@baudeberries/i18n'

/** Idiomas disponíveis no catálogo compartilhado do Baú. */
export function useSocialMessageLocale() {
  const {appLanguage} = useLanguagePrefs()
  return resolveMessageLocale(appLanguage)
}

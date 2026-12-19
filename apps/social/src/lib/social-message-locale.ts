import {useLanguagePrefs} from '#/state/preferences'

/** Idiomas disponíveis no catálogo compartilhado do Baú. */
export function useSocialMessageLocale() {
  const {appLanguage} = useLanguagePrefs()
  return appLanguage.startsWith('pt') ? 'pt' : appLanguage.startsWith('es') ? 'es' : 'en'
}

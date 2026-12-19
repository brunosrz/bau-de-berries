import type { SupportedLocale } from '@baudeberries/i18n';

export type SocialLocale = SupportedLocale;
export const languageNames: Record<SocialLocale, string> = {
  pt: 'Português',
  en: 'English',
  es: 'Español',
};

export function withoutLocale(path: string) {
  return path.replace(/^\/(en|es)(?=\/|$)/, '') || '/';
}

export function localizedPath(path: string, locale: SocialLocale) {
  const clean = withoutLocale(path);
  return locale === 'pt' ? clean : '/' + locale + (clean === '/' ? '' : clean);
}

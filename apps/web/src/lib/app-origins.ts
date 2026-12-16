// Public navigation always uses the canonical app domains, including from previews.
export function getSocialAppOrigin(): string {
  return 'https://social.baudeberries.com';
}

export function getStoreAppOrigin(): string {
  return 'https://loja.baudeberries.com';
}

export type PublicApp = 'store' | 'social';

/** Build destinations without depending on the current deployment hostname. */
export function getPublicAppUrl(
  app: PublicApp,
  pathname: string,
  search = '',
  hash = '',
): string {
  const origin = app === 'store' ? getStoreAppOrigin() : getSocialAppOrigin();
  const localized = pathname === '/en' || pathname.startsWith('/en/');
  const path = localized ? (app === 'store' ? '/en' : '/en/') : '/';
  return `${origin}${path}${search}${hash}`;
}

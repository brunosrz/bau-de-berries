const PRODUCTION_SITE_ORIGIN = 'https://www.baudeberries.com';

function siteOrigin(): string {
  const pairedPreview = import.meta.env.VITE_ACCOUNT_APP_ORIGIN?.trim();
  if (pairedPreview) return new URL(pairedPreview).origin;
  if (typeof window !== 'undefined') {
    const previewOrigin = resolveAccountPreviewOrigin(window.location.hostname);
    if (previewOrigin) return previewOrigin;
  }
  return PRODUCTION_SITE_ORIGIN;
}

export function resolveAccountPreviewOrigin(host: string): string | null {
  if (!host.endsWith('-brunos-projects-3974b54d.vercel.app')) return null;
  if (host.startsWith('bau-de-berries-git-')) return `https://${host}`;
  if (host.startsWith('bau-de-berries-social-git-')) {
    return `https://${host.replace('bau-de-berries-social-git-', 'bau-de-berries-git-')}`;
  }
  return null;
}

export function accountAppHref(
  path: '/login' | '/register' | '/privacy' | '/terms',
  returnTo?: string,
): string {
  const target = new URL(path, siteOrigin());
  if (returnTo) target.searchParams.set('returnTo', returnTo);
  return target.toString();
}

export function currentAccountAppOrigin(): string {
  return siteOrigin();
}

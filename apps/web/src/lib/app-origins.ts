const PRODUCTION_SOCIAL_ORIGIN = 'https://social.baudeberries.com';
const PRODUCTION_STORE_ORIGIN = 'https://loja.baudeberries.com';

function currentPreviewHost(): string | null {
  if (typeof window === 'undefined') return null;
  return resolveVercelPreviewHost(window.location.hostname);
}

export function resolveVercelPreviewHost(host: string): string | null {
  return host.endsWith('-brunos-projects-3974b54d.vercel.app') ? host : null;
}

export function getSocialAppOrigin(): string {
  const pairedPreview = import.meta.env.VITE_SOCIAL_APP_ORIGIN?.trim();
  if (pairedPreview) return new URL(pairedPreview).origin;
  const host = currentPreviewHost();
  return (host && resolveSocialAppOrigin(host)) || PRODUCTION_SOCIAL_ORIGIN;
}

export function resolveSocialAppOrigin(host: string): string | null {
  if (!resolveVercelPreviewHost(host)) return null;
  if (host.startsWith('bau-de-berries-social-git-')) return `https://${host}`;
  if (host.startsWith('bau-de-berries-git-')) {
    return `https://${host.replace('bau-de-berries-git-', 'bau-de-berries-social-git-')}`;
  }
  return null;
}

export function getStoreAppOrigin(): string {
  const pairedPreview = import.meta.env.VITE_STORE_APP_ORIGIN?.trim();
  if (pairedPreview) return new URL(pairedPreview).origin;
  const host = currentPreviewHost();
  return (host && resolveStoreAppOrigin(host)) || PRODUCTION_STORE_ORIGIN;
}

export function resolveStoreAppOrigin(host: string): string | null {
  if (!resolveVercelPreviewHost(host)) return null;
  if (host.startsWith('bau-de-berries-loja-git-')) return `https://${host}`;
  if (host.startsWith('bau-de-berries-git-')) {
    return `https://${host.replace('bau-de-berries-git-', 'bau-de-berries-loja-git-')}`;
  }
  return null;
}

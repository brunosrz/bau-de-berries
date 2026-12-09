const PRODUCTION_FORUM_ORIGIN = 'https://social.baudeberries.com';

function currentPreviewHost(): string | null {
  if (typeof window === 'undefined') return null;
  return resolveVercelPreviewHost(window.location.hostname);
}

export function resolveVercelPreviewHost(host: string): string | null {
  return host.endsWith('-brunos-projects-3974b54d.vercel.app') ? host : null;
}

export function getForumAppOrigin(): string {
  const pairedPreview = import.meta.env.VITE_FORUM_APP_ORIGIN?.trim();
  if (pairedPreview) return new URL(pairedPreview).origin;
  const host = currentPreviewHost();
  return (host && resolveForumAppOrigin(host)) || PRODUCTION_FORUM_ORIGIN;
}

export function resolveForumAppOrigin(host: string): string | null {
  if (!resolveVercelPreviewHost(host)) return null;
  if (host.startsWith('bau-de-berries-forum-git-')) return `https://${host}`;
  if (host.startsWith('bau-de-berries-git-')) {
    return `https://${host.replace('bau-de-berries-git-', 'bau-de-berries-forum-git-')}`;
  }
  return null;
}

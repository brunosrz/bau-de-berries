const YOUTUBE_HOSTS = new Set([
  'youtube.com',
  'www.youtube.com',
  'm.youtube.com',
  'music.youtube.com',
  'youtu.be',
  'youtube-nocookie.com',
  'www.youtube-nocookie.com',
]);

export function getMobileYouTubeEmbed(href: string | undefined): string | null {
  if (!href) return null;
  try {
    const url = new URL(href);
    if (
      !['https:', 'http:'].includes(url.protocol) ||
      !YOUTUBE_HOSTS.has(url.hostname)
    )
      return null;
    const id =
      url.hostname === 'youtu.be'
        ? url.pathname.slice(1)
        : url.pathname.startsWith('/live/')
          ? url.pathname.split('/')[2]
          : url.pathname === '/watch'
            ? url.searchParams.get('v')
            : url.pathname.startsWith('/embed/')
              ? url.pathname.split('/')[2]
              : null;
    return id && /^[A-Za-z0-9_-]{11}$/.test(id)
      ? `https://www.youtube-nocookie.com/embed/${id}`
      : null;
  } catch {
    return null;
  }
}

export function getMobileAuthCode(href: string): string | null {
  try {
    const url = new URL(href);
    if (
      url.protocol !== 'baudeberries:' ||
      url.hostname !== 'auth' ||
      url.pathname !== '/callback'
    )
      return null;
    const code = url.searchParams.get('code');
    return code && /^[A-Fa-f0-9]{64}$/.test(code) ? code : null;
  } catch {
    return null;
  }
}

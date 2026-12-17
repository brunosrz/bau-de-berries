/** Reconhece apenas URLs de vídeo hospedadas pelo YouTube. */
export function youtubeVideoId(value?: string): string | null {
  if (!value) return null;
  try {
    const url = new URL(value);
    if (!['https:', 'http:'].includes(url.protocol)) return null;
    const host = url.hostname.toLowerCase();
    let id: string | null = null;
    if (host === 'youtu.be') {
      id = url.pathname.split('/')[1] || null;
    } else if (
      ['youtube.com', 'www.youtube.com', 'm.youtube.com'].includes(host)
    ) {
      const [, route, value] = url.pathname.split('/');
      if (route === 'watch') id = url.searchParams.get('v');
      if (route === 'live' || route === 'shorts' || route === 'embed')
        id = value || null;
    }
    return id && /^[a-zA-Z0-9_-]{11}$/.test(id) ? id : null;
  } catch {
    return null;
  }
}

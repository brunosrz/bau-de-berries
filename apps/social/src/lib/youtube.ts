const VIDEO_ID_PATTERN = /^[A-Za-z0-9_-]{11}$/;
const YOUTUBE_HOSTS = new Set([
  'youtube.com',
  'www.youtube.com',
  'm.youtube.com',
  'music.youtube.com',
]);
const EMBED_HOSTS = new Set([
  'youtube-nocookie.com',
  'www.youtube-nocookie.com',
]);

export function getYouTubeVideoId(href: string | undefined): string | null {
  if (!href) return null;

  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' || url.username || url.password || url.port) {
    return null;
  }

  const host = url.hostname.toLowerCase();
  const segments = url.pathname.split('/').filter(Boolean);
  let videoId: string | null = null;

  if (host === 'youtu.be') {
    if (segments.length === 1) videoId = segments[0] ?? null;
  } else if (YOUTUBE_HOSTS.has(host)) {
    if (url.pathname === '/watch' || url.pathname === '/watch/') {
      const videoIds = url.searchParams.getAll('v');
      if (videoIds.length === 1) videoId = videoIds[0] ?? null;
    } else if (
      segments.length === 2 &&
      ['embed', 'shorts', 'live', 'v'].includes(segments[0] ?? '')
    ) {
      videoId = segments[1] ?? null;
    }
  } else if (
    EMBED_HOSTS.has(host) &&
    segments.length === 2 &&
    segments[0] === 'embed'
  ) {
    videoId = segments[1] ?? null;
  }

  return videoId && VIDEO_ID_PATTERN.test(videoId) ? videoId : null;
}

export function getYouTubeEmbedUrl(href: string | undefined): string | null {
  const videoId = getYouTubeVideoId(href);
  return videoId ? `https://www.youtube-nocookie.com/embed/${videoId}` : null;
}

import type { ReactNode } from 'react';
import { getYouTubeEmbedUrl } from '../lib/youtube.js';
import { m } from '../paraglide/messages.js';

export function SocialMarkdownLink({
  href,
  children,
}: {
  href: string | undefined;
  children: ReactNode;
}) {
  const embedUrl = getYouTubeEmbedUrl(href);
  if (embedUrl) {
    return (
      <span className="relative my-5 block aspect-video w-full overflow-hidden rounded-xl border border-white/10 bg-black">
        <iframe
          src={embedUrl}
          title={m.social_youtube_embed_title()}
          loading="lazy"
          referrerPolicy="strict-origin-when-cross-origin"
          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
          allowFullScreen
          className="absolute inset-0 size-full border-0"
        />
        <span className="sr-only">{children}</span>
      </span>
    );
  }

  return (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      className="text-sky-200 underline underline-offset-4"
    >
      {children}
    </a>
  );
}

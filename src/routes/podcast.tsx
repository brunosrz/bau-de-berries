import { createFileRoute } from '@tanstack/react-router';
import { FeatureLanding } from '../components/FeatureLanding.js';
import { createSeoHead } from '../lib/seo.js';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';

export const Route = createFileRoute('/podcast')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.page_podcast_title(),
      description: m.page_podcast_desc(),
      canonicalPath: isEnglish ? '/en/podcast' : '/podcast',
      portuguesePath: '/podcast',
      englishPath: '/en/podcast',
      imageAlt: m.page_podcast_image_alt(),
      imagePath: '/images/social/podcast.jpg',
      imageMimeType: 'image/jpeg',
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        { name: m.nav_podcast(), path: isEnglish ? '/en/podcast' : '/podcast' },
      ],
    });
  },
  component: PodcastPage,
});

function PodcastPage() {
  return (
    <FeatureLanding
      activePath="/podcast"
      kicker={m.page_podcast_kicker()}
      title={m.page_podcast_hero_title()}
      description={m.page_podcast_hero_copy()}
      accent="coral"
      image="/images/platform/podcast.webp"
      pngFallback="/images/platform/podcast.png"
      imageAlt={m.page_podcast_image_alt()}
    />
  );
}

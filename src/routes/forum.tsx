import { createFileRoute } from '@tanstack/react-router';
import { FeatureLanding } from '../components/FeatureLanding.js';
import { createSeoHead } from '../lib/seo.js';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';

export const Route = createFileRoute('/forum')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.page_forum_title(),
      description: m.page_forum_desc(),
      canonicalPath: isEnglish ? '/en/forum' : '/forum',
      portuguesePath: '/forum',
      englishPath: '/en/forum',
      imageAlt: m.page_forum_image_alt(),
      imagePath: '/images/social/forum-feedback.jpg',
      imageMimeType: 'image/jpeg',
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.nav_forum(),
          path: isEnglish ? '/en/forum' : '/forum',
        },
      ],
    });
  },
  component: ForumPage,
});

function ForumPage() {
  return (
    <FeatureLanding
      activePath="/forum"
      kicker={m.page_forum_kicker()}
      title={m.page_forum_hero_title()}
      description={m.page_forum_hero_copy()}
      accent="sky"
      image="/images/platform/forum-feedback.webp"
      pngFallback="/images/platform/forum-feedback.png"
      imageAlt={m.page_forum_image_alt()}
    />
  );
}

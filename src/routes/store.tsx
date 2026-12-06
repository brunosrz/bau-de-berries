import { createFileRoute } from '@tanstack/react-router';
import { FeatureLanding } from '../components/FeatureLanding.js';
import { createSeoHead } from '../lib/seo.js';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';

export const Route = createFileRoute('/store')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.page_store_title(),
      description: m.page_store_desc(),
      canonicalPath: isEnglish ? '/en/store' : '/store',
      portuguesePath: '/store',
      englishPath: '/en/store',
      imageAlt: m.page_store_image_alt(),
      imagePath: '/images/social/store-discovery.jpg',
      imageMimeType: 'image/jpeg',
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.nav_store(),
          path: isEnglish ? '/en/store' : '/store',
        },
      ],
    });
  },
  component: StorePage,
});

function StorePage() {
  return (
    <FeatureLanding
      activePath="/store"
      kicker={m.page_store_kicker()}
      title={m.page_store_hero_title()}
      description={m.page_store_hero_copy()}
      accent="amber"
      image="/images/platform/store-discovery.webp"
      pngFallback="/images/platform/store-discovery.png"
      imageAlt={m.page_store_image_alt()}
    />
  );
}

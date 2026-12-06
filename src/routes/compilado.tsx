import { createFileRoute } from '@tanstack/react-router';
import { FeatureLanding } from '../components/FeatureLanding.js';
import { createSeoHead } from '../lib/seo.js';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';

export const Route = createFileRoute('/compilado')({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';

    return createSeoHead({
      locale,
      title: m.page_compilation_title(),
      description: m.page_compilation_desc(),
      canonicalPath: isEnglish ? '/en/compilado' : '/compilado',
      portuguesePath: '/compilado',
      englishPath: '/en/compilado',
      imageAlt: m.page_compilation_image_alt(),
      imagePath: '/images/social/weekly-editorial.jpg',
      imageMimeType: 'image/jpeg',
      breadcrumbs: [
        { name: m.nav_home(), path: isEnglish ? '/en' : '/' },
        {
          name: m.nav_compilation(),
          path: isEnglish ? '/en/compilado' : '/compilado',
        },
      ],
    });
  },
  component: CompilationPage,
});

function CompilationPage() {
  return (
    <FeatureLanding
      activePath="/compilado"
      kicker={m.page_compilation_kicker()}
      title={m.page_compilation_hero_title()}
      description={m.page_compilation_hero_copy()}
      accent="violet"
      image="/images/platform/weekly-editorial.webp"
      pngFallback="/images/platform/weekly-editorial.png"
      imageAlt={m.page_compilation_image_alt()}
    />
  );
}

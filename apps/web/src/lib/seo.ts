export const SITE_ORIGIN = 'https://www.baudeberries.com';
const SITE_NAME: Record<Locale, string> = {
  pt: 'Baú de Berries',
  en: 'Berries Bounty',
  es: 'Baú de Berries',
};

type Locale = 'pt' | 'en' | 'es';

type SeoOptions = {
  locale: Locale;
  title: string;
  description: string;
  canonicalPath: string;
  portuguesePath: string;
  englishPath: string;
  imageAlt: string;
  imagePath: string;
  imageMimeType?: string;
  imageWidth?: number;
  imageHeight?: number;
  breadcrumbs?: { name: string; path: string }[];
};

function absoluteUrl(path: string) {
  return new URL(path, SITE_ORIGIN).toString();
}

export function createSeoHead({
  locale,
  title,
  description,
  canonicalPath,
  portuguesePath,
  englishPath,
  imageAlt,
  imagePath,
  imageMimeType = 'image/png',
  imageWidth = 1200,
  imageHeight = 630,
  breadcrumbs,
}: SeoOptions) {
  const spanishPath = '/es' + (portuguesePath === '/' ? '' : portuguesePath);
  const canonicalUrl = absoluteUrl(
    locale === 'es' ? spanishPath : canonicalPath,
  );
  const imageUrl = absoluteUrl(imagePath);
  const portugueseUrl = absoluteUrl(portuguesePath);
  const englishUrl = absoluteUrl(englishPath);
  const language = locale === 'pt' ? 'pt-BR' : locale;
  const alternateLanguage = locale === 'pt' ? 'en_US' : 'pt_BR';
  const pageId = `${canonicalUrl}#webpage`;

  const structuredData: Record<string, unknown>[] = [
    {
      '@type': 'WebSite',
      '@id': `${SITE_ORIGIN}/#website`,
      url: `${SITE_ORIGIN}/`,
      name: SITE_NAME[locale],
      inLanguage: ['pt-BR', 'en', 'es'],
    },
    {
      '@type': 'WebPage',
      '@id': pageId,
      url: canonicalUrl,
      name: title,
      description,
      inLanguage: language,
      isPartOf: { '@id': `${SITE_ORIGIN}/#website` },
      primaryImageOfPage: {
        '@type': 'ImageObject',
        url: imageUrl,
        width: imageWidth,
        height: imageHeight,
      },
    },
  ];

  if (breadcrumbs?.length) {
    structuredData.push({
      '@type': 'BreadcrumbList',
      itemListElement: breadcrumbs.map((item, index) => ({
        '@type': 'ListItem',
        position: index + 1,
        name: item.name,
        item: absoluteUrl(item.path),
      })),
    });
  }

  return {
    meta: [
      { title },
      { name: 'description', content: description },
      { property: 'og:type', content: 'website' },
      { property: 'og:site_name', content: SITE_NAME[locale] },
      { property: 'og:title', content: title },
      { property: 'og:description', content: description },
      { property: 'og:url', content: canonicalUrl },
      { property: 'og:image', content: imageUrl },
      { property: 'og:image:secure_url', content: imageUrl },
      { property: 'og:image:type', content: imageMimeType },
      { property: 'og:image:width', content: String(imageWidth) },
      { property: 'og:image:height', content: String(imageHeight) },
      { property: 'og:image:alt', content: imageAlt },
      {
        property: 'og:locale',
        content:
          locale === 'en' ? 'en_US' : locale === 'es' ? 'es_ES' : 'pt_BR',
      },
      { property: 'og:locale:alternate', content: alternateLanguage },
      { name: 'twitter:card', content: 'summary_large_image' },
      { name: 'twitter:title', content: title },
      { name: 'twitter:description', content: description },
      { name: 'twitter:image', content: imageUrl },
      { name: 'twitter:image:alt', content: imageAlt },
    ],
    links: [
      { rel: 'canonical', href: canonicalUrl },
      { rel: 'alternate', hrefLang: 'pt-BR', href: portugueseUrl },
      { rel: 'alternate', hrefLang: 'en', href: englishUrl },
      { rel: 'alternate', hrefLang: 'es', href: absoluteUrl(spanishPath) },
      { rel: 'alternate', hrefLang: 'x-default', href: portugueseUrl },
    ],
    scripts: [
      {
        type: 'application/ld+json',
        children: JSON.stringify({
          '@context': 'https://schema.org',
          '@graph': structuredData,
        }),
      },
    ],
  };
}

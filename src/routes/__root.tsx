import {
  createRootRoute,
  HeadContent,
  Outlet,
  Scripts,
} from '@tanstack/react-router';
import { getLocale } from '../paraglide/runtime.js';
import { m } from '../paraglide/messages.js';
import '../styles.css';

const siteUrl = 'https://desenvolvedores-jogos.brunosrz.com';

export const Route = createRootRoute({
  head: () => {
    const locale = getLocale();
    const isEnglish = locale === 'en';
    const englishUrl = `${siteUrl}/en`;
    const canonicalUrl = isEnglish ? englishUrl : `${siteUrl}/`;
    const socialCardUrl = `${siteUrl}/social-card-${locale}.png`;
    const socialCardAlt = m.meta_image_alt();

    return {
      meta: [
        { charSet: 'utf-8' },
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        { title: m.meta_title() },
        { name: 'description', content: m.meta_description() },
        { name: 'author', content: 'Desenvolvedores de Jogos' },
        { name: 'robots', content: 'index, follow, max-image-preview:large' },
        { name: 'theme-color', content: '#09090b' },
        { name: 'referrer', content: 'strict-origin-when-cross-origin' },
        { property: 'og:type', content: 'website' },
        { property: 'og:site_name', content: 'Desenvolvedores de Jogos' },
        { property: 'og:title', content: m.meta_title() },
        { property: 'og:description', content: m.meta_description() },
        { property: 'og:url', content: canonicalUrl },
        { property: 'og:image', content: socialCardUrl },
        { property: 'og:image:secure_url', content: socialCardUrl },
        { property: 'og:image:type', content: 'image/png' },
        { property: 'og:image:width', content: '1200' },
        { property: 'og:image:height', content: '630' },
        { property: 'og:image:alt', content: socialCardAlt },
        { property: 'og:locale', content: isEnglish ? 'en_US' : 'pt_BR' },
        {
          property: 'og:locale:alternate',
          content: isEnglish ? 'pt_BR' : 'en_US',
        },
        { name: 'twitter:card', content: 'summary_large_image' },
        { name: 'twitter:title', content: m.meta_title() },
        { name: 'twitter:description', content: m.meta_description() },
        { name: 'twitter:image', content: socialCardUrl },
        { name: 'twitter:image:alt', content: socialCardAlt },
      ],
      links: [
        { rel: 'canonical', href: canonicalUrl },
        { rel: 'alternate', hrefLang: 'pt-BR', href: `${siteUrl}/` },
        { rel: 'alternate', hrefLang: 'en', href: englishUrl },
        { rel: 'alternate', hrefLang: 'x-default', href: `${siteUrl}/` },
        { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' },
        { rel: 'icon', type: 'image/x-icon', href: '/favicon.ico' },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '16x16',
          href: '/favicon-16x16.png',
        },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '32x32',
          href: '/favicon-32x32.png',
        },
        {
          rel: 'icon',
          type: 'image/png',
          sizes: '48x48',
          href: '/favicon-48x48.png',
        },
        {
          rel: 'apple-touch-icon',
          sizes: '180x180',
          href: '/apple-touch-icon.png',
        },
        { rel: 'manifest', href: `/site-${locale}.webmanifest` },
      ],
      scripts: [
        {
          type: 'application/ld+json',
          children: JSON.stringify({
            '@context': 'https://schema.org',
            '@graph': [
              {
                '@type': 'WebSite',
                '@id': `${siteUrl}/#website`,
                url: `${siteUrl}/`,
                name: 'Desenvolvedores de Jogos',
                description: m.meta_description(),
                inLanguage: isEnglish ? 'en' : 'pt-BR',
              },
              {
                '@type': 'WebPage',
                '@id': `${canonicalUrl}#webpage`,
                url: canonicalUrl,
                name: m.meta_title(),
                description: m.meta_description(),
                inLanguage: isEnglish ? 'en' : 'pt-BR',
                isPartOf: { '@id': `${siteUrl}/#website` },
                primaryImageOfPage: {
                  '@type': 'ImageObject',
                  url: socialCardUrl,
                  width: 1200,
                  height: 630,
                },
              },
            ],
          }),
        },
      ],
    };
  },
  component: () => <RootDocument />,
});

function RootDocument() {
  return (
    <html lang={getLocale()}>
      <head>
        <HeadContent />
      </head>
      <body>
        <Outlet />
        <Scripts />
      </body>
    </html>
  );
}

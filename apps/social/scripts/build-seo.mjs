import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { socialBrandHead } from './seo-brand.mjs';

const root = resolve(import.meta.dirname, '..');
const messages = Object.fromEntries(
  await Promise.all(
    ['pt', 'en', 'es'].map(async (locale) => [
      locale,
      JSON.parse(
        await readFile(
          resolve(root, '../../packages/i18n/messages/' + locale + '.json'),
          'utf8',
        ),
      ),
    ]),
  ),
);
const html = await readFile(resolve(root, 'dist/index.html'), 'utf8');
const escape = (value) =>
  String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('"', '&quot;')
    .replaceAll('<', '&lt;');
const origin = 'https://social.baudeberries.com';
const pages = [
  { path: '/', key: 'social_home_banner', image: 'home' },
  {
    path: '/search',
    key: 'social_search_banner',
    image: 'search',
    noindex: true,
  },
  {
    path: '/notifications',
    key: 'social_notifications_banner',
    image: 'notifications',
    noindex: true,
  },
  { path: '/saved', key: 'social_saved', image: 'home', noindex: true },
];
await mkdir(resolve(root, 'dist/banners'), { recursive: true });
for (const locale of ['pt', 'en', 'es']) {
  for (const page of pages) {
    const title =
      messages[locale][page.key] + ' | ' + messages[locale].social_title;
    const description = messages[locale].social_description;
    const path =
      locale !== 'pt'
        ? '/' + locale + (page.path === '/' ? '' : page.path)
        : page.path;
    const canonical = origin + path;
    const image = origin + '/banners/' + page.image + '-' + locale + '.png';
    const meta = [
      socialBrandHead,
      '<meta name="description" content="' + escape(description) + '"/>',
      '<link rel="canonical" href="' + canonical + '"/>',
      '<link rel="alternate" hreflang="pt-BR" href="' +
        origin +
        page.path +
        '"/>',
      '<link rel="alternate" hreflang="en" href="' +
        origin +
        '/en' +
        (page.path === '/' ? '' : page.path) +
        '"/>',
      '<link rel="alternate" hreflang="es" href="' +
        origin +
        '/es' +
        (page.path === '/' ? '' : page.path) +
        '"/>',
      '<meta property="og:type" content="website"/>',
      '<meta property="og:site_name" content="Baú de Berries Social"/>',
      '<meta property="og:image:type" content="image/png"/>',
      '<meta property="og:title" content="' + escape(title) + '"/>',
      '<meta property="og:description" content="' + escape(description) + '"/>',
      '<meta property="og:url" content="' + canonical + '"/>',
      '<meta property="og:image" content="' + image + '"/>',
      '<meta property="og:image:width" content="1200"/>',
      '<meta property="og:image:height" content="630"/>',
      '<meta property="og:image:alt" content="' + escape(title) + '"/>',
      '<meta property="og:locale" content="' +
        (locale === 'pt' ? 'pt_BR' : locale === 'es' ? 'es_ES' : 'en_US') +
        '"/>',
      '<meta name="twitter:card" content="summary_large_image"/>',
      '<meta name="twitter:title" content="' + escape(title) + '"/>',
      '<meta name="twitter:description" content="' +
        escape(description) +
        '"/>',
      '<meta name="twitter:image" content="' + image + '"/>',
      '<meta name="twitter:image:alt" content="' + escape(title) + '"/>',
      ...(page.noindex
        ? ['<meta name="robots" content="noindex,follow"/>']
        : []),
      '<script type="application/ld+json">' +
        JSON.stringify({
          '@context': 'https://schema.org',
          '@type': 'WebPage',
          name: title,
          description,
          url: canonical,
          inLanguage: locale,
        }).replaceAll('<', '\\u003c') +
        '</script>',
    ].join('\n');
    const document = html
      .replace(
        /<html lang="[^"]*"/,
        '<html lang="' + (locale === 'pt' ? 'pt-BR' : locale) + '"',
      )
      .replace(/<title>.*?<\/title>/, '<title>' + escape(title) + '</title>')
      .replace(/<meta name="description"[^>]*>/g, '')
      .replace(
        '</head>',
        '<!-- social-seo:start -->\n' +
          meta +
          '\n<!-- social-seo:end -->\n</head>',
      );
    const destination = resolve(root, 'dist', '.' + path, 'index.html');
    await mkdir(resolve(destination, '..'), { recursive: true });
    await writeFile(destination, document);
  }
}
await writeFile(
  resolve(root, 'dist/sitemap-pages.xml'),
  '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">' +
    ['/', '/en', '/es']
      .map(
        (path) =>
          '<url><loc>' +
          origin +
          path +
          '</loc><xhtml:link rel="alternate" hreflang="pt-BR" href="' +
          origin +
          '/"/><xhtml:link rel="alternate" hreflang="en" href="' +
          origin +
          '/en"/><xhtml:link rel="alternate" hreflang="es" href="' +
          origin +
          '/es"/></url>',
      )
      .join('') +
    '</urlset>\n',
);
await writeFile(
  resolve(root, 'dist/robots.txt'),
  'User-agent: *\nAllow: /\nSitemap: ' + origin + '/sitemap.xml\n',
);

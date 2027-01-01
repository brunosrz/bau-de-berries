import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { socialBrandHead } from '../scripts/seo-brand.mjs';
import { resolveSocialApiUrl } from '../../../packages/api-client/src/deployment.mjs';

const origin = 'https://social.baudeberries.com';
const escape = (value) =>
  String(value ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('"', '&quot;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;');

export default async function render(request, response) {
  const url = new URL(request.url, origin);
  const kind = url.searchParams.get('kind');
  const id = url.searchParams.get('id') ?? '';
  const requested = url.searchParams.get('locale');
  const locale = requested === 'en' || requested === 'es' ? requested : 'pt';
  const valid =
    kind === 'profile'
      ? /^(?:[a-z0-9_-]{1,32}|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/.test(
          id,
        )
      : kind === 'post' &&
        /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(
          id,
        );
  if (request.method !== 'GET' || !valid)
    return response.status(404).send('Página não encontrada');
  try {
    const endpoint = resolveSocialApiUrl({
      vercelEnvironment: process.env.VERCEL_ENV,
      pullRequestId: process.env.VERCEL_GIT_PULL_REQUEST_ID,
      configuredApiUrl: process.env.VITE_API_URL,
    });
    const query =
      kind === 'profile'
        ? 'query($id:String!){socialProfile(handle:$id){profile{displayName handle bio avatarUrl}}}'
        : 'query($id:String!){socialPost(id:$id){title bodyMarkdown authorDisplayName authorAvatarUrl}}';
    const result = await fetch(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ query, variables: { id } }),
    });
    if (!result.ok) throw new Error('API indisponível');
    const payload = await result.json();
    if (payload.errors?.length) {
      if (
        payload.errors.some((error) => error.extensions?.code === 'NOT_FOUND')
      )
        return response.status(404).send('Página não encontrada');
      throw new Error('Consulta indisponível');
    }
    const item =
      kind === 'profile'
        ? payload.data?.socialProfile?.profile
        : payload.data?.socialPost;
    if (!item) return response.status(404).send('Página não encontrada');
    const title =
      (kind === 'profile' ? item.displayName : item.title) +
      ' | Baú de Berries Social';
    const description =
      (kind === 'profile' ? item.bio : item.bodyMarkdown)?.slice(0, 180) ||
      'Baú de Berries Social';
    const path =
      (locale === 'pt' ? '' : '/' + locale) +
      '/' +
      kind +
      '/' +
      encodeURIComponent(id);
    const canonical = origin + path;
    const image =
      origin +
      '/banners/' +
      (kind === 'profile' ? 'profile' : 'home') +
      '-' +
      locale +
      '.png';
    const metadata = [
      socialBrandHead,
      '<meta name="description" content="' + escape(description) + '"/>',
      '<link rel="canonical" href="' + canonical + '"/>',
      '<link rel="alternate" hreflang="pt-BR" href="' +
        origin +
        '/' +
        kind +
        '/' +
        encodeURIComponent(id) +
        '"/>',
      '<link rel="alternate" hreflang="en" href="' +
        origin +
        '/en/' +
        kind +
        '/' +
        encodeURIComponent(id) +
        '"/>',
      '<link rel="alternate" hreflang="es" href="' +
        origin +
        '/es/' +
        kind +
        '/' +
        encodeURIComponent(id) +
        '"/>',
      '<meta property="og:type" content="' +
        (kind === 'post' ? 'article' : 'profile') +
        '"/>',
      '<meta property="og:site_name" content="Baú de Berries Social"/>',
      '<meta property="og:image:type" content="image/png"/>',
      '<meta property="og:image:width" content="1200"/>',
      '<meta property="og:image:height" content="630"/>',
      '<meta property="og:image:alt" content="' + escape(title) + '"/>',
      '<meta property="og:title" content="' + escape(title) + '"/>',
      '<meta property="og:description" content="' + escape(description) + '"/>',
      '<meta property="og:url" content="' + canonical + '"/>',
      '<meta property="og:image" content="' + image + '"/>',
      '<meta name="twitter:card" content="summary_large_image"/>',
      '<meta name="twitter:title" content="' + escape(title) + '"/>',
      '<meta name="twitter:description" content="' +
        escape(description) +
        '"/>',
      '<meta name="twitter:image:alt" content="' + escape(title) + '"/>',
      '<meta name="twitter:image" content="' + image + '"/>',
      '<script type="application/ld+json">' +
        JSON.stringify({
          '@context': 'https://schema.org',
          '@type': kind === 'post' ? 'SocialMediaPosting' : 'ProfilePage',
          name: title,
          description,
          url: canonical,
          inLanguage: locale,
        }).replaceAll('<', '\\u003c') +
        '</script>',
    ].join('\n');
    const template = await readFile(
      resolve(process.cwd(), 'dist/index.html'),
      'utf8',
    );
    const content =
      '<article><h1>' +
      escape(title) +
      '</h1><p>' +
      escape(description) +
      '</p></article>';
    const html = template
      .replace(/<!-- social-seo:start -->[\s\S]*?<!-- social-seo:end -->/, '')
      .replace(
        /<html lang="[^"]*"/,
        '<html lang="' + (locale === 'pt' ? 'pt-BR' : locale) + '"',
      )
      .replace(/<title>.*?<\/title>/, '<title>' + escape(title) + '</title>')
      .replace(/<meta name="description"[^>]*>/g, '')
      .replace('</head>', metadata + '\n</head>')
      .replace('<div id="root"></div>', '<div id="root">' + content + '</div>');
    response.setHeader('Content-Type', 'text/html; charset=utf-8');
    response.setHeader(
      'Cache-Control',
      'public, s-maxage=60, stale-while-revalidate=120',
    );
    return response.status(200).send(html);
  } catch {
    response.setHeader('Cache-Control', 'no-store');
    return response.status(503).send('Serviço temporariamente indisponível');
  }
}

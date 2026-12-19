import { resolveSocialApiUrl } from '../../../packages/api-client/src/deployment.mjs';

const origin = 'https://social.baudeberries.com';
const header = '<?xml version="1.0" encoding="UTF-8"?>';
const namespace = 'http://www.sitemaps.org/schemas/sitemap/0.9';
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

export default async function sitemap(request, response) {
  const params = new URL(request.url, origin).searchParams;
  const section = params.get('section');
  const pageText = params.get('page') ?? '';
  if (
    request.method !== 'GET' ||
    !['index', 'posts'].includes(section) ||
    (section === 'posts' && !/^(0|[1-9][0-9]{0,5})$/.test(pageText))
  ) {
    return response.status(404).send('Página não encontrada');
  }
  const page = section === 'index' ? 0 : Number(pageText);
  try {
    const endpoint = resolveSocialApiUrl({
      vercelEnvironment: process.env.VERCEL_ENV,
      pullRequestId: process.env.VERCEL_GIT_PULL_REQUEST_ID,
      configuredApiUrl: process.env.VITE_API_URL,
    });
    const result = await fetch(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        query:
          'query Sitemap($page:Int!){socialSitemap(page:$page){total entries{id publishedAt}}}',
        variables: { page },
      }),
    });
    if (!result.ok) throw new Error('API indisponível');
    const data = await result.json();
    const sitemap = data.data?.socialSitemap;
    if (
      data.errors?.length ||
      !sitemap ||
      !Number.isSafeInteger(sitemap.total)
    ) {
      throw new Error('Resposta inválida');
    }
    let xml;
    if (section === 'index') {
      const pages = Math.ceil(sitemap.total / 1000);
      if (pages > 50000) throw new Error('Limite do índice excedido');
      const locations = [origin + '/sitemap-pages.xml'];
      for (let i = 0; i < pages; i++) locations.push(origin + '/sitemaps/' + i);
      xml =
        header +
        '<sitemapindex xmlns="' +
        namespace +
        '">' +
        locations
          .map((loc) => '<sitemap><loc>' + loc + '</loc></sitemap>')
          .join('') +
        '</sitemapindex>';
    } else {
      if (page >= Math.ceil(sitemap.total / 1000))
        return response.status(404).send('Página não encontrada');
      const urls = sitemap.entries
        .filter((entry) => uuid.test(entry.id))
        .flatMap((entry) =>
          ['', '/en', '/es'].map(
            (prefix) =>
              '<url><loc>' +
              origin +
              prefix +
              '/post/' +
              entry.id +
              '</loc></url>',
          ),
        );
      xml =
        header +
        '<urlset xmlns="' +
        namespace +
        '">' +
        urls.join('') +
        '</urlset>';
    }
    response.setHeader('Content-Type', 'application/xml; charset=utf-8');
    response.setHeader(
      'Cache-Control',
      'public, s-maxage=300, stale-while-revalidate=600',
    );
    return response.status(200).send(xml);
  } catch {
    response.setHeader('Cache-Control', 'no-store');
    return response.status(503).send('Serviço temporariamente indisponível');
  }
}

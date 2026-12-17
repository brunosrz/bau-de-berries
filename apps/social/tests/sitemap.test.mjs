import test from 'node:test';
import assert from 'node:assert/strict';
import sitemap from '../api/sitemap.mjs';

function response() {
  return {
    code: 0,
    headers: {},
    body: '',
    status(code) {
      this.code = code;
      return this;
    },
    setHeader(key, value) {
      this.headers[key] = value;
    },
    send(body) {
      this.body = body;
      return this;
    },
  };
}

test('gera índice e páginas apenas com identificadores públicos válidos', async (t) => {
  t.mock.method(globalThis, 'fetch', async () => ({
    ok: true,
    json: async () => ({
      data: {
        socialSitemap: {
          total: 1001,
          entries: [
            { id: '00000000-0000-4000-8000-000000000101' },
            { id: '<script>' },
          ],
        },
      },
    }),
  }));
  const index = response();
  await sitemap({ method: 'GET', url: '/api/sitemap?section=index' }, index);
  assert.equal(index.code, 200);
  assert.match(index.body, /\/sitemaps\/1/);
  const posts = response();
  await sitemap(
    { method: 'GET', url: '/api/sitemap?section=posts&page=0' },
    posts,
  );
  assert.equal(posts.code, 200);
  assert.match(posts.body, /social\.baudeberries\.com\/en\/post\//);
  assert.doesNotMatch(posts.body, /script/);
});
test('rejeita páginas inválidas', async () => {
  const result = response();
  await sitemap(
    { method: 'GET', url: '/api/sitemap?section=posts&page=-1' },
    result,
  );
  assert.equal(result.code, 404);
});

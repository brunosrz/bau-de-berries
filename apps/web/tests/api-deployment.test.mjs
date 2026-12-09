import assert from 'node:assert/strict';
import test from 'node:test';
import { resolveForumApiUrl } from '@baudeberries/api-client/deployment';

test('maps a Vercel pull request preview to its matching API route', () => {
  assert.equal(
    resolveForumApiUrl({ vercelEnvironment: 'preview', pullRequestId: '35' }),
    'https://api-preview.baudeberries.com/pr-35/graphql',
  );
});

test('does not silently build a preview against localhost without a PR ID', () => {
  assert.throws(
    () => resolveForumApiUrl({ vercelEnvironment: 'preview' }),
    /numeric pull request ID/,
  );
  assert.throws(
    () =>
      resolveForumApiUrl({
        vercelEnvironment: 'preview',
        pullRequestId: '35/../36',
      }),
    /numeric pull request ID/,
  );
});

test('keeps production and local API endpoints separate', () => {
  assert.equal(
    resolveForumApiUrl({ vercelEnvironment: 'production' }),
    'https://api.baudeberries.com/graphql',
  );
  assert.equal(
    resolveForumApiUrl({ configuredApiUrl: 'http://127.0.0.1:9000/graphql' }),
    'http://127.0.0.1:9000/graphql',
  );
  assert.equal(resolveForumApiUrl({}), 'http://localhost:8787/graphql');
});

import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import process from 'node:process';

const endpoint = process.env.CLOUDFLARE_WORKER_URL;
if (!endpoint) {
  throw new Error('Set CLOUDFLARE_WORKER_URL to the deployed Worker URL');
}

const graphqlUrl = new URL('/graphql', endpoint).toString();
const origin = 'https://www.baudeberries.com';
const wranglerPath = fileURLToPath(
  new URL('../../node_modules/wrangler/bin/wrangler.js', import.meta.url),
);

async function postGraphql(query, variables) {
  const response = await fetch(graphqlUrl, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Origin: origin },
    body: JSON.stringify({ query, variables }),
  });
  return { response, body: await response.json() };
}

const status = await postGraphql(
  '{ foundationStatus backendCapabilities { api persistence objectStorage } }',
);
if (
  !status.response.ok ||
  status.body.data?.foundationStatus !== 'Baú de Berries API' ||
  status.body.data?.backendCapabilities?.api !== 'graphql' ||
  status.response.headers.get('Cache-Control') !== 'no-store' ||
  status.response.headers.get('X-Content-Type-Options') !== 'nosniff'
) {
  throw new Error('Deployed Worker GraphQL health query failed');
}

const firstPage = await postGraphql(
  '{ backendModules(first: 2) { nodes { name } pageInfo { hasNextPage endCursor } } }',
);
const pageInfo = firstPage.body.data?.backendModules?.pageInfo;
if (
  !firstPage.response.ok ||
  firstPage.body.data?.backendModules?.nodes?.[0]?.name !== 'identity' ||
  !pageInfo?.hasNextPage ||
  !pageInfo.endCursor
) {
  throw new Error('Deployed Worker cursor pagination first page failed');
}

const nextPage = await postGraphql(
  'query($after: String) { backendModules(first: 2, after: $after) { nodes { name } } }',
  { after: pageInfo.endCursor },
);
if (nextPage.body.data?.backendModules?.nodes?.[0]?.name !== 'catalog') {
  throw new Error('Deployed Worker cursor pagination continuation failed');
}

for (const [query, variables] of [
  ['{ backendModules(first: 0) { nodes { name } } }', undefined],
  ['{ backendModules(after: "invalid") { nodes { name } } }', undefined],
]) {
  const invalid = await postGraphql(query, variables);
  if (invalid.body.errors?.[0]?.extensions?.code !== 'INVALID_PAGINATION') {
    throw new Error(
      'Deployed Worker did not return the stable pagination error',
    );
  }
}

const echo = await postGraphql(
  'mutation($value: String!) { echo(value: $value) }',
  {
    value: 'production smoke test',
  },
);
if (echo.body.data?.echo !== 'production smoke test') {
  throw new Error('Deployed Worker GraphQL mutation failed');
}

const oversizedEcho = await postGraphql(
  `mutation { echo(value: "${'x'.repeat(257)}") }`,
);
if (
  oversizedEcho.body.errors?.[0]?.message !== 'valor acima do limite permitido'
) {
  throw new Error('Deployed Worker accepted an oversized mutation');
}

const preflight = await fetch(graphqlUrl, {
  method: 'OPTIONS',
  headers: { Origin: origin, 'Access-Control-Request-Method': 'POST' },
});
if (
  preflight.status !== 204 ||
  preflight.headers.get('Access-Control-Allow-Origin') !== origin
) {
  throw new Error('Deployed Worker CORS preflight failed');
}

const blocked = await fetch(graphqlUrl, {
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    Origin: 'https://untrusted.example',
  },
  body: JSON.stringify({ query: '{ foundationStatus }' }),
});
if (blocked.status !== 403) {
  throw new Error('Deployed Worker accepted an unconfigured CORS origin');
}

const wrongMethod = await fetch(graphqlUrl, { headers: { Origin: origin } });
if (wrongMethod.status !== 405) {
  throw new Error('Deployed Worker accepted a non-POST GraphQL request');
}

const wrongContentType = await fetch(graphqlUrl, {
  method: 'POST',
  headers: { 'Content-Type': 'text/plain', Origin: origin },
  body: '{ foundationStatus }',
});
if (wrongContentType.status !== 415) {
  throw new Error('Deployed Worker accepted a non-JSON GraphQL request');
}

const malformedJson = await fetch(graphqlUrl, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json', Origin: origin },
  body: '{invalid json',
});
if (malformedJson.status !== 400) {
  throw new Error('Deployed Worker accepted malformed JSON');
}

const oversizedBody = await fetch(graphqlUrl, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json', Origin: origin },
  body: JSON.stringify({ query: ' '.repeat(65_537) }),
});
if (oversizedBody.status !== 413) {
  throw new Error('Deployed Worker accepted a GraphQL body over 64 KiB');
}

const complexQuery = `{ ${Array.from(
  { length: 101 },
  (_, index) => `field${index}: foundationStatus`,
).join(' ')} }`;
const tooComplex = await postGraphql(complexQuery);
if (!tooComplex.body.errors?.[0]?.message.toLowerCase().includes('complex')) {
  throw new Error('Deployed Worker accepted a query over the complexity limit');
}

const tempDirectory = await mkdtemp(join(tmpdir(), 'baudeberries-r2-smoke-'));
const uploadPath = join(tempDirectory, 'upload.txt');
const downloadPath = join(tempDirectory, 'download.txt');
const r2ObjectPath = `bau-de-berries-objects/healthchecks/${randomUUID()}.txt`;
const r2Payload = Buffer.from(`baudeberries-r2-smoke:${randomUUID()}`);
let uploadedToR2 = false;
const runWrangler = (args) =>
  execFileSync(
    process.execPath,
    ['--env-file-if-exists=.env', wranglerPath, ...args],
    { cwd: process.cwd(), stdio: 'pipe' },
  );

try {
  await writeFile(uploadPath, r2Payload);
  runWrangler([
    'r2',
    'object',
    'put',
    r2ObjectPath,
    '--remote',
    '--file',
    uploadPath,
    '--content-type',
    'text/plain',
  ]);
  uploadedToR2 = true;
  runWrangler([
    'r2',
    'object',
    'get',
    r2ObjectPath,
    '--remote',
    '--file',
    downloadPath,
  ]);
  const downloaded = await readFile(downloadPath);
  if (!downloaded.equals(r2Payload)) {
    throw new Error('Remote R2 round trip returned different bytes');
  }
} finally {
  if (uploadedToR2) {
    runWrangler([
      'r2',
      'object',
      'delete',
      r2ObjectPath,
      '--remote',
      '--force',
    ]);
  }
  await rm(tempDirectory, { recursive: true, force: true });
}

process.stdout.write(
  'Deployed Worker GraphQL and security checks plus remote R2 round trip passed.\n',
);

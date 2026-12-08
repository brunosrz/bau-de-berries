import { spawn, spawnSync } from 'node:child_process';
import process from 'node:process';

const baseUrl = 'http://127.0.0.1:8787';
const migration = spawnSync(
  process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm',
  [
    'exec',
    'wrangler',
    'd1',
    'migrations',
    'apply',
    'DB',
    '--local',
    '--env',
    'local',
  ],
  { stdio: 'inherit' },
);
if (migration.status !== 0) {
  throw new Error('Local D1 migrations failed');
}
const fixtures = spawnSync(
  process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm',
  [
    'exec',
    'wrangler',
    'd1',
    'execute',
    'DB',
    '--local',
    '--env',
    'local',
    '--command',
    "INSERT OR REPLACE INTO forum_posts (id, title, body_markdown, author_display_name, author_avatar_url, project_url, status, published_at) VALUES ('00000000-0000-4000-8000-000000000001', 'Projeto de teste recente', '**Markdown** recente', 'Pessoa teste', 'https://avatars.example/test.png', 'https://example.com/recent', 'published', '2026-12-08 12:00:00'), ('00000000-0000-4000-8000-000000000002', 'Projeto de teste anterior', 'Conteúdo anterior', 'Pessoa teste', NULL, NULL, 'published', '2026-12-07 12:00:00'), ('00000000-0000-4000-8000-000000000003', 'Rascunho privado', 'Não deve aparecer', 'Pessoa teste', NULL, NULL, 'pending', NULL), ('00000000-0000-4000-8000-000000000004', 'Publicação oculta', 'Não deve aparecer', 'Pessoa teste', NULL, NULL, 'hidden', NULL) ON CONFLICT(id) DO UPDATE SET title=excluded.title, body_markdown=excluded.body_markdown, author_display_name=excluded.author_display_name, author_avatar_url=excluded.author_avatar_url, project_url=excluded.project_url, status=excluded.status, published_at=excluded.published_at",
  ],
  { stdio: 'inherit' },
);
if (fixtures.status !== 0) {
  throw new Error('Local D1 forum fixtures failed');
}
const command = process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm';
const worker = spawn(
  command,
  [
    'exec',
    'wrangler',
    'dev',
    '--env',
    'local',
    '--ip',
    '127.0.0.1',
    '--port',
    '8787',
    '--local',
  ],
  { stdio: ['ignore', 'pipe', 'pipe'], detached: process.platform !== 'win32' },
);

let workerOutput = '';
for (const stream of [worker.stdout, worker.stderr]) {
  stream?.on('data', (chunk) => {
    workerOutput = `${workerOutput}${chunk}`.slice(-8_000);
  });
}

function stopWorker() {
  if (worker.pid && worker.exitCode === null && worker.signalCode === null) {
    if (process.platform === 'win32') worker.kill('SIGTERM');
    else process.kill(-worker.pid, 'SIGTERM');
  }
}

async function getJson(path) {
  const response = await fetch(`${baseUrl}${path}`);
  const body = await response.json();
  if (!response.ok) {
    throw new Error(
      `${path} returned ${response.status}: ${JSON.stringify(body)}\n${workerOutput}`,
    );
  }
  return body;
}

async function main() {
  const deadline = Date.now() + 90_000;
  let ready = false;
  while (
    Date.now() < deadline &&
    worker.exitCode === null &&
    worker.signalCode === null
  ) {
    try {
      const response = await fetch(`${baseUrl}/graphql`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ query: '{ foundationStatus }' }),
      });
      if (response.ok) {
        ready = true;
        break;
      }
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  }
  if (!ready) {
    throw new Error(
      `Local Wrangler Worker did not become ready.\n${workerOutput}`,
    );
  }
  const forbiddenBindings = [
    'CLOUDFLARE_ACCOUNT_ID',
    'CLOUDFLARE_API_TOKEN',
    'R2_ACCESS_KEY_ID',
    'R2_SECRET_ACCESS_KEY',
    'VITE_GA_MEASUREMENT_ID',
  ];
  if (forbiddenBindings.some((name) => workerOutput.includes(`env.${name}`))) {
    throw new Error('A local .env value was exposed as a Worker binding');
  }

  const bindings = await getJson('/__local/bindings');
  if (!bindings.d1_migration || !bindings.r2_round_trip) {
    throw new Error('D1 migration or R2 round trip failed');
  }
  const operations = await getJson('/__local/operations');
  if (!operations.passed)
    throw new Error('D1 operation contract checks failed');

  const queryResponse = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query: '{ backendCapabilities { api persistence objectStorage } }',
    }),
  });
  const query = await queryResponse.json();
  if (query.data?.backendCapabilities?.api !== 'graphql') {
    throw new Error('GraphQL capability query failed');
  }

  const forumPageResponse = await fetch(`${baseUrl}/forum/posts?first=1`);
  const forumPage = await forumPageResponse.json();
  const forumFirst = forumPage;
  if (
    forumFirst?.nodes?.length !== 1 ||
    forumFirst.nodes[0].id !== '00000000-0000-4000-8000-000000000001' ||
    forumFirst.nodes[0].authorAvatarUrl !==
      'https://avatars.example/test.png' ||
    !forumFirst.pageInfo.hasNextPage ||
    !forumFirst.pageInfo.endCursor
  ) {
    throw new Error(
      `Public forum first page or profile fields failed: ${JSON.stringify(forumPage)}`,
    );
  }
  const forumNextResponse = await fetch(
    `${baseUrl}/forum/posts?first=1&after=${encodeURIComponent(forumFirst.pageInfo.endCursor)}`,
  );
  const forumNext = await forumNextResponse.json();
  if (
    forumNext?.nodes?.[0]?.id !== '00000000-0000-4000-8000-000000000002' ||
    forumNext.pageInfo.hasNextPage
  ) {
    throw new Error('Public forum cursor continuation failed');
  }
  const invalidForumPage = await fetch(`${baseUrl}/forum/posts?first=0`);
  const invalidForumPageBody = await invalidForumPage.json();
  if (
    invalidForumPage.status !== 400 ||
    invalidForumPageBody.code !== 'INVALID_PAGINATION'
  ) {
    throw new Error('Forum accepted invalid page size');
  }
  const invalidForumCursor = await fetch(
    `${baseUrl}/forum/posts?after=invalid`,
  );
  const invalidForumCursorBody = await invalidForumCursor.json();
  if (
    invalidForumCursor.status !== 400 ||
    invalidForumCursorBody.code !== 'INVALID_PAGINATION'
  ) {
    throw new Error('Forum accepted invalid cursor');
  }

  const mutationResponse = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query: 'mutation Echo($value: String!) { echo(value: $value) }',
      variables: { value: 'local smoke test' },
    }),
  });
  const mutation = await mutationResponse.json();
  if (mutation.data?.echo !== 'local smoke test') {
    throw new Error('GraphQL echo mutation failed');
  }

  const paginatedResponse = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query:
        '{ backendModules(first: 2) { nodes { name } pageInfo { hasNextPage endCursor } } }',
    }),
  });
  const firstPage = await paginatedResponse.json();
  const firstPageInfo = firstPage.data?.backendModules?.pageInfo;
  if (
    firstPage.data?.backendModules?.nodes?.length !== 2 ||
    firstPage.data.backendModules.nodes[0].name !== 'identity' ||
    !firstPageInfo?.hasNextPage ||
    !firstPageInfo.endCursor
  ) {
    throw new Error('GraphQL cursor pagination first page failed');
  }
  const nextPageResponse = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query:
        'query($after: String) { backendModules(first: 2, after: $after) { nodes { name } pageInfo { hasNextPage } } }',
      variables: { after: firstPageInfo.endCursor },
    }),
  });
  const nextPage = await nextPageResponse.json();
  if (
    nextPage.data?.backendModules?.nodes?.[0]?.name !== 'catalog' ||
    nextPage.errors?.length
  ) {
    throw new Error('GraphQL cursor pagination continuation failed');
  }

  const invalidPagination = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query: '{ backendModules(first: 0) { nodes { name } } }',
    }),
  });
  const invalidPaginationBody = await invalidPagination.json();
  if (
    invalidPaginationBody.errors?.[0]?.extensions?.code !== 'INVALID_PAGINATION'
  ) {
    throw new Error(
      'GraphQL accepted an invalid page size or returned an unstable error',
    );
  }

  const invalidCursor = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query: '{ backendModules(after: "invalid") { nodes { name } } }',
    }),
  });
  const invalidCursorBody = await invalidCursor.json();
  if (
    invalidCursorBody.errors?.[0]?.extensions?.code !== 'INVALID_PAGINATION'
  ) {
    throw new Error(
      'GraphQL accepted an invalid cursor or returned an unstable error',
    );
  }

  const oversizedMutation = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query: `mutation { echo(value: "${'x'.repeat(257)}") }`,
    }),
  });
  const oversizedMutationBody = await oversizedMutation.json();
  if (
    oversizedMutationBody.errors?.[0]?.message !==
    'valor acima do limite permitido'
  ) {
    throw new Error('GraphQL accepted a mutation above its input limit');
  }

  const allowedOrigin = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Origin: 'http://localhost:5173',
    },
    body: JSON.stringify({ query: '{ foundationStatus }' }),
  });
  if (
    allowedOrigin.status !== 200 ||
    allowedOrigin.headers.get('Access-Control-Allow-Origin') !==
      'http://localhost:5173'
  ) {
    throw new Error('Configured GraphQL CORS origin was rejected');
  }

  const preflight = await fetch(`${baseUrl}/graphql`, {
    method: 'OPTIONS',
    headers: {
      Origin: 'http://localhost:5173',
      'Access-Control-Request-Method': 'POST',
    },
  });
  if (
    preflight.status !== 204 ||
    preflight.headers.get('Access-Control-Allow-Methods') !== 'POST, OPTIONS'
  ) {
    throw new Error('GraphQL CORS preflight failed');
  }

  const blockedOrigin = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Origin: 'https://untrusted.example',
    },
    body: JSON.stringify({ query: '{ foundationStatus }' }),
  });
  if (blockedOrigin.status !== 403) {
    throw new Error('Unconfigured GraphQL CORS origin was accepted');
  }

  const invalidJson = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: '{invalid json',
  });
  if (invalidJson.status !== 400) {
    throw new Error('GraphQL accepted malformed JSON');
  }

  const wrongMethod = await fetch(`${baseUrl}/graphql`);
  if (wrongMethod.status !== 405) {
    throw new Error('GraphQL accepted a method other than POST');
  }

  const wrongContentType = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'text/plain' },
    body: '{ foundationStatus }',
  });
  if (wrongContentType.status !== 415) {
    throw new Error('GraphQL accepted a non-JSON payload');
  }

  const oversizedBody = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ query: ' '.repeat(65_537) }),
  });
  if (oversizedBody.status !== 413) {
    throw new Error('GraphQL accepted a body above its configured limit');
  }

  process.stdout.write(
    'Local Worker, GraphQL guards, D1 migration/batch/idempotency, and R2 checks passed.\n',
  );
}

try {
  await main();
} finally {
  stopWorker();
}

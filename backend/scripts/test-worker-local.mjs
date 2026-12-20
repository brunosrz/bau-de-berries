import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import {
  createHash,
  createHmac,
  createPublicKey,
  createPrivateKey,
  createECDH,
  ECDH,
  verify,
  generateKeyPairSync,
  sign,
  randomUUID,
} from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { createServer } from 'node:net';
import { join } from 'node:path';
import process from 'node:process';
import { probeBlueskyContracts } from './probe-bluesky-contracts.mjs';
import { testWorkerOutbound } from './test-worker-outbound.mjs';
import { testWorkerDelivery } from './test-worker-delivery.mjs';
import { testWorkerOAuth } from './test-worker-oauth.mjs';
import { testWorkerSpaceSync } from './test-worker-space-sync.mjs';
import { testWorkerPlc } from './test-worker-plc.mjs';

// Each integration run owns its own port, including concurrent coverage runs.
async function availablePort() {
  const server = createServer();
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });
  const port = server.address().port;
  await new Promise((resolve, reject) =>
    server.close((error) => (error ? reject(error) : resolve())),
  );
  return port;
}
const testPort = Number(
  process.env.WORKER_TEST_PORT ?? (await availablePort()),
);
if (!Number.isInteger(testPort) || testPort < 1024 || testPort > 65535) {
  throw new Error('WORKER_TEST_PORT must be a valid TCP port');
}
const baseUrl = `http://127.0.0.1:${testPort}`;
// A Worker isolate can be replaced during a long integration run. Collect
// profiles throughout the run so coverage from earlier isolates is retained.
const coverageEnabled = process.env.BAU_WASM_COVERAGE === '1';
const coverageDirectory = coverageEnabled
  ? await mkdtemp(join(tmpdir(), 'bau-worker-profiles-'))
  : undefined;
const profiles = [];
const originalFetch = globalThis.fetch;
let requestCount = 0;
async function captureWorkerProfile() {
  const response = await originalFetch(`${baseUrl}/__local/coverage`);
  if (!response.ok)
    throw new Error(`Worker coverage returned ${response.status}`);
  await saveWorkerProfile(Buffer.from(await response.arrayBuffer()));
}
async function saveWorkerProfile(profile) {
  if (
    profile.length < 152 ||
    profile.readBigUInt64LE(0) !== 0xff6c70726f665281n
  ) {
    throw new Error('Invalid Worker coverage profile');
  }
  const path = join(coverageDirectory, `${profiles.length}.profraw`);
  await writeFile(path, profile);
  profiles.push(path);
}
if (coverageEnabled) {
  globalThis.fetch = async (...args) => {
    const response = await originalFetch(...args);
    const address = typeof args[0] === 'string' ? args[0] : args[0]?.url;
    if (
      address?.startsWith(baseUrl) &&
      (++requestCount % 20 === 0 ||
        address.endsWith('/__local/operations') ||
        address.endsWith('/__local/bindings'))
    ) {
      await captureWorkerProfile();
    }
    return response;
  };
}
const persistDirectory = await mkdtemp(join(tmpdir(), 'bau-social-worker-'));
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
    '--persist-to',
    persistDirectory,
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
    '--persist-to',
    persistDirectory,
    '--command',
    "INSERT OR REPLACE INTO forum_posts (id, title, body_markdown, author_display_name, author_avatar_url, project_url, status, published_at) VALUES ('00000000-0000-4000-8000-000000000001', 'Projeto de teste recente', '**Markdown** recente', 'Pessoa teste', 'https://avatars.example/test.png', 'https://example.com/recent', 'published', '2026-12-08 12:00:00'), ('00000000-0000-4000-8000-000000000002', 'Projeto de teste anterior', 'Conteúdo anterior', 'Pessoa teste', NULL, NULL, 'published', '2026-12-07 12:00:00'), ('00000000-0000-4000-8000-000000000003', 'Rascunho privado', 'Não deve aparecer', 'Pessoa teste', NULL, NULL, 'pending', NULL), ('00000000-0000-4000-8000-000000000004', 'Publicação oculta', 'Não deve aparecer', 'Pessoa teste', NULL, NULL, 'hidden', NULL) ON CONFLICT(id) DO UPDATE SET title=excluded.title, body_markdown=excluded.body_markdown, author_display_name=excluded.author_display_name, author_avatar_url=excluded.author_avatar_url, project_url=excluded.project_url, status=excluded.status, published_at=excluded.published_at; INSERT OR REPLACE INTO store_games (id, title, title_key, genre, price_minor, rating_centi, description, image_url, hero_image, status) VALUES (99001, 'Jogo de teste da loja', 'jogo de teste da loja', 'Aventura, Indie', 1299, 450, 'Jogo de teste para validar a API da loja.', 'https://example.test/game.png', 'https://example.test/hero.png', 'published'), (99002, 'Jogo concorrente A', 'jogo concorrente a', 'Aventura', 199, 400, 'Teste de concorrência.', 'https://example.test/a.png', 'https://example.test/a-hero.png', 'published'), (99003, 'Jogo concorrente B', 'jogo concorrente b', 'Aventura', 199, 400, 'Teste de concorrência.', 'https://example.test/b.png', 'https://example.test/b-hero.png', 'published')",
  ],
  { stdio: 'inherit' },
);
if (fixtures.status !== 0) {
  throw new Error('Local D1 social fixtures failed');
}
const expiredEmailTokenHash = createHash('sha256')
  .update('expired-email-confirmation-token-for-regression')
  .digest('hex');
const expiredEmailToken = spawnSync(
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
    '--persist-to',
    persistDirectory,
    '--command',
    `INSERT INTO forum_email_tokens (token_hash, email, display_name, expires_at) VALUES ('${expiredEmailTokenHash}', 'expired@example.com', 'Conta Expirada', datetime('now', '-1 minute'))`,
  ],
  { stdio: 'ignore' },
);
if (expiredEmailToken.status !== 0) {
  throw new Error('Could not seed an expired email confirmation token');
}
// Projection fixture represents a separately verified remote repository.
const remoteFixture = spawnSync(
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
    '--persist-to',
    persistDirectory,
    '--command',
    `INSERT INTO atproto_video_garbage(object_key,delete_after) VALUES ('test-expired-object',datetime('now','-1 day')),('test-future-object',datetime('now','+1 day'));
  INSERT INTO atproto_federated_repos(did,pds,rev,commit_cid,indexed_at) VALUES ('did:plc:abcdefghijklmnopqrstuvwx','https://pds.example.com','3jzfcijpj2z2a','bafytest','2026-12-01T00:00:00.000Z');
  INSERT INTO atproto_federated_repos(did,pds,rev,commit_cid,indexed_at) VALUES ('did:plc:bcdefghijklmnopqrstuvwxy','https://pds.example.com','3jzfcijpj2z2b','bafytest2','2026-12-01T00:00:00.000Z');
  INSERT INTO atproto_federated_records(did,collection,rkey,cid,value_json) VALUES
  ('did:plc:abcdefghijklmnopqrstuvwx','site.standard.publication','pub','bafyreihdwdcefgh4dqkjv67uzcmw7ojee6xedzdetojuzjevtenxquvy','{"$type":"site.standard.publication","url":"https://example.com/blog","name":"Publication"}'),
  ('did:plc:abcdefghijklmnopqrstuvwx','site.standard.document','doc','bafyreihdwdcefgh4dqkjv67uzcmw7ojee6xedzdetojuzjevtenxquvy','{"$type":"site.standard.document","site":"at://did:plc:abcdefghijklmnopqrstuvwx/site.standard.publication/pub","path":"/article","title":"Article","publishedAt":"2026-12-01T00:00:00Z"}'),
  ('did:plc:abcdefghijklmnopqrstuvwx','place.stream.livestream','live','bafylive','{"$type":"place.stream.livestream","title":"Stream","createdAt":"2026-01-01T00:00:00Z","canonicalUrl":"https://example.com/live"}'),
  ('did:plc:abcdefghijklmnopqrstuvwx','app.bsky.actor.profile','self','bafyprofile','{"$type":"app.bsky.actor.profile","displayName":"Remote Tester"}'),
  ('did:plc:abcdefghijklmnopqrstuvwx','app.bsky.feed.post','abc','bafypost','{"$type":"app.bsky.feed.post","text":"Remote post","createdAt":"2026-12-01T00:00:00.000Z"}'),
  ('did:plc:bcdefghijklmnopqrstuvwxy','app.bsky.actor.profile','self','bafyprofile2','{"$type":"app.bsky.actor.profile","displayName":"Remote Follower"}'),
  ('did:plc:bcdefghijklmnopqrstuvwxy','app.bsky.feed.like','abc','bafylike','{"$type":"app.bsky.feed.like","subject":{"uri":"at://did:plc:abcdefghijklmnopqrstuvwx/app.bsky.feed.post/abc","cid":"bafypost"},"createdAt":"2026-12-01T00:00:00.000Z"}'),
  ('did:plc:bcdefghijklmnopqrstuvwxy','app.bsky.feed.repost','abc','bafyrepost','{"$type":"app.bsky.feed.repost","subject":{"uri":"at://did:plc:abcdefghijklmnopqrstuvwx/app.bsky.feed.post/abc","cid":"bafypost"},"createdAt":"2026-12-01T00:00:00.000Z"}'),
  ('did:plc:bcdefghijklmnopqrstuvwxy','app.bsky.graph.follow','abc','bafyfollow','{"$type":"app.bsky.graph.follow","subject":"did:plc:abcdefghijklmnopqrstuvwx","createdAt":"2026-12-01T00:00:00.000Z"}');`,
  ],
  { stdio: 'ignore' },
);
if (remoteFixture.status !== 0)
  throw new Error('Remote projection fixture failed');
const command = process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm';
const worker = spawn(
  command,
  [
    'exec',
    'wrangler',
    'dev',
    '--test-scheduled',
    '--env',
    'local',
    '--ip',
    '127.0.0.1',
    '--port',
    String(testPort),
    '--persist-to',
    persistDirectory,
    '--local',
    '--var',
    'OZONE_EXTERNAL_PUSH_ENABLED:true',
    '--var',
    'SITE_ADMIN_EMAIL:admin@example.test',
    '--var',
    'CONTACT_HASH_SECRET:local-contact-test-secret-at-least-32-bytes',
    // Local-only credentials exercise upload validation and storage. Tests do
    // not submit valid videos to the external Stream service.
    '--var',
    'ATPROTO_STREAM_ACCOUNT_ID:00000000000000000000000000000000',
    '--var',
    'ATPROTO_STREAM_API_TOKEN:local-test-token',
    '--var',
    'AUTH_COOKIE_DOMAIN:baudeberries.com',
    '--var',
    `PUBLIC_API_URL:http://127.0.0.1:${testPort}`,
    '--var',
    'PUBLIC_SITE_URL:http://localhost:5173',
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
// A detached Wrangler process must also be stopped if the runner is interrupted.
process.once('exit', stopWorker);
for (const signal of ['SIGINT', 'SIGTERM']) {
  process.once(signal, () => {
    stopWorker();
    process.exit(signal === 'SIGINT' ? 130 : 143);
  });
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

async function jsonRequest(path, body, { cookie, csrfToken } = {}) {
  const headers = {
    'Content-Type': 'application/json',
    Origin: 'http://localhost:5173',
  };
  if (cookie) headers.Cookie = cookie;
  if (csrfToken) headers['X-CSRF-Token'] = csrfToken;
  const response = await fetch(`${baseUrl}${path}`, {
    method: 'POST',
    headers,
    body: JSON.stringify(body),
  });
  const text = await response.text();
  let parsed;
  try {
    parsed = JSON.parse(text);
  } catch {
    parsed = { error: text };
  }
  return { response, body: parsed };
}

async function accountRequest(
  path,
  { method = 'GET', cookie, csrfToken, payload } = {},
) {
  const headers = { Origin: 'http://localhost:5173' };
  if (payload !== undefined) headers['Content-Type'] = 'application/json';
  if (cookie) headers.Cookie = cookie;
  if (csrfToken) headers['X-CSRF-Token'] = csrfToken;
  const response = await fetch(`${baseUrl}${path}`, {
    method,
    headers,
    body: payload === undefined ? undefined : JSON.stringify(payload),
  });
  const text = await response.text();
  let body = null;
  try {
    body = text ? JSON.parse(text) : null;
  } catch {
    body = { error: text };
  }
  return { response, body };
}

async function xrpcRequest(path, { method = 'GET', payload, token } = {}) {
  const headers = { Origin: 'http://localhost:5173' };
  if (payload !== undefined) headers['Content-Type'] = 'application/json';
  if (token) headers.Authorization = `Bearer ${token}`;
  const response = await fetch(`${baseUrl}${path}`, {
    method,
    headers,
    body: payload === undefined ? undefined : JSON.stringify(payload),
  });
  const text = await response.text();
  let body = null;
  try {
    body = text ? JSON.parse(text) : null;
  } catch {
    body = { error: text };
  }
  return { response, body };
}

async function storeRequest(
  path,
  {
    method = 'GET',
    cookie,
    csrfToken,
    payload,
    csrf = true,
    idempotencyKey,
  } = {},
) {
  const headers = {
    Origin: 'http://localhost:5176',
    Accept: 'application/json',
  };
  if (payload !== undefined) headers['Content-Type'] = 'application/json';
  if (cookie) headers.Cookie = cookie;
  if (csrf && csrfToken) headers['X-CSRF-Token'] = csrfToken;
  if (idempotencyKey) headers['Idempotency-Key'] = idempotencyKey;
  const response = await fetch(`${baseUrl}${path}`, {
    method,
    headers,
    body: payload === undefined ? undefined : JSON.stringify(payload),
  });
  const text = await response.text();
  let body = null;
  try {
    body = text ? JSON.parse(text) : null;
  } catch {
    body = { error: text };
  }
  return { response, body };
}

async function main() {
  const deadline = Date.now() + 300_000;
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
  const remoteDid = 'did:plc:abcdefghijklmnopqrstuvwx';
  const crawlPath = '/xrpc/com.atproto.sync.requestCrawl';
  const crawlMethod = await xrpcRequest(crawlPath);
  const crawlInvalid = await Promise.all(
    ['localhost', '127.0.0.1', 'https://example.com', 'EXAMPLE.com'].map(
      (hostname) =>
        xrpcRequest(crawlPath, { method: 'POST', payload: { hostname } }),
    ),
  );
  const crawlAccepted = await xrpcRequest(crawlPath, {
    method: 'POST',
    payload: { hostname: 'pds.example.com' },
  });
  const crawlRepeated = await xrpcRequest(crawlPath, {
    method: 'POST',
    payload: { hostname: 'pds.example.com' },
  });
  const crawlOversized = await xrpcRequest(crawlPath, {
    method: 'POST',
    payload: { hostname: 'pds.example.com', padding: 'x'.repeat(4096) },
  });
  if (
    crawlMethod.response.status !== 405 ||
    crawlInvalid.some((result) => result.response.status !== 400) ||
    !crawlAccepted.response.ok ||
    !crawlRepeated.response.ok ||
    crawlOversized.response.status !== 400
  ) {
    throw new Error('Relay crawl validation failed');
  }
  const upstreamHosts = await xrpcRequest(
    '/xrpc/com.atproto.sync.listHosts?limit=1',
  );
  const upstreamHost = await xrpcRequest(
    '/xrpc/com.atproto.sync.getHostStatus?hostname=pds.example.com',
  );
  const unknownHost = await xrpcRequest(
    '/xrpc/com.atproto.sync.getHostStatus?hostname=unknown.example.com',
  );
  if (
    upstreamHosts.response.status !== 200 ||
    upstreamHosts.body.hosts?.[0]?.hostname !== 'pds.example.com' ||
    upstreamHost.body.accountCount !== 2 ||
    unknownHost.body.error !== 'HostNotFound'
  )
    throw new Error(
      'Upstream host inventory failed: ' +
        JSON.stringify([
          upstreamHosts.body,
          upstreamHost.body,
          unknownHost.body,
        ]),
    );
  const remoteUri = `at://${remoteDid}/app.bsky.feed.post/abc`;
  const remoteProfile = await xrpcRequest(
    `/xrpc/app.bsky.actor.getProfile?${new URLSearchParams({ actor: remoteDid })}`,
  );
  const remoteFeed = await xrpcRequest(
    `/xrpc/app.bsky.feed.getAuthorFeed?${new URLSearchParams({ actor: remoteDid })}`,
  );
  const remoteFollowers = await xrpcRequest(
    '/xrpc/app.bsky.graph.getFollowers?' +
      new URLSearchParams({ actor: remoteDid }),
  );
  const remoteFollows = await xrpcRequest(
    '/xrpc/app.bsky.graph.getFollows?' +
      new URLSearchParams({ actor: 'did:plc:bcdefghijklmnopqrstuvwxy' }),
  );
  const remoteRelationships = await xrpcRequest(
    '/xrpc/app.bsky.graph.getRelationships?' +
      new URLSearchParams({
        actor: 'did:plc:bcdefghijklmnopqrstuvwxy',
        others: remoteDid,
      }),
  );
  if (
    remoteRelationships.body.relationships?.[0]?.following !==
    'at://did:plc:bcdefghijklmnopqrstuvwxy/app.bsky.graph.follow/abc'
  ) {
    throw new Error(
      'Federated relationships failed: ' +
        JSON.stringify(remoteRelationships.body),
    );
  }
  if (
    remoteFollowers.body.followers?.[0]?.did !==
      'did:plc:bcdefghijklmnopqrstuvwxy' ||
    remoteFollows.body.follows?.[0]?.did !== remoteDid
  ) {
    throw new Error(
      'Federated graph failed: ' +
        JSON.stringify([remoteFollowers.body, remoteFollows.body]),
    );
  }
  const remoteCounts = await xrpcRequest(
    '/xrpc/app.bsky.feed.getPosts?' + new URLSearchParams({ uris: remoteUri }),
  );
  if (
    remoteCounts.body.posts?.[0]?.likeCount !== 1 ||
    remoteCounts.body.posts?.[0]?.repostCount !== 1
  ) {
    throw new Error(
      'Federated post counts failed: ' + JSON.stringify(remoteCounts.body),
    );
  }
  const remoteLikes = await xrpcRequest(
    '/xrpc/app.bsky.feed.getLikes?' + new URLSearchParams({ uri: remoteUri }),
  );
  const remoteReposts = await xrpcRequest(
    '/xrpc/app.bsky.feed.getRepostedBy?' +
      new URLSearchParams({ uri: remoteUri }),
  );
  const wrongCidLikes = await xrpcRequest(
    '/xrpc/app.bsky.feed.getLikes?' +
      new URLSearchParams({ uri: remoteUri, cid: 'different' }),
  );
  if (
    remoteLikes.response.status !== 200 ||
    remoteLikes.body.likes?.[0]?.actor?.did !==
      'did:plc:bcdefghijklmnopqrstuvwxy' ||
    remoteReposts.response.status !== 200 ||
    remoteReposts.body.repostedBy?.[0]?.did !==
      'did:plc:bcdefghijklmnopqrstuvwxy' ||
    wrongCidLikes.body.likes?.length !== 0
  ) {
    throw new Error(
      'Federated engagement failed: ' +
        JSON.stringify([
          remoteLikes.body,
          remoteReposts.body,
          wrongCidLikes.body,
        ]),
    );
  }
  const remoteSearch = await xrpcRequest(
    '/xrpc/app.bsky.feed.searchPosts?' +
      new URLSearchParams({ q: 'Remote post' }),
  );
  const remoteSearchV2 = await xrpcRequest(
    '/xrpc/app.bsky.feed.searchPostsV2?' +
      new URLSearchParams({ query: 'Remote post', authors: remoteDid }),
  );
  const remoteSkeleton = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.searchPostsSkeleton?' +
      new URLSearchParams({ q: 'Remote post' }),
  );
  if (
    remoteSearch.body.posts?.[0]?.uri !== remoteUri ||
    remoteSearchV2.body.posts?.[0]?.uri !== remoteUri ||
    remoteSkeleton.body.posts?.[0]?.uri !== remoteUri
  ) {
    throw new Error(
      'Federated search failed: ' +
        JSON.stringify([
          remoteSearch.body,
          remoteSearchV2.body,
          remoteSkeleton.body,
        ]),
    );
  }
  const remotePosts = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPosts?${new URLSearchParams({ uris: remoteUri })}`,
  );
  if (
    remoteProfile.body.displayName !== 'Remote Tester' ||
    remoteFeed.body.feed?.[0]?.post?.uri !== remoteUri ||
    remotePosts.body.posts?.[0]?.record?.text !== 'Remote post'
  )
    throw new Error('Remote AppView projection failed');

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

  const provisioning = await fetch(
    `${baseUrl}/internal/atproto/plc/provision`,
    {
      method: 'POST',
    },
  );
  if (provisioning.status !== 503)
    throw new Error('PLC provisioning must be disabled locally');

  for (const method of [
    'requestPlcOperationSignature',
    'signPlcOperation',
    'submitPlcOperation',
  ]) {
    const response = await fetch(
      `${baseUrl}/xrpc/com.atproto.identity.${method}`,
      {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: '{}',
      },
    );
    if (response.status !== 503)
      throw new Error('PLC operations must be disabled locally');
  }

  const pdsSignup = {
    handle: 'pds-test.social.baudeberries.com',
    email: 'pds-signup@example.test',
    password: 'A-strong-pds-test-password-2026',
    displayName: 'PDS Test',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
  };
  // Reject malformed registration before creating accounts or reserving handles.
  for (const [changes, status, error] of [
    [{ handle: 'admin.social.baudeberries.com' }, 400, 'InvalidHandle'],
    [{ handle: 'Bad.social.baudeberries.com' }, 400, 'InvalidHandle'],
    [{ email: 'invalid' }, 400, 'InvalidEmail'],
    [{ password: 'short' }, 400, 'InvalidPassword'],
    [{ password: 'long-password-with-\n-control' }, 400, 'InvalidPassword'],
    [{ did: 'did:plc:abcdefghijklmnopqrstuvwx' }, 400, 'InvalidOperation'],
    [{ recoveryKey: 'did:key:invalid' }, 400, 'InvalidOperation'],
    [{ inviteCode: '' }, 400, 'InvalidInviteCode'],
    [{ inviteCode: 'x'.repeat(257) }, 400, 'InvalidInviteCode'],
    [{ inviteCode: 'unknown-invite' }, 400, 'InvalidInviteCode'],
    [{ ageConfirmed: false }, 400, 'TermsAndAgeConfirmationRequired'],
    [{ termsAccepted: false }, 400, 'TermsAndAgeConfirmationRequired'],
    [{ termsVersion: 'old' }, 400, 'TermsAndAgeConfirmationRequired'],
  ]) {
    const result = await xrpcRequest('/xrpc/com.atproto.server.createAccount', {
      method: 'POST',
      payload: { ...pdsSignup, ...changes },
    });
    if (result.response.status !== status || result.body.error !== error)
      throw new Error(
        'PDS signup guard: ' +
          JSON.stringify({
            changes,
            status: result.response.status,
            body: result.body,
          }),
      );
  }
  const malformedSignup = await fetch(
    baseUrl + '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      headers: {
        Origin: 'http://localhost:5173',
        'Content-Type': 'application/json',
      },
      body: '{',
    },
  );
  if (malformedSignup.status !== 400)
    throw new Error('Malformed PDS signup accepted');
  const largeSignup = await xrpcRequest(
    '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      payload: { ...pdsSignup, displayName: 'x'.repeat(4096) },
    },
  );
  if (largeSignup.response.status !== 413)
    throw new Error('Oversized PDS signup accepted');
  const forbiddenSignup = await fetch(
    baseUrl + '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      headers: { Origin: 'https://attacker.example' },
      body: '{}',
    },
  );
  if (forbiddenSignup.status !== 403)
    throw new Error('Untrusted PDS origin accepted');
  const signupStart = await xrpcRequest(
    '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      payload: pdsSignup,
    },
  );
  if (
    signupStart.body.error !== 'EmailVerificationRequired' ||
    !signupStart.body.localVerifyUrl
  ) {
    throw new Error(
      'PDS signup did not request email verification: ' +
        JSON.stringify(signupStart.body),
    );
  }
  for (const [changes, status, error] of [
    [
      { password: 'A-different-strong-password-2026' },
      401,
      'AuthenticationRequired',
    ],
    [
      { handle: 'other-pds.social.baudeberries.com' },
      409,
      'AccountAlreadyExists',
    ],
    [{}, 400, 'EmailVerificationRequired'],
  ]) {
    const retry = await xrpcRequest('/xrpc/com.atproto.server.createAccount', {
      method: 'POST',
      payload: { ...pdsSignup, ...changes },
    });
    if (retry.response.status !== status || retry.body.error !== error)
      throw new Error(
        'Pending PDS signup retry: ' +
          JSON.stringify([retry.response.status, retry.body]),
      );
  }
  const pendingLogin = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: { identifier: pdsSignup.email, password: pdsSignup.password },
    },
  );
  if (pendingLogin.response.status !== 403)
    throw new Error('Unverified PDS account could log in');
  await fetch(signupStart.body.localVerifyUrl, { redirect: 'manual' });
  const signupComplete = await xrpcRequest(
    '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      payload: pdsSignup,
    },
  );
  if (
    signupComplete.response.status !== 200 ||
    !signupComplete.body.accessJwt ||
    signupComplete.body.handle !== pdsSignup.handle
  ) {
    throw new Error(
      'PDS signup completion failed: ' + JSON.stringify(signupComplete.body),
    );
  }

  const bindings = await getJson('/__local/bindings');
  if (
    !bindings.d1_migration ||
    !bindings.r2_round_trip ||
    !bindings.relay_binding
  ) {
    throw new Error('D1, R2 or relay binding verification failed');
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

  const socialPageResponse = await fetch(`${baseUrl}/social/posts?first=1`);
  const socialPage = await socialPageResponse.json();
  const socialFirst = socialPage;
  if (
    socialFirst?.nodes?.length !== 1 ||
    socialFirst.nodes[0].id !== '00000000-0000-4000-8000-000000000001' ||
    socialFirst.nodes[0].authorAvatarUrl !==
      'https://avatars.example/test.png' ||
    socialFirst.nodes[0].reactionCount !== 0 ||
    socialFirst.nodes[0].replyCount !== 0 ||
    socialFirst.nodes[0].repostCount !== 0 ||
    socialFirst.nodes[0].viewerReaction !== null ||
    socialFirst.nodes[0].viewerHasBookmarked !== false ||
    socialFirst.nodes[0].quotePostId !== null ||
    !socialFirst.pageInfo.hasNextPage ||
    !socialFirst.pageInfo.endCursor
  ) {
    throw new Error(
      `Public social first page or profile fields failed: ${JSON.stringify(socialPage)}`,
    );
  }
  const removedForumPage = await fetch(`${baseUrl}/forum/posts?first=1`);
  if (removedForumPage.status !== 404) {
    throw new Error('Removed /forum API path must return 404');
  }
  const searchResponse = await fetch(
    `${baseUrl}/social/posts?q=${encodeURIComponent('recente')}`,
  );
  const searchPage = await searchResponse.json();
  if (
    searchResponse.status !== 200 ||
    searchPage.nodes.length !== 1 ||
    searchPage.nodes[0].id !== '00000000-0000-4000-8000-000000000001'
  ) {
    throw new Error(
      `Social search did not find a public title/body match: ${JSON.stringify(searchPage)}`,
    );
  }
  const hiddenSearchResponse = await fetch(
    `${baseUrl}/social/posts?q=${encodeURIComponent('oculta')}`,
  );
  const hiddenSearchPage = await hiddenSearchResponse.json();
  if (hiddenSearchPage.nodes.length !== 0) {
    throw new Error('Social search exposed a hidden post');
  }
  const tooShortSearch = await fetch(`${baseUrl}/social/posts?q=x`);
  if (tooShortSearch.status !== 400) {
    throw new Error('Social search accepted a one-character query');
  }
  const socialNextResponse = await fetch(
    `${baseUrl}/social/posts?first=1&after=${encodeURIComponent(socialFirst.pageInfo.endCursor)}`,
  );
  const socialNext = await socialNextResponse.json();
  if (
    socialNext?.nodes?.[0]?.id !== '00000000-0000-4000-8000-000000000002' ||
    socialNext.pageInfo.hasNextPage
  ) {
    throw new Error('Public social cursor continuation failed');
  }
  const invalidSocialPage = await fetch(`${baseUrl}/social/posts?first=0`);
  const invalidSocialPageBody = await invalidSocialPage.json();
  if (
    invalidSocialPage.status !== 400 ||
    invalidSocialPageBody.code !== 'INVALID_PAGINATION'
  ) {
    throw new Error('Social accepted invalid page size');
  }
  const invalidSocialCursor = await fetch(
    `${baseUrl}/social/posts?after=invalid`,
  );
  const invalidSocialCursorBody = await invalidSocialCursor.json();
  if (
    invalidSocialCursor.status !== 400 ||
    invalidSocialCursorBody.code !== 'INVALID_PAGINATION'
  ) {
    throw new Error('Social accepted invalid cursor');
  }
  const invalidOAuthCallback = await fetch(
    `${baseUrl}/auth/google/callback?state=forged-state&code=unused-code`,
    { redirect: 'manual' },
  );
  if (
    invalidOAuthCallback.status !== 302 ||
    !invalidOAuthCallback.headers.get('location')?.includes('auth=failed') ||
    invalidOAuthCallback.headers.has('set-cookie')
  ) {
    throw new Error('OAuth callback accepted an unbound state value');
  }
  const oauthWithoutTerms = await fetch(
    `${baseUrl}/auth/google/start?ageConfirmed=1`,
    { redirect: 'manual' },
  );
  if (
    oauthWithoutTerms.status !== 302 ||
    !oauthWithoutTerms.headers.get('location')?.includes('auth=failed')
  ) {
    throw new Error('OAuth start skipped Terms of Use acceptance');
  }
  const oauthWithStaleTerms = await fetch(
    `${baseUrl}/auth/google/start?ageConfirmed=1&termsVersion=outdated`,
    { redirect: 'manual' },
  );
  if (
    oauthWithStaleTerms.status !== 302 ||
    !oauthWithStaleTerms.headers.get('location')?.includes('auth=failed')
  ) {
    throw new Error('OAuth start accepted an outdated Terms of Use version');
  }
  for (const path of ['/auth/email/register', '/auth/email/login']) {
    const preflight = await fetch(`${baseUrl}${path}`, {
      method: 'OPTIONS',
      headers: {
        Origin: 'http://localhost:5173',
        'Access-Control-Request-Method': 'POST',
        'Access-Control-Request-Headers': 'content-type',
      },
    });
    if (
      preflight.status !== 204 ||
      preflight.headers.get('Access-Control-Allow-Origin') !==
        'http://localhost:5173' ||
      !preflight.headers
        .get('Access-Control-Allow-Methods')
        ?.includes('POST') ||
      !preflight.headers
        .get('Access-Control-Allow-Headers')
        ?.toLowerCase()
        .includes('content-type')
    ) {
      throw new Error(`Email auth CORS preflight failed for ${path}`);
    }
  }
  const untrustedEmailAuthPreflight = await fetch(
    `${baseUrl}/auth/email/login`,
    {
      method: 'OPTIONS',
      headers: {
        Origin: 'https://attacker.example',
        'Access-Control-Request-Method': 'POST',
        'Access-Control-Request-Headers': 'content-type',
      },
    },
  );
  if (untrustedEmailAuthPreflight.status !== 403) {
    throw new Error('Email auth CORS accepted an untrusted origin');
  }
  const expiredEmailConfirmation = await fetch(
    `${baseUrl}/auth/email/verify?token=expired-email-confirmation-token-for-regression`,
    { redirect: 'manual' },
  );
  if (
    expiredEmailConfirmation.status !== 302 ||
    !expiredEmailConfirmation.headers
      .get('location')
      ?.includes('auth=failed') ||
    expiredEmailConfirmation.headers.has('set-cookie')
  ) {
    throw new Error('Expired email confirmation token was accepted');
  }

  const unauthenticatedPost = await jsonRequest('/social/posts', {
    title: 'Post sem sessão',
    bodyMarkdown: 'Não deve publicar',
  });
  if (
    unauthenticatedPost.response.status !== 401 ||
    unauthenticatedPost.body.code !== 'UNAUTHENTICATED'
  ) {
    throw new Error('Social allowed a post without an account');
  }
  const unauthenticatedComment = await jsonRequest(
    '/social/posts/00000000-0000-4000-8000-000000000001/comments',
    { bodyMarkdown: 'Sem conta' },
  );
  const unauthenticatedReport = await jsonRequest(
    '/social/posts/00000000-0000-4000-8000-000000000001/report',
    { reason: 'Denúncia sem conta' },
  );
  if (
    unauthenticatedComment.response.status !== 401 ||
    unauthenticatedReport.response.status !== 401
  ) {
    throw new Error('Social allowed an unauthenticated conversation action');
  }

  const emailWithoutAge = await jsonRequest('/auth/email/register', {
    email: 'member@example.com',
    password: 'Correct Horse Battery Staple!',
    displayName: 'Pessoa E-mail',
    ageConfirmed: false,
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (emailWithoutAge.response.status !== 400) {
    throw new Error('Email registration skipped the age attestation');
  }
  const weakEmailPassword = await jsonRequest('/auth/email/register', {
    email: 'member@example.com',
    password: 'short',
    displayName: 'Pessoa E-mail',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (weakEmailPassword.response.status !== 400) {
    throw new Error('Email registration accepted a short password');
  }
  const emailRegistration = await jsonRequest('/auth/email/register', {
    email: 'Member@Example.com',
    password: 'Correct Horse Battery Staple!',
    displayName: 'Pessoa E-mail',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (
    emailRegistration.response.status !== 200 ||
    typeof emailRegistration.body.localVerifyUrl !== 'string'
  ) {
    throw new Error(
      'Email account registration or local verification link failed',
    );
  }
  const registrationWithoutTerms = await jsonRequest('/auth/email/register', {
    email: 'another@example.com',
    password: 'Correct Horse Battery Staple!',
    displayName: 'Sem Termos',
    ageConfirmed: true,
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (
    registrationWithoutTerms.response.status !== 400 ||
    registrationWithoutTerms.body.code !== 'TERMS_REQUIRED'
  ) {
    throw new Error('Email registration skipped Terms of Use acceptance');
  }
  const registrationWithStaleTerms = await jsonRequest('/auth/email/register', {
    email: 'outdated@example.com',
    password: 'Correct Horse Battery Staple!',
    displayName: 'Termos Antigos',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: 'outdated',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (
    registrationWithStaleTerms.response.status !== 400 ||
    registrationWithStaleTerms.body.code !== 'TERMS_REQUIRED'
  ) {
    throw new Error('Email registration accepted an outdated Terms version');
  }
  const unverifiedLogin = await jsonRequest('/auth/email/login', {
    email: 'member@example.com',
    password: 'Correct Horse Battery Staple!',
  });
  if (unverifiedLogin.response.status !== 401) {
    throw new Error('Unverified email account was allowed to sign in');
  }
  const emailVerification = await fetch(emailRegistration.body.localVerifyUrl, {
    redirect: 'manual',
  });
  const emailVerificationBody = await emailVerification.text();
  await new Promise((resolve) => setTimeout(resolve, 100));
  if (
    emailVerification.status !== 302 ||
    !emailVerification.headers.get('location')?.includes('email=verified') ||
    !emailVerification.headers
      .get('location')
      ?.startsWith('http://localhost:5173/login?email=verified')
  ) {
    throw new Error(
      `Email confirmation did not verify the registered address: ${emailVerification.status} ${emailVerification.headers.get('location')} ${emailVerificationBody}\n${workerOutput.slice(-3_000)}`,
    );
  }
  const confirmedEmailCookie = emailVerification.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  if (!confirmedEmailCookie?.startsWith('forum_session=')) {
    throw new Error(
      'Email confirmation did not create an authenticated session',
    );
  }
  const confirmationSetCookie =
    emailVerification.headers.get('set-cookie') ?? '';
  if (
    !confirmationSetCookie.includes('Domain=baudeberries.com') ||
    !/forum_session=;[^,]*Max-Age=0/.test(confirmationSetCookie)
  ) {
    throw new Error(
      'Email confirmation did not migrate the session to the shared site domain',
    );
  }
  const confirmedEmailSession = await fetch(`${baseUrl}/auth/session`, {
    headers: {
      Origin: 'http://localhost:5173',
      Cookie: confirmedEmailCookie,
    },
  });
  const confirmedEmailSessionBody = await confirmedEmailSession.json();
  if (
    confirmedEmailSession.status !== 200 ||
    confirmedEmailSessionBody.account?.displayName !== 'Pessoa E-mail' ||
    !confirmedEmailSessionBody.csrfToken
  ) {
    throw new Error('Email confirmation did not sign in the new account');
  }
  const replayedVerification = await fetch(
    emailRegistration.body.localVerifyUrl,
    {
      redirect: 'manual',
    },
  );
  if (
    replayedVerification.status !== 302 ||
    !replayedVerification.headers.get('location')?.includes('auth=failed') ||
    replayedVerification.headers.has('set-cookie')
  ) {
    throw new Error('Email verification token was reusable');
  }
  const mobileRegistration = await jsonRequest('/auth/email/register', {
    email: 'mobile@example.com',
    password: 'Another Correct Horse Battery!',
    displayName: 'Conta Móvel',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
    mobile: true,
  });
  if (
    mobileRegistration.response.status !== 200 ||
    typeof mobileRegistration.body.localVerifyUrl !== 'string'
  ) {
    throw new Error(
      'Mobile email registration did not issue a confirmation link',
    );
  }
  const mobileVerification = await fetch(
    mobileRegistration.body.localVerifyUrl,
    {
      redirect: 'manual',
    },
  );
  const mobileCallback = mobileVerification.headers.get('location');
  const mobileCode = mobileCallback
    ? new URL(mobileCallback).searchParams.get('code')
    : null;
  if (
    mobileVerification.status !== 302 ||
    !mobileCallback?.startsWith('baudeberries://auth/callback?') ||
    !mobileCode
  ) {
    throw new Error(
      'Mobile email verification did not return the native app callback',
    );
  }
  const mobileExchange = await jsonRequest('/auth/mobile/exchange', {
    code: mobileCode,
  });
  const mobileCookie = mobileExchange.response.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  if (
    mobileExchange.response.status !== 200 ||
    mobileExchange.body.account?.displayName !== 'Conta Móvel' ||
    !mobileExchange.body.csrfToken ||
    !mobileCookie?.startsWith('forum_session=')
  ) {
    throw new Error(
      'Mobile email confirmation code did not exchange for a session',
    );
  }
  const replayedMobileExchange = await jsonRequest('/auth/mobile/exchange', {
    code: mobileCode,
  });
  if (replayedMobileExchange.response.status !== 401) {
    throw new Error('A native mobile authentication code was reusable');
  }
  const recoveryRegistration = await jsonRequest('/auth/email/register', {
    email: 'recovery@example.com',
    password: 'Senha original de teste 123',
    displayName: 'Recuperação',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (!recoveryRegistration.body.localVerifyUrl)
    throw new Error('Recovery fixture failed');
  await fetch(recoveryRegistration.body.localVerifyUrl, { redirect: 'manual' });
  for (const [method, payload, status] of [
    ['requestPasswordReset', { email: 'invalid' }, 400],
    ['requestPasswordReset', { email: 'x'.repeat(2100) }, 413],
    [
      'resetPassword',
      { token: 'short', password: 'Senha de teste longa' },
      400,
    ],
    ['resetPassword', { token: 'x'.repeat(64), password: 'short' }, 400],
    [
      'resetPassword',
      { token: 'x'.repeat(64), password: 'Senha de teste longa' },
      400,
    ],
  ]) {
    const result = await xrpcRequest('/xrpc/com.atproto.server.' + method, {
      method: 'POST',
      payload,
    });
    if (result.response.status !== status)
      throw new Error(
        'Password reset guard failed: ' + JSON.stringify([method, result.body]),
      );
  }
  const recovery = await xrpcRequest(
    '/xrpc/com.atproto.server.requestPasswordReset',
    {
      method: 'POST',
      payload: { email: 'recovery@example.com' },
    },
  );
  const unknownRecovery = await xrpcRequest(
    '/xrpc/com.atproto.server.requestPasswordReset',
    {
      method: 'POST',
      payload: { email: 'missing-recovery@example.com' },
    },
  );
  const resetToken = new URLSearchParams(
    new URL(recovery.body.localResetUrl).hash.slice(1),
  ).get('resetToken');
  const reset = await xrpcRequest('/xrpc/com.atproto.server.resetPassword', {
    method: 'POST',
    payload: { token: resetToken, password: 'Nova senha de teste 456' },
  });
  const reusedReset = await xrpcRequest(
    '/xrpc/com.atproto.server.resetPassword',
    {
      method: 'POST',
      payload: { token: resetToken, password: 'Outra senha de teste 789' },
    },
  );
  const recoveredLogin = await jsonRequest('/auth/email/login', {
    email: 'recovery@example.com',
    password: 'Nova senha de teste 456',
  });
  if (
    unknownRecovery.response.status !== 200 ||
    unknownRecovery.body.localResetUrl ||
    reset.response.status !== 200 ||
    reusedReset.response.status !== 400 ||
    recoveredLogin.response.status !== 200
  )
    throw new Error('Password recovery failed');
  const primaryAdminRegistration = await jsonRequest('/auth/email/register', {
    email: 'admin@example.test',
    password: 'Another Correct Horse Battery!',
    displayName: 'Administrador Principal',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (
    primaryAdminRegistration.response.status !== 200 ||
    !primaryAdminRegistration.body.localVerifyUrl
  ) {
    throw new Error(
      'Primary admin account could not be registered in local D1',
    );
  }
  await fetch(primaryAdminRegistration.body.localVerifyUrl, {
    redirect: 'manual',
  });
  const primaryAdminLogin = await jsonRequest('/auth/email/login', {
    email: 'admin@example.test',
    password: 'Another Correct Horse Battery!',
  });
  if (
    primaryAdminLogin.response.status !== 200 ||
    !primaryAdminLogin.body.account?.roles?.includes('site_admin')
  ) {
    throw new Error('Confirmed primary admin email was not promoted to admin');
  }
  const wrongEmailPassword = await jsonRequest('/auth/email/login', {
    email: 'member@example.com',
    password: 'Wrong Password Here',
  });
  if (
    wrongEmailPassword.response.status !== 401 ||
    wrongEmailPassword.body.code !== 'INVALID_CREDENTIALS'
  ) {
    throw new Error('Email login accepted an incorrect password');
  }
  const unknownEmailLogin = await jsonRequest('/auth/email/login', {
    email: 'missing@example.com',
    password: 'Wrong Password Here',
  });
  if (
    unknownEmailLogin.response.status !== wrongEmailPassword.response.status ||
    unknownEmailLogin.body.code !== wrongEmailPassword.body.code
  ) {
    throw new Error('Email login reveals whether an account exists');
  }
  const emailLogin = await jsonRequest('/auth/email/login', {
    email: 'member@example.com',
    password: 'Correct Horse Battery Staple!',
  });
  const emailCookie = emailLogin.response.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  if (
    emailLogin.response.status !== 200 ||
    emailLogin.body.account?.displayName !== 'Pessoa E-mail' ||
    !emailLogin.body.csrfToken ||
    !emailCookie?.startsWith('forum_session=') ||
    !emailLogin.response.headers
      .get('set-cookie')
      ?.includes('Domain=baudeberries.com') ||
    !/forum_session=;[^,]*Max-Age=0/.test(
      emailLogin.response.headers.get('set-cookie') ?? '',
    ) ||
    !emailLogin.response.headers.get('set-cookie')?.includes('Path=/;')
  ) {
    throw new Error('Verified email/password login failed');
  }
  const emailPost = await jsonRequest(
    '/social/posts',
    { title: 'Projeto da conta de e-mail', bodyMarkdown: 'Conta verificada.' },
    { cookie: emailCookie, csrfToken: emailLogin.body.csrfToken },
  );
  if (emailPost.response.status !== 200 || !emailPost.body.id) {
    throw new Error('Email account could not publish after confirmation');
  }

  const aliceLogin = await jsonRequest('/__local/test-session', {
    account: 'alice',
  });
  const aliceCookieHeader = aliceLogin.response.headers.get('set-cookie');
  const aliceCookie = aliceCookieHeader?.split(';', 1)[0];
  const aliceSession = aliceLogin.body;
  if (
    aliceLogin.response.status !== 200 ||
    aliceSession.account?.displayName !== 'Alice Teste' ||
    !aliceSession.csrfToken ||
    !aliceCookie?.startsWith('forum_session=')
  ) {
    throw new Error('Local Alice account session creation failed');
  }
  const pdsDidDocument = await getJson('/.well-known/did.json');
  const aliceDidDocument = await getJson(
    `/users/${aliceSession.account.id}/did.json`,
  );
  if (
    pdsDidDocument.id !== 'did:web:api.baudeberries.com' ||
    aliceDidDocument.id !==
      `did:web:api.baudeberries.com:users:${aliceSession.account.id}` ||
    aliceDidDocument.alsoKnownAs?.[0] !==
      'at://member-000000000101.social.baudeberries.com' ||
    aliceDidDocument.service?.[0]?.serviceEndpoint !==
      'https://api.baudeberries.com' ||
    aliceDidDocument.verificationMethod?.[0]?.id !==
      `${aliceDidDocument.id}#atproto` ||
    aliceDidDocument.verificationMethod?.[0]?.controller !==
      aliceDidDocument.id ||
    !aliceDidDocument.verificationMethod?.[0]?.publicKeyMultibase?.startsWith(
      'z',
    )
  ) {
    throw new Error(
      'AT Protocol DID documents did not resolve shared accounts',
    );
  }

  const oauthUrl = `${baseUrl}/oauth/par`;
  const oauthKeys = generateKeyPairSync('ec', { namedCurve: 'P-256' });
  const oauthJwk = oauthKeys.publicKey.export({ format: 'jwk' });
  const oauthProof = (
    nonce,
    jti = randomUUID(),
    path = '/oauth/par',
    accessToken,
  ) => {
    const header = Buffer.from(
      JSON.stringify({ typ: 'dpop+jwt', alg: 'ES256', jwk: oauthJwk }),
    ).toString('base64url');
    const payload = Buffer.from(
      JSON.stringify({
        htm: path.startsWith('/xrpc/') ? 'GET' : 'POST',
        htu: 'http://api.baudeberries.com' + path,
        ...(accessToken
          ? {
              ath: createHash('sha256').update(accessToken).digest('base64url'),
            }
          : {}),
        iat: Math.floor(Date.now() / 1000),
        jti,
        nonce,
      }),
    ).toString('base64url');
    const signature = sign('sha256', Buffer.from(`${header}.${payload}`), {
      key: oauthKeys.privateKey,
      dsaEncoding: 'ieee-p1363',
    }).toString('base64url');
    return `${header}.${payload}.${signature}`;
  };
  const oauthVerifier = 'a'.repeat(43);
  const oauthForm = new URLSearchParams({
    client_id: 'http://localhost/',
    redirect_uri: 'http://127.0.0.1:4321/',
    scope: 'atproto',
    state: randomUUID(),
    response_type: 'code',
    code_challenge_method: 'S256',
    code_challenge: createHash('sha256')
      .update(oauthVerifier)
      .digest('base64url'),
  });
  const pushOAuth = (proof) =>
    fetch(oauthUrl, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/x-www-form-urlencoded',
        ...(proof ? { DPoP: proof } : {}),
      },
      body: oauthForm,
    });
  const nonceChallenge = await pushOAuth();
  const oauthNonce = nonceChallenge.headers.get('DPoP-Nonce');
  if (nonceChallenge.status !== 400 || !oauthNonce)
    throw new Error('OAuth nonce challenge missing');
  const signedProof = oauthProof(oauthNonce);
  const pushed = await pushOAuth(signedProof);
  const pushedBody = await pushed.json();
  const replayed = await pushOAuth(signedProof);
  const duplicateChallenge = await pushOAuth(oauthProof(oauthNonce));
  if (
    pushed.status !== 201 ||
    !pushedBody.request_uri ||
    replayed.status !== 400 ||
    duplicateChallenge.status !== 400
  ) {
    throw new Error(
      `OAuth PAR failed: ${JSON.stringify({ status: pushed.status, body: pushedBody, replay: replayed.status, duplicate: duplicateChallenge.status })}`,
    );
  }
  const authQuery = new URLSearchParams({
    request_uri: pushedBody.request_uri,
    client_id: oauthForm.get('client_id'),
  });
  const authorization = await fetch(`${baseUrl}/oauth/authorize?${authQuery}`, {
    headers: { Cookie: aliceCookie },
  });
  const consentHtml = await authorization.text();
  const csrf = /name="csrf" value="([^"]+)"/.exec(consentHtml)?.[1];
  if (
    authorization.status !== 200 ||
    !csrf ||
    !consentHtml.includes('Autorizar')
  )
    throw new Error('OAuth consent page missing');
  const consentForm = new URLSearchParams({
    ...Object.fromEntries(authQuery),
    csrf,
    action: 'approve',
  });
  const consent = await fetch(`${baseUrl}/oauth/authorize`, {
    method: 'POST',
    redirect: 'manual',
    headers: { Origin: 'http://api.baudeberries.com', Cookie: aliceCookie },
    body: consentForm,
  });
  const callback = new URL(consent.headers.get('location'));
  const code = callback.searchParams.get('code');
  if (
    consent.status !== 303 ||
    !code ||
    callback.searchParams.get('state') !== oauthForm.get('state')
  )
    throw new Error('OAuth consent failed');
  const exchange = (form, proof) =>
    fetch(`${baseUrl}/oauth/token`, {
      method: 'POST',
      headers: { DPoP: proof },
      body: new URLSearchParams(form),
    });
  const codeForm = {
    grant_type: 'authorization_code',
    client_id: oauthForm.get('client_id'),
    redirect_uri: oauthForm.get('redirect_uri'),
    code,
    code_verifier: oauthVerifier,
  };
  const invalidExchange = await exchange(
    { ...codeForm, code_verifier: 'b'.repeat(43) },
    oauthProof(oauthNonce, randomUUID(), '/oauth/token'),
  );
  const exchanged = await exchange(
    codeForm,
    oauthProof(oauthNonce, randomUUID(), '/oauth/token'),
  );
  const tokens = await exchanged.json();
  if (
    invalidExchange.status !== 400 ||
    exchanged.status !== 200 ||
    !tokens.access_token ||
    !tokens.sub?.startsWith('did:')
  )
    throw new Error(
      `OAuth token exchange failed: ${exchanged.status} ${JSON.stringify(tokens)}`,
    );
  const resourcePath = '/xrpc/com.atproto.server.getSession';
  const resourceProof = oauthProof(
    oauthNonce,
    randomUUID(),
    resourcePath,
    tokens.access_token,
  );
  const resourceRequest = (proof, scheme = 'DPoP') =>
    fetch(`${baseUrl}${resourcePath}`, {
      headers: {
        Authorization: `${scheme} ${tokens.access_token}`,
        ...(proof ? { DPoP: proof } : {}),
      },
    });
  const resource = await resourceRequest(resourceProof);
  const resourceBody = await resource.json();
  const resourceReplay = await resourceRequest(resourceProof);
  const bearerDowngrade = await resourceRequest(undefined, 'Bearer');
  if (
    resource.status !== 200 ||
    resourceBody.did !== tokens.sub ||
    resourceReplay.status !== 401 ||
    bearerDowngrade.status !== 401
  )
    throw new Error(
      `OAuth resource validation failed: ${resource.status} ${JSON.stringify(resourceBody)} replay=${resourceReplay.status}`,
    );
  const refreshForm = {
    grant_type: 'refresh_token',
    client_id: oauthForm.get('client_id'),
    refresh_token: tokens.refresh_token,
  };
  const refreshed = await exchange(
    refreshForm,
    oauthProof(oauthNonce, randomUUID(), '/oauth/token'),
  );
  const rotated = await refreshed.json();
  const refreshReplay = await exchange(
    refreshForm,
    oauthProof(oauthNonce, randomUUID(), '/oauth/token'),
  );
  const oldAccess = await resourceRequest(
    oauthProof(oauthNonce, randomUUID(), resourcePath, tokens.access_token),
  );
  if (
    refreshed.status !== 200 ||
    !rotated.refresh_token ||
    rotated.refresh_token === tokens.refresh_token ||
    refreshReplay.status !== 400 ||
    oldAccess.status !== 401
  )
    throw new Error('OAuth refresh rotation failed');
  const replayExchange = await exchange(
    codeForm,
    oauthProof(oauthNonce, randomUUID(), '/oauth/token'),
  );
  const revokedAccess = await fetch(`${baseUrl}${resourcePath}`, {
    headers: {
      Authorization: `DPoP ${rotated.access_token}`,
      DPoP: oauthProof(
        oauthNonce,
        randomUUID(),
        resourcePath,
        rotated.access_token,
      ),
    },
  });
  if (replayExchange.status !== 400 || revokedAccess.status !== 401)
    throw new Error(
      'OAuth authorization code replay did not revoke the session',
    );
  const metadata = await fetch(
    `${baseUrl}/.well-known/oauth-authorization-server`,
  ).then((r) => r.json());
  if (
    !metadata.require_pushed_authorization_requests ||
    !metadata.scopes_supported.includes('atproto')
  )
    throw new Error('OAuth discovery metadata missing');
  // Reject malformed OAuth requests before creating grants, and exercise denial.
  for (const path of ['/oauth/par', '/oauth/token']) {
    const preflight = await fetch(baseUrl + path, { method: 'OPTIONS' });
    assert.equal(preflight.status, 204);
    assert(preflight.headers.get('DPoP-Nonce'));
    assert.equal((await fetch(baseUrl + path)).status, 400);
    const malformed = await fetch(baseUrl + path, {
      method: 'POST',
      headers: { DPoP: 'invalid-proof' },
      body: '',
    });
    assert.equal(malformed.status, 400);
    assert.equal((await malformed.json()).error, 'invalid_dpop_proof');
  }
  const invalidPar = await fetch(oauthUrl, {
    method: 'POST',
    headers: { DPoP: oauthProof(oauthNonce) },
    body: new URLSearchParams({ client_id: 'http://invalid.example/' }),
  });
  assert.equal(invalidPar.status, 400);
  assert.equal((await invalidPar.json()).error, 'invalid_client');
  assert.equal(
    (await fetch(baseUrl + '/oauth/authorize?request_uri=bad')).status,
    400,
  );
  assert.equal(
    (await fetch(baseUrl + '/oauth/authorize', { method: 'POST' })).status,
    403,
  );
  const denyForm = new URLSearchParams(oauthForm);
  denyForm.set(
    'code_challenge',
    createHash('sha256').update('c'.repeat(43)).digest('base64url'),
  );
  const denyPush = await fetch(oauthUrl, {
    method: 'POST',
    headers: { DPoP: oauthProof(oauthNonce) },
    body: denyForm,
  });
  assert.equal(denyPush.status, 201);
  const denyRequest = await denyPush.json();
  const denyQuery = new URLSearchParams({
    request_uri: denyRequest.request_uri,
    client_id: denyForm.get('client_id'),
  });
  const denyPage = await fetch(baseUrl + '/oauth/authorize?' + denyQuery, {
    headers: { Cookie: aliceCookie },
  });
  const denyCsrf = /name="csrf" value="([^"]+)"/.exec(
    await denyPage.text(),
  )?.[1];
  assert(denyCsrf);
  const denySubmit = (csrf) =>
    fetch(baseUrl + '/oauth/authorize', {
      method: 'POST',
      redirect: 'manual',
      headers: { Origin: 'http://api.baudeberries.com', Cookie: aliceCookie },
      body: new URLSearchParams({
        ...Object.fromEntries(denyQuery),
        csrf,
        action: 'deny',
      }),
    });
  assert.equal((await denySubmit('wrong')).status, 403);
  const denied = await denySubmit(denyCsrf);
  assert.equal(denied.status, 303);
  assert.equal(
    new URL(denied.headers.get('location')).searchParams.get('error'),
    'access_denied',
  );
  assert.equal((await denySubmit(denyCsrf)).status, 400);
  const missingProof = await resourceRequest();
  assert.equal(missingProof.status, 401);
  const anonymousPreferences = await accountRequest('/social/preferences');
  const emptySocialPreferences = await accountRequest('/social/preferences', {
    cookie: aliceCookie,
  });
  const preferencesWithoutCsrf = await accountRequest('/social/preferences', {
    method: 'PUT',
    cookie: aliceCookie,
    payload: { feedViewPrefs: { following: { hideReplies: true } } },
  });
  const savedSocialPreferences = await accountRequest('/social/preferences', {
    method: 'PUT',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: {
      feedViewPrefs: { following: { hideReplies: true } },
      adultContentEnabled: false,
    },
  });
  const reloadedSocialPreferences = await accountRequest(
    '/social/preferences',
    {
      cookie: aliceCookie,
    },
  );
  if (
    anonymousPreferences.response.status !== 401 ||
    emptySocialPreferences.response.status !== 200 ||
    Object.keys(emptySocialPreferences.body.preferences ?? {}).length !== 0 ||
    preferencesWithoutCsrf.response.status !== 403 ||
    savedSocialPreferences.response.status !== 200 ||
    reloadedSocialPreferences.response.status !== 200 ||
    reloadedSocialPreferences.body.preferences?.feedViewPrefs?.following
      ?.hideReplies !== true ||
    reloadedSocialPreferences.body.preferences?.adultContentEnabled !== false ||
    reloadedSocialPreferences.response.headers.get('cache-control') !==
      'private, no-store'
  ) {
    throw new Error(
      'Social preferences did not enforce session/CSRF or persist privately',
    );
  }

  const adminProtocolSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'admin@example.test',
        password: 'Another Correct Horse Battery!',
      },
    },
  );
  const adminToken = adminProtocolSession.body.accessJwt;
  const externalUri =
    'at://did:plc:abcdefghijklmnopqrstuvwx/site.standard.document/doc';
  const externalPath = '/xrpc/app.bsky.unspecced.getAtmosphereRecordView';
  const external = await xrpcRequest(
    externalPath + '?' + new URLSearchParams({ uri: externalUri }),
    { token: adminToken },
  );
  const externalPinned = await xrpcRequest(
    externalPath +
      '?' +
      new URLSearchParams({
        uri: externalUri,
        cid: 'bafyreie5cvv4h45feadgeuwhbcutmh6t2ceseocckahdoe6uat64zmz454',
      }),
    { token: adminToken },
  );
  const externalAnonymous = await xrpcRequest(
    externalPath + '?' + new URLSearchParams({ uri: externalUri }),
  );
  const invalidPin = await xrpcRequest(
    externalPath +
      '?' +
      new URLSearchParams({ uri: externalUri, cid: 'invalid' }),
    { token: adminToken },
  );
  if (invalidPin.response.status !== 400)
    throw new Error('Invalid CID was accepted');
  const externalBatch = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getAtmosphereRecordViews',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        records: [
          { uri: externalUri },
          {
            uri: externalUri,
            cid: 'bafyreie5cvv4h45feadgeuwhbcutmh6t2ceseocckahdoe6uat64zmz454',
          },
          { uri: externalUri },
        ],
      },
    },
  );
  if (
    external.body.view?.uri !== 'https://example.com/blog/article' ||
    external.body.associatedRefs?.length !== 2 ||
    external.body.associatedRecords?.length !== 2 ||
    Object.keys(externalPinned.body).length !== 0 ||
    externalAnonymous.response.status !== 401 ||
    externalBatch.body.views?.length !== 3 ||
    Object.keys(externalBatch.body.views[1]).length !== 0 ||
    externalBatch.body.views[2].view?.title !== 'Article'
  )
    throw new Error(
      'External record hydration or pinned version isolation failed',
    );
  const stream = await xrpcRequest(
    externalPath +
      '?' +
      new URLSearchParams({
        uri: 'at://did:plc:abcdefghijklmnopqrstuvwx/place.stream.livestream/live',
      }),
    { token: adminToken },
  );
  if (
    stream.body.view?.$type !== 'app.bsky.embed.external#viewLivestream' ||
    stream.body.view.uri !== 'https://example.com/live' ||
    stream.body.view.active !== false
  )
    throw new Error('Livestream view hydration failed');
  const embedPath = '/xrpc/app.bsky.embed.getEmbedExternalView?';
  const embed = await xrpcRequest(
    embedPath +
      new URLSearchParams({
        url: 'https://example.com/blog/article?source=test',
        canonicalUri: externalUri,
      }),
  );
  const embedMismatch = await xrpcRequest(
    embedPath +
      new URLSearchParams({
        url: 'https://example.com/blog/articles',
        canonicalUri: externalUri,
      }),
  );
  const embedLegacy = await xrpcRequest(
    embedPath +
      new URLSearchParams([
        ['url', 'https://example.com/blog/article'],
        [
          'uris',
          'at://did:plc:abcdefghijklmnopqrstuvwx/site.standard.publication/pub',
        ],
        ['uris', externalUri],
      ]),
  );
  if (
    embed.body.data?.title !== 'Article' ||
    embed.body.view?.external?.associatedRefs?.length !== 2 ||
    embedMismatch.body.validationErrors?.[0]?.code !== 'UrlMismatch' ||
    embedMismatch.body.data ||
    embedLegacy.body.data?.title !== 'Article'
  )
    throw new Error('External embed validation or legacy selection failed');
  const taggedPath = '/xrpc/com.baudeberries.admin.putTaggedSuggestions';
  const taggedRead = '/xrpc/app.bsky.unspecced.getTaggedSuggestions';
  const taggedDenied = await xrpcRequest(taggedPath, {
    method: 'POST',
    payload: { suggestions: [] },
  });
  const taggedItem = {
    tag: 'games',
    subjectType: 'actor',
    subject: adminProtocolSession.body.did,
  };
  const taggedWrite = await xrpcRequest(taggedPath, {
    method: 'POST',
    token: adminToken,
    payload: { suggestions: [taggedItem] },
  });
  const taggedInvalid = await xrpcRequest(taggedPath, {
    method: 'POST',
    token: adminToken,
    payload: { suggestions: [{ ...taggedItem, subject: 'did:plc:missing' }] },
  });
  const taggedAfter = await xrpcRequest(taggedRead);
  const taggedReset = await xrpcRequest(taggedPath, {
    method: 'POST',
    token: adminToken,
    payload: { suggestions: [] },
  });
  if (
    taggedDenied.response.status !== 401 ||
    taggedWrite.response.status !== 200 ||
    taggedInvalid.response.status !== 400 ||
    taggedReset.response.status !== 200 ||
    taggedAfter.body.suggestions?.[0]?.subject !== taggedItem.subject
  )
    throw new Error(
      'Tagged suggestions authorization or atomic validation failed',
    );
  const ageConfig = await xrpcRequest('/xrpc/app.bsky.ageassurance.getConfig');
  const ageState = await xrpcRequest(
    '/xrpc/app.bsky.ageassurance.getState?countryCode=BR',
    { token: adminToken },
  );
  const ageStateAnonymous = await xrpcRequest(
    '/xrpc/app.bsky.ageassurance.getState?countryCode=BR',
  );
  const ageStateInvalid = await xrpcRequest(
    '/xrpc/app.bsky.ageassurance.getState?countryCode=bad',
    { token: adminToken },
  );
  const ageBegin = await xrpcRequest('/xrpc/app.bsky.ageassurance.begin', {
    method: 'POST',
    token: adminToken,
    payload: {
      email: 'admin@example.test',
      language: 'pt-BR',
      countryCode: 'BR',
    },
  });
  const ageLegacy = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getAgeAssuranceState',
    { token: adminToken },
  );
  const runtimeConfig = await xrpcRequest('/xrpc/app.bsky.unspecced.getConfig');
  if (
    ageConfig.response.status !== 200 ||
    !Array.isArray(ageConfig.body.regions) ||
    ageState.body.state?.status !== 'unknown' ||
    ageState.body.state?.access !== 'unknown' ||
    !ageState.body.metadata?.accountCreatedAt ||
    ageStateAnonymous.response.status !== 401 ||
    ageStateInvalid.response.status !== 400 ||
    ageBegin.response.status !== 501 ||
    ageLegacy.body.status !== 'unknown' ||
    runtimeConfig.body.checkEmailConfirmed !== true
  )
    throw new Error(
      'Age assurance must not treat signup declarations as verified',
    );
  const inviteDenied = await xrpcRequest(
    '/xrpc/com.atproto.server.createInviteCode',
    {
      method: 'POST',
      payload: { useCount: 1 },
    },
  );
  const inviteBatch = await xrpcRequest(
    '/xrpc/com.atproto.server.createInviteCodes',
    {
      method: 'POST',
      token: adminToken,
      payload: { codeCount: 2, useCount: 1 },
    },
  );
  const [invite, disabledInvite] = inviteBatch.body.codes?.[0]?.codes ?? [];
  if (
    inviteDenied.response.status !== 401 ||
    inviteBatch.response.status !== 200 ||
    !invite ||
    !disabledInvite
  )
    throw new Error('Invite creation failed');
  const inviteSignup = await xrpcRequest(
    '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      payload: {
        ...pdsSignup,
        handle: 'invite-test.social.baudeberries.com',
        email: 'invite-fixture@example.test',
        inviteCode: invite,
      },
    },
  );
  const disableInvite = await xrpcRequest(
    '/xrpc/com.atproto.admin.disableInviteCodes',
    {
      method: 'POST',
      token: adminToken,
      payload: { codes: [disabledInvite] },
    },
  );
  const disabledSignup = await xrpcRequest(
    '/xrpc/com.atproto.server.createAccount',
    {
      method: 'POST',
      payload: {
        ...pdsSignup,
        handle: 'invite-disabled.social.baudeberries.com',
        email: 'invite-disabled@example.test',
        inviteCode: disabledInvite,
      },
    },
  );
  const inviteInventory = await xrpcRequest(
    '/xrpc/com.atproto.admin.getInviteCodes',
    { token: adminToken },
  );
  const usedInvite = inviteInventory.body.codes?.find(
    (item) => item.code === invite,
  );
  if (
    inviteSignup.body.error !== 'EmailVerificationRequired' ||
    disableInvite.response.status !== 200 ||
    disabledSignup.body.error !== 'InvalidInviteCode' ||
    usedInvite?.available !== 0 ||
    usedInvite?.uses?.length !== 1
  )
    throw new Error(
      'Invite redemption failed: ' +
        JSON.stringify([
          inviteSignup.body.error,
          disabledSignup.body.error,
          usedInvite?.available,
        ]),
    );
  const ownInvite = await xrpcRequest(
    '/xrpc/com.atproto.server.createInviteCode',
    {
      method: 'POST',
      token: adminToken,
      payload: { useCount: 2, forAccount: adminProtocolSession.body.did },
    },
  );
  const ownCodes = await xrpcRequest(
    '/xrpc/com.atproto.server.getAccountInviteCodes',
    {
      token: adminToken,
    },
  );
  const ownCodesDenied = await xrpcRequest(
    '/xrpc/com.atproto.server.getAccountInviteCodes',
  );
  const ownCodesInvalid = await xrpcRequest(
    '/xrpc/com.atproto.server.getAccountInviteCodes?includeUsed=invalid',
    {
      token: adminToken,
    },
  );
  if (
    ownInvite.response.status !== 200 ||
    ownCodes.response.status !== 200 ||
    ownCodesDenied.response.status !== 401 ||
    ownCodesInvalid.response.status !== 400 ||
    !ownCodes.body.codes?.some(
      (code) => code.code === ownInvite.body.code && code.available === 2,
    ) ||
    ownCodes.body.codes.some(
      (code) => code.forAccount !== adminProtocolSession.body.did,
    )
  )
    throw new Error('Account invite isolation or validation failed');
  const passwordFixture = await jsonRequest('/auth/email/register', {
    email: 'credential-fixture@example.com',
    password: 'Original fixture password 123!',
    displayName: 'Credential fixture',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (!passwordFixture.body.localVerifyUrl)
    throw new Error('Credential fixture registration failed');
  await fetch(passwordFixture.body.localVerifyUrl, { redirect: 'manual' });
  const fixtureSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'credential-fixture@example.com',
        password: 'Original fixture password 123!',
      },
    },
  );
  const memberCredentialSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'member@example.com',
        password: 'Correct Horse Battery Staple!',
      },
    },
  );
  const adminMailPath = '/xrpc/com.atproto.admin.sendEmail';
  const adminDelete = (token, did) =>
    xrpcRequest('/xrpc/com.atproto.admin.deleteAccount', {
      method: 'POST',
      token,
      payload: { did },
    });
  const deleteDenied = await adminDelete(
    memberCredentialSession.body.accessJwt,
    signupComplete.body.did,
  );
  const deletedPds = await adminDelete(adminToken, signupComplete.body.did);
  const deletedAgain = await adminDelete(adminToken, signupComplete.body.did);
  if (
    deleteDenied.response.status !== 403 ||
    deletedPds.response.status !== 200 ||
    deletedAgain.body.error !== 'AccountNotFound'
  )
    throw new Error(
      'Ozone admin deletion failed: ' +
        JSON.stringify([deleteDenied.body, deletedPds.body, deletedAgain.body]),
    );
  const adminMailPayload = {
    recipientDid: fixtureSession.body.did,
    senderDid: adminProtocolSession.body.did,
    subject: 'Teste',
    content: 'Mensagem de teste',
  };
  const deniedMail = await xrpcRequest(adminMailPath, {
    method: 'POST',
    token: memberCredentialSession.body.accessJwt,
    payload: adminMailPayload,
  });
  const sentMail = await xrpcRequest(adminMailPath, {
    method: 'POST',
    token: adminToken,
    payload: adminMailPayload,
  });
  const spoofedMail = await xrpcRequest(adminMailPath, {
    method: 'POST',
    token: adminToken,
    payload: { ...adminMailPayload, senderDid: fixtureSession.body.did },
  });
  if (
    deniedMail.response.status !== 403 ||
    sentMail.body.sent !== true ||
    spoofedMail.response.status !== 400
  )
    throw new Error(
      'Administrative email failed: ' +
        JSON.stringify([deniedMail.body, sentMail.body, spoofedMail.body]),
    );
  const newReservedHandle = await xrpcRequest(
    '/xrpc/com.atproto.temp.addReservedHandle',
    {
      method: 'POST',
      token: adminToken,
      payload: { handle: 'reserved-test.social.baudeberries.com' },
    },
  );
  const deniedReserve = await xrpcRequest(
    '/xrpc/com.atproto.temp.addReservedHandle',
    {
      method: 'POST',
      token: memberCredentialSession.body.accessJwt,
      payload: { handle: 'other-test.social.baudeberries.com' },
    },
  );
  const reservedAvailability = await xrpcRequest(
    '/xrpc/com.atproto.temp.checkHandleAvailability?' +
      new URLSearchParams({ handle: 'reserved-test.social.baudeberries.com' }),
    { token: adminToken },
  );
  if (
    newReservedHandle.response.status !== 200 ||
    deniedReserve.response.status !== 403 ||
    !reservedAvailability.body.result?.$type?.endsWith('resultUnavailable')
  )
    throw new Error(
      'Reserved handle failed: ' +
        JSON.stringify([
          newReservedHandle.body,
          deniedReserve.body,
          reservedAvailability.body,
        ]),
    );
  const passwordAdmin = '/xrpc/com.atproto.admin.updateAccountPassword';
  const replacementPassword = 'Replacement integration password 42!';
  const targetDid = fixtureSession.body.did;
  const deniedPassword = await xrpcRequest(passwordAdmin, {
    method: 'POST',
    token: memberCredentialSession.body.accessJwt,
    payload: { did: targetDid, password: replacementPassword },
  });
  const shortPassword = await xrpcRequest(passwordAdmin, {
    method: 'POST',
    token: adminToken,
    payload: { did: targetDid, password: 'short' },
  });
  const changedPassword = await xrpcRequest(passwordAdmin, {
    method: 'POST',
    token: adminToken,
    payload: { did: targetDid, password: replacementPassword },
  });
  const revokedFixture = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    { token: fixtureSession.body.accessJwt },
  );
  const replacementSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: { identifier: targetDid, password: replacementPassword },
    },
  );
  if (
    deniedPassword.response.status !== 403 ||
    shortPassword.response.status !== 400 ||
    changedPassword.response.status !== 200 ||
    revokedFixture.response.status !== 401 ||
    replacementSession.response.status !== 200
  )
    throw new Error(
      'Administrative password reset failed: ' +
        JSON.stringify([
          deniedPassword.body.error,
          shortPassword.body.error,
          changedPassword.body.error,
          revokedFixture.body.error,
          replacementSession.body.error,
        ]),
    );
  {
    // Credential revocation is destructive, so exercise it after the password reset checks have finished.
    const credentialRegistration = await jsonRequest('/auth/email/register', {
      email: 'revocation-fixture@example.com',
      password: 'Revocation fixture password 123!',
      displayName: 'Revocation fixture',
      ageConfirmed: true,
      termsAccepted: true,
      termsVersion: '2026-12-08',
      confirmationSubject: 'Confirme',
      confirmationBody: 'Abra {verificationUrl}',
    });
    if (!credentialRegistration.body.localVerifyUrl)
      throw new Error('Revocation fixture registration failed');
    await fetch(credentialRegistration.body.localVerifyUrl, {
      redirect: 'manual',
    });
    const credentialSession = await xrpcRequest(
      '/xrpc/com.atproto.server.createSession',
      {
        method: 'POST',
        payload: {
          identifier: 'revocation-fixture@example.com',
          password: 'Revocation fixture password 123!',
        },
      },
    );
    if (credentialSession.response.status !== 200)
      throw new Error('Revocation fixture login failed');
    const revokePath = '/xrpc/com.atproto.temp.revokeAccountCredentials';
    const revoke = (token, payload) =>
      xrpcRequest(revokePath, { method: 'POST', token, payload });
    const revokeMethod = await xrpcRequest(revokePath);
    const revokeAnonymous = await revoke(undefined, {
      account: credentialSession.body.did,
    });
    const revokeDenied = await revoke(memberCredentialSession.body.accessJwt, {
      account: credentialSession.body.did,
    });
    const revokeInvalid = await revoke(adminToken, {});
    const revokeUnknown = await revoke(adminToken, {
      account: 'did:plc:unknown',
    });
    const revokeOversized = await revoke(adminToken, {
      account: 'x'.repeat(5000),
    });
    const revoked = await revoke(adminToken, {
      account: credentialSession.body.did,
    });
    const revokedSession = await xrpcRequest(
      '/xrpc/com.atproto.server.getSession',
      { token: credentialSession.body.accessJwt },
    );
    if (
      revokeMethod.response.status !== 405 ||
      revokeAnonymous.response.status !== 401 ||
      revokeDenied.response.status !== 403 ||
      revokeInvalid.response.status !== 400 ||
      revokeUnknown.response.status !== 400 ||
      revokeOversized.response.status !== 413 ||
      revoked.response.status !== 200 ||
      revokedSession.response.status !== 401
    ) {
      throw new Error(
        'Credential revocation contract failed: ' +
          JSON.stringify([
            revokeMethod.response.status,
            revokeAnonymous.body,
            revokeDenied.body,
            revokeInvalid.body,
            revokeUnknown.body,
            revokeOversized.body,
            revoked.response.status,
            revokedSession.body,
          ]),
      );
    }
  }
  const deletionFixture = await jsonRequest('/auth/email/register', {
    email: 'deletion-fixture@example.com',
    password: 'Deletion fixture password 123!',
    displayName: 'Deletion fixture',
    ageConfirmed: true,
    termsAccepted: true,
    termsVersion: '2026-12-08',
    confirmationSubject: 'Confirme seu e-mail',
    confirmationBody: 'Abra {verificationUrl}',
  });
  if (!deletionFixture.body.localVerifyUrl)
    throw new Error('Deletion fixture registration failed');
  await fetch(deletionFixture.body.localVerifyUrl, { redirect: 'manual' });
  const deletionSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'deletion-fixture@example.com',
        password: 'Deletion fixture password 123!',
      },
    },
  );
  const deactivate = await xrpcRequest(
    '/xrpc/com.atproto.server.deactivateAccount',
    {
      method: 'POST',
      token: deletionSession.body.accessJwt,
      payload: {},
    },
  );
  const revokedAfterDeactivate = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    {
      token: deletionSession.body.accessJwt,
    },
  );
  const activationSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'deletion-fixture@example.com',
        password: 'Deletion fixture password 123!',
      },
    },
  );
  const inactiveRead = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    { token: activationSession.body.accessJwt },
  );
  const activate = await xrpcRequest(
    '/xrpc/com.atproto.server.activateAccount',
    {
      method: 'POST',
      token: activationSession.body.accessJwt,
    },
  );
  if (
    deactivate.response.status !== 200 ||
    revokedAfterDeactivate.response.status !== 401 ||
    activationSession.response.status !== 200 ||
    inactiveRead.response.status !== 401 ||
    activate.response.status !== 200
  )
    throw new Error(
      'Account lifecycle failed: ' +
        JSON.stringify([
          deactivate.body,
          revokedAfterDeactivate.body,
          activationSession.response.status,
          inactiveRead.body,
          activate.body,
        ]),
    );
  const handleAdminPath = '/xrpc/com.atproto.admin.updateAccountHandle';
  const handleAdminPayload = {
    did: deletionSession.body.did,
    handle: 'deletion-fixture-renamed.social.baudeberries.com',
  };
  const deniedHandle = await xrpcRequest(handleAdminPath, {
    method: 'POST',
    token: activationSession.body.accessJwt,
    payload: handleAdminPayload,
  });
  const changedHandle = await xrpcRequest(handleAdminPath, {
    method: 'POST',
    token: adminToken,
    payload: handleAdminPayload,
  });
  const adminResolvedHandle = await xrpcRequest(
    '/xrpc/com.atproto.identity.resolveHandle?' +
      new URLSearchParams({ handle: handleAdminPayload.handle }),
  );
  if (
    deniedHandle.response.status !== 403 ||
    changedHandle.response.status !== 200 ||
    adminResolvedHandle.body.did !== deletionSession.body.did
  )
    throw new Error(
      'Administrative handle update failed: ' +
        JSON.stringify([
          deniedHandle.body,
          changedHandle.body,
          adminResolvedHandle.body,
        ]),
    );
  const deletionRequest = await xrpcRequest(
    '/xrpc/com.atproto.server.requestAccountDelete',
    {
      method: 'POST',
      token: activationSession.body.accessJwt,
    },
  );
  const deletePath = '/xrpc/com.atproto.server.deleteAccount';
  const deletePayload = {
    did: deletionSession.body.did,
    token: deletionRequest.body.localDeleteToken,
    password: 'Deletion fixture password 123!',
  };
  const wrongDelete = await xrpcRequest(deletePath, {
    method: 'POST',
    payload: { ...deletePayload, password: 'wrong' },
  });
  const deleted = await xrpcRequest(deletePath, {
    method: 'POST',
    payload: deletePayload,
  });
  const reusedDelete = await xrpcRequest(deletePath, {
    method: 'POST',
    payload: deletePayload,
  });
  if (
    deletionRequest.response.status !== 200 ||
    wrongDelete.response.status !== 400 ||
    deleted.response.status !== 200 ||
    reusedDelete.response.status !== 400
  )
    throw new Error(
      'Account deletion failed: ' +
        JSON.stringify([
          deletionRequest.body,
          wrongDelete.body,
          deleted.body,
          reusedDelete.body,
        ]),
    );
  const emailChange = await xrpcRequest(
    '/xrpc/com.atproto.admin.updateAccountEmail',
    {
      method: 'POST',
      token: adminToken,
      payload: { account: targetDid, email: 'credential-new@example.com' },
    },
  );
  const beforeEmailConfirm = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'credential-fixture@example.com',
        password: replacementPassword,
      },
    },
  );
  if (!emailChange.body.localVerifyUrl)
    throw new Error('Missing email change verification');
  const confirmedAdminEmail = await fetch(emailChange.body.localVerifyUrl);
  const replayEmail = await fetch(emailChange.body.localVerifyUrl);
  const afterEmailConfirm = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'credential-new@example.com',
        password: replacementPassword,
      },
    },
  );
  const historyPath = '/xrpc/tools.ozone.hosting.getAccountHistory?';
  const historyParams = new URLSearchParams({ did: targetDid, limit: '1' });
  const identityHistory = await xrpcRequest(historyPath + historyParams, {
    token: adminToken,
  });
  const deniedHistory = await xrpcRequest(historyPath + historyParams, {
    token: memberCredentialSession.body.accessJwt,
  });
  if (
    !identityHistory.body.events?.length ||
    !identityHistory.body.cursor ||
    deniedHistory.response.status !== 403 ||
    identityHistory.body.events[0].createdBy !== adminProtocolSession.body.did
  )
    throw new Error(
      'Identity history failed: ' +
        JSON.stringify([identityHistory.body, deniedHistory.body]),
    );
  historyParams.set('cursor', identityHistory.body.cursor);
  const nextHistory = await xrpcRequest(historyPath + historyParams, {
    token: adminToken,
  });
  if (
    !nextHistory.body.events?.length ||
    (nextHistory.body.events[0].createdAt ===
      identityHistory.body.events[0].createdAt &&
      nextHistory.body.events[0].details.$type ===
        identityHistory.body.events[0].details.$type)
  )
    throw new Error(
      'Identity history pagination failed: ' + JSON.stringify(nextHistory.body),
    );
  const oldEmailSession = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    { token: beforeEmailConfirm.body.accessJwt },
  );
  if (
    emailChange.response.status !== 200 ||
    beforeEmailConfirm.response.status !== 200 ||
    confirmedAdminEmail.status !== 200 ||
    replayEmail.status !== 400 ||
    afterEmailConfirm.response.status !== 200 ||
    oldEmailSession.response.status !== 401
  )
    throw new Error(
      'Administrative email change failed: ' +
        JSON.stringify([
          emailChange.response.status,
          beforeEmailConfirm.response.status,
          confirmedAdminEmail.status,
          replayEmail.status,
          afterEmailConfirm.response.status,
          oldEmailSession.response.status,
        ]),
    );
  const adminInfo = await xrpcRequest(
    '/xrpc/com.atproto.admin.getAccountInfo?' +
      new URLSearchParams({ did: adminProtocolSession.body.did }),
    { token: adminToken },
  );
  const adminSearch = await xrpcRequest(
    '/xrpc/com.atproto.admin.searchAccounts?' +
      new URLSearchParams({ email: 'admin@example.test', limit: '1' }),
    { token: adminToken },
  );
  const adminInfos = await xrpcRequest(
    '/xrpc/com.atproto.admin.getAccountInfos?' +
      new URLSearchParams({ dids: adminProtocolSession.body.did }),
    { token: adminToken },
  );
  const deniedAdmin = await xrpcRequest(
    '/xrpc/com.atproto.admin.searchAccounts',
  );
  if (
    adminProtocolSession.response.status !== 200 ||
    adminInfo.response.status !== 200 ||
    adminInfo.body.email !== 'admin@example.test' ||
    adminSearch.body.accounts?.length !== 1 ||
    adminInfos.body.infos?.[0]?.did !== adminProtocolSession.body.did ||
    deniedAdmin.response.status !== 401
  ) {
    throw new Error(
      'Admin account inspection failed: ' +
        JSON.stringify([
          adminInfo.body,
          adminSearch.body,
          adminInfos.body,
          deniedAdmin.body,
        ]),
    );
  }

  const appPasswordWithoutCsrf = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      payload: { name: 'Social CLI' },
    },
  );
  const createdAppPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Social CLI', privileged: true },
    },
  );
  const appPasswordSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'member-000000000101',
        password: createdAppPassword.body.password,
      },
    },
  );
  const deniedMemberAdmin = await xrpcRequest(
    '/xrpc/com.atproto.admin.searchAccounts',
    {
      token: appPasswordSession.body.accessJwt,
    },
  );
  if (deniedMemberAdmin.response.status !== 403)
    throw new Error('App password accessed site administration');
  const appPasswordGetSession = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    { token: appPasswordSession.body.accessJwt },
  );
  const repoDid = appPasswordSession.body.did;
  const repoToken = appPasswordSession.body.accessJwt;
  const serviceAuth = await xrpcRequest(
    `/xrpc/com.atproto.server.getServiceAuth?${new URLSearchParams({ aud: 'did:web:service.example#appview', lxm: 'app.bsky.feed.getTimeline' })}`,
    { token: repoToken },
  );
  const serviceToken = serviceAuth.body.token?.split('.');
  if (serviceAuth.response.status !== 200 || serviceToken?.length !== 3) {
    throw new Error('Service authentication token was not issued');
  }
  const [serviceHeader, servicePayload, serviceSignature] = serviceToken;
  const serviceClaims = JSON.parse(
    Buffer.from(servicePayload, 'base64url').toString(),
  );
  let keyNumber = 0n;
  for (const character of aliceDidDocument.verificationMethod[0].publicKeyMultibase.slice(
    1,
  )) {
    const digit =
      '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'.indexOf(
        character,
      );
    if (digit < 0) throw new Error('Invalid multibase key');
    keyNumber = keyNumber * 58n + BigInt(digit);
  }
  const multikey = Buffer.from(keyNumber.toString(16).padStart(2, '0'), 'hex');
  const uncompressed = ECDH.convertKey(
    multikey.subarray(2),
    'secp256k1',
    undefined,
    undefined,
    'uncompressed',
  );
  const publicKey = createPublicKey({
    key: {
      kty: 'EC',
      crv: 'secp256k1',
      x: uncompressed.subarray(1, 33).toString('base64url'),
      y: uncompressed.subarray(33).toString('base64url'),
    },
    format: 'jwk',
  });
  if (
    serviceClaims.iss !== repoDid ||
    serviceClaims.aud !== 'did:web:service.example#appview' ||
    serviceClaims.lxm !== 'app.bsky.feed.getTimeline' ||
    !serviceClaims.jti ||
    !verify(
      'sha256',
      Buffer.from(`${serviceHeader}.${servicePayload}`),
      { key: publicKey, dsaEncoding: 'ieee-p1363' },
      Buffer.from(serviceSignature, 'base64url'),
    )
  )
    throw new Error('Service token signature or claims invalid');
  const invalidServiceAuth = await xrpcRequest(
    `/xrpc/com.atproto.server.getServiceAuth?${new URLSearchParams({ aud: 'https://evil.example' })}`,
    { token: repoToken },
  );
  if (invalidServiceAuth.response.status !== 400)
    throw new Error('Invalid service audience accepted');
  const recordInput = {
    repo: repoDid,
    collection: 'com.example.test',
    rkey: 'test-record',
    record: { $type: 'com.example.test', text: 'registro de teste' },
  };
  const deniedRecord = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      payload: recordInput,
    },
  );
  const createdRecord = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: repoToken,
      payload: recordInput,
    },
  );
  const recordQuery = new URLSearchParams({
    repo: repoDid,
    collection: recordInput.collection,
    rkey: recordInput.rkey,
  });
  const loadedRecord = await xrpcRequest(
    `/xrpc/com.atproto.repo.getRecord?${recordQuery}`,
  );
  const staleRecord = await xrpcRequest('/xrpc/com.atproto.repo.putRecord', {
    method: 'POST',
    token: repoToken,
    payload: { ...recordInput, swapRecord: 'invalid' },
  });
  const described = await xrpcRequest(
    `/xrpc/com.atproto.repo.describeRepo?${new URLSearchParams({ repo: repoDid })}`,
  );
  const collectionRepos = await xrpcRequest(
    `/xrpc/com.atproto.sync.listReposByCollection?${new URLSearchParams({ collection: recordInput.collection })}`,
  );
  const existingProof = await fetch(
    `${baseUrl}/xrpc/com.atproto.sync.getRecord?${new URLSearchParams({
      did: repoDid,
      collection: recordInput.collection,
      rkey: createdRecord.body.uri.split('/').at(-1),
    })}`,
  );
  if (
    described.response.status !== 200 ||
    described.body.did !== repoDid ||
    !described.body.collections?.includes(recordInput.collection) ||
    !collectionRepos.body.repos?.some((r) => r.did === repoDid) ||
    existingProof.status !== 200 ||
    (await existingProof.arrayBuffer()).byteLength < 100
  ) {
    throw new Error(
      'Repository description or proof failed: ' +
        JSON.stringify([described.body, collectionRepos.body]),
    );
  }
  const labelAdminCookie = primaryAdminLogin.response.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  const labelInput = { uri: repoDid, val: 'test-label' };
  const deniedLabel = await accountRequest('/site/admin/moderation/labels', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: labelInput,
  });
  const issuedLabel = await accountRequest('/site/admin/moderation/labels', {
    method: 'POST',
    cookie: labelAdminCookie,
    csrfToken: primaryAdminLogin.body.csrfToken,
    payload: labelInput,
  });
  const labelQuery = `/xrpc/com.atproto.label.queryLabels?${new URLSearchParams({ uriPatterns: repoDid })}`;
  const labels = await xrpcRequest(labelQuery);
  const negatedLabel = await accountRequest('/site/admin/moderation/labels', {
    method: 'POST',
    cookie: labelAdminCookie,
    csrfToken: primaryAdminLogin.body.csrfToken,
    payload: { ...labelInput, neg: true },
  });
  const negatedLabels = await xrpcRequest(labelQuery);
  if (
    deniedLabel.response.status !== 403 ||
    issuedLabel.response.status !== 200 ||
    Buffer.from(issuedLabel.body.sig?.$bytes ?? '', 'base64').length !== 64 ||
    !labels.body.labels?.some((l) => l.val === 'test-label') ||
    negatedLabel.response.status !== 200 ||
    !negatedLabels.body.labels?.some((l) => l.val === 'test-label' && l.neg)
  ) {
    throw new Error(
      'Signed label lifecycle failed: ' +
        JSON.stringify([
          deniedLabel.body,
          issuedLabel.body,
          labels.body,
          negatedLabel.body,
        ]),
    );
  }
  const labelFeed = await xrpcRequest(
    '/xrpc/com.atproto.temp.fetchLabels?since=0&limit=250',
  );
  if (
    labelFeed.response.status !== 200 ||
    !labelFeed.body.labels?.some((l) => l.val === 'test-label' && l.neg)
  )
    throw new Error('Historical label feed failed');
  const labelCursor = await xrpcRequest(
    '/xrpc/com.atproto.temp.fetchLabels?since=999999999&limit=1',
  );
  if (
    labelCursor.response.status !== 200 ||
    labelCursor.body.labels?.length !== 0
  )
    throw new Error('Historical label cursor failed');
  const labelFrame = await new Promise((resolve, reject) => {
    const socket = new WebSocket(
      `${baseUrl.replace(/^http/, 'ws')}/xrpc/com.atproto.label.subscribeLabels?cursor=0`,
    );
    socket.binaryType = 'arraybuffer';
    const timeout = setTimeout(() => {
      socket.close();
      reject(new Error('Label stream timed out'));
    }, 15000);
    socket.onmessage = (event) => {
      clearTimeout(timeout);
      socket.close();
      resolve(new Uint8Array(event.data));
    };
    socket.onerror = () => {
      clearTimeout(timeout);
      reject(new Error('Label stream connection failed'));
    };
  });
  if (!new TextDecoder().decode(labelFrame).includes('#labels')) {
    throw new Error('Label stream did not deliver a labels frame');
  }
  const proofResponse = await fetch(
    `${baseUrl}/xrpc/com.atproto.sync.getRecord?${new URLSearchParams({
      did: repoDid,
      collection: 'app.bsky.feed.post',
      rkey: '3jzfcijpj2z2a',
    })}`,
  );
  if (
    proofResponse.status !== 200 ||
    proofResponse.headers.get('content-type') !== 'application/vnd.ipld.car' ||
    (await proofResponse.arrayBuffer()).byteLength < 50
  ) {
    throw new Error('Repository absence proof failed');
  }
  const carResponse = await fetch(
    `${baseUrl}/xrpc/com.atproto.sync.getRepo?${new URLSearchParams({ did: repoDid })}`,
  );
  const carBytes = new Uint8Array(await carResponse.arrayBuffer());
  if (
    deniedRecord.response.status !== 401 ||
    createdRecord.response.status !== 200 ||
    loadedRecord.body.cid !== createdRecord.body.cid ||
    loadedRecord.body.value?.text !== recordInput.record.text ||
    staleRecord.response.status !== 400 ||
    carResponse.status !== 200 ||
    carResponse.headers.get('content-type') !== 'application/vnd.ipld.car' ||
    carBytes.length < 100
  ) {
    throw new Error(
      `AT Protocol repository failed: ${JSON.stringify({ denied: deniedRecord.response.status, created: createdRecord.response.status, createError: createdRecord.body?.error, loaded: loadedRecord.response.status, stale: staleRecord.response.status, car: carResponse.status, carType: carResponse.headers.get('content-type'), carLength: carBytes.length })}\n${workerOutput.slice(-2500)}`,
    );
  }
  const deletedRecord = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: repoToken,
      payload: {
        repo: repoDid,
        collection: recordInput.collection,
        rkey: recordInput.rkey,
        swapRecord: createdRecord.body.cid,
      },
    },
  );
  const missingRecord = await xrpcRequest(
    `/xrpc/com.atproto.repo.getRecord?${recordQuery}`,
  );
  if (
    deletedRecord.response.status !== 200 ||
    missingRecord.response.status !== 400
  ) {
    throw new Error('AT Protocol repository deletion did not persist');
  }
  const batchWrites = ['first', 'second'].map((rkey) => ({
    $type: 'com.atproto.repo.applyWrites#create',
    collection: 'com.example.test',
    rkey,
    value: { $type: 'com.example.test', text: rkey },
  }));
  const rejectedBatch = await xrpcRequest(
    '/xrpc/com.atproto.repo.applyWrites',
    {
      method: 'POST',
      token: repoToken,
      payload: {
        repo: repoDid,
        writes: [...batchWrites, { $type: 'invalid' }],
      },
    },
  );
  const emptyBatchList = await xrpcRequest(
    `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: repoDid, collection: 'com.example.test' })}`,
  );
  const appliedBatch = await xrpcRequest('/xrpc/com.atproto.repo.applyWrites', {
    method: 'POST',
    token: repoToken,
    payload: { repo: repoDid, writes: batchWrites },
  });
  const batchList = await xrpcRequest(
    `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: repoDid, collection: 'com.example.test' })}`,
  );
  if (
    rejectedBatch.response.status !== 400 ||
    emptyBatchList.body.records?.length !== 0 ||
    appliedBatch.response.status !== 200 ||
    appliedBatch.body.results?.length !== 2 ||
    batchList.body.records?.length !== 2
  ) {
    throw new Error('AT Protocol batch writes were not atomic');
  }
  const latestCommit = await xrpcRequest(
    `/xrpc/com.atproto.sync.getLatestCommit?${new URLSearchParams({ did: repoDid })}`,
  );
  const repoStatus = await xrpcRequest(
    `/xrpc/com.atproto.sync.getRepoStatus?${new URLSearchParams({ did: repoDid })}`,
  );
  const listedRepos = await xrpcRequest('/xrpc/com.atproto.sync.listRepos');
  const blockResponse = await fetch(
    `${baseUrl}/xrpc/com.atproto.sync.getBlocks?${new URLSearchParams({ did: repoDid, cids: latestCommit.body.cid })}`,
  );
  const historicalBlock = await fetch(
    `${baseUrl}/xrpc/com.atproto.sync.getBlocks?${new URLSearchParams({ did: repoDid, cids: createdRecord.body.cid })}`,
  );
  if (
    latestCommit.body.cid !== appliedBatch.body.commit?.cid ||
    repoStatus.body.rev !== latestCommit.body.rev ||
    !listedRepos.body.repos?.some((repo) => repo.did === repoDid) ||
    blockResponse.status !== 200 ||
    blockResponse.headers.get('content-type') !== 'application/vnd.ipld.car' ||
    historicalBlock.status !== 200
  ) {
    throw new Error(
      'AT Protocol synchronization did not return the signed history',
    );
  }
  // A reconnecting relay can replay a signed repository commit over WebSocket.
  const streamFrame = await new Promise((resolve, reject) => {
    const socket = new WebSocket(
      `${baseUrl.replace(/^http/, 'ws')}/xrpc/com.atproto.sync.subscribeRepos?cursor=0`,
    );
    socket.binaryType = 'arraybuffer';
    const timeout = setTimeout(() => {
      socket.close();
      reject(new Error('Timed out waiting for a repository stream frame'));
    }, 15000);
    socket.onmessage = (event) => {
      clearTimeout(timeout);
      socket.close();
      resolve(new Uint8Array(event.data));
    };
    socket.onerror = () => {
      clearTimeout(timeout);
      reject(new Error('Repository stream connection failed'));
    };
  });
  if (
    streamFrame.length < 20 ||
    !new TextDecoder().decode(streamFrame).includes('#commit')
  ) {
    throw new Error('Repository stream did not deliver a commit frame');
  }
  const actorPreferencesBeforeWrite = await xrpcRequest(
    '/xrpc/app.bsky.actor.getPreferences',
    { token: appPasswordSession.body.accessJwt },
  );
  const actorPreferencesWrite = await xrpcRequest(
    '/xrpc/app.bsky.actor.putPreferences',
    {
      method: 'POST',
      token: appPasswordSession.body.accessJwt,
      payload: {
        preferences: [
          {
            $type: 'app.bsky.actor.defs#adultContentPref',
            enabled: false,
          },
        ],
      },
    },
  );
  const actorPreferencesAfterWrite = await xrpcRequest(
    '/xrpc/app.bsky.actor.getPreferences',
    { token: appPasswordSession.body.accessJwt },
  );
  const invalidActorPreferences = await xrpcRequest(
    '/xrpc/app.bsky.actor.putPreferences',
    {
      method: 'POST',
      token: appPasswordSession.body.accessJwt,
      payload: { preferences: [{ $type: 'com.atproto.server.createSession' }] },
    },
  );
  const socialPreferencesAfterAtprotoWrite = await accountRequest(
    '/social/preferences',
    { cookie: aliceCookie },
  );
  const rotatedAppPasswordSession = await xrpcRequest(
    '/xrpc/com.atproto.server.refreshSession',
    { method: 'POST', token: appPasswordSession.body.refreshJwt },
  );
  const replayedRefreshSession = await xrpcRequest(
    '/xrpc/com.atproto.server.refreshSession',
    { method: 'POST', token: appPasswordSession.body.refreshJwt },
  );
  const deletedAppPasswordSession = await xrpcRequest(
    '/xrpc/com.atproto.server.deleteSession',
    { method: 'POST', token: rotatedAppPasswordSession.body.refreshJwt },
  );
  const sessionAfterDelete = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    { token: rotatedAppPasswordSession.body.accessJwt },
  );
  const sharedAccountPasswordSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'member@example.com',
        password: 'Correct Horse Battery Staple!',
      },
    },
  );
  const authHeadersPreflight = await fetch(
    `${baseUrl}/xrpc/com.atproto.server.getSession`,
    {
      method: 'OPTIONS',
      headers: {
        Origin: 'http://localhost:5173',
        'Access-Control-Request-Method': 'GET',
        'Access-Control-Request-Headers': 'authorization',
      },
    },
  );
  const listedAppPasswords = await accountRequest(
    '/xrpc/com.atproto.server.listAppPasswords',
    { cookie: aliceCookie },
  );
  const duplicateAppPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Social CLI' },
    },
  );
  const bobAppPasswordsLogin = await jsonRequest('/__local/test-session', {
    account: 'bob',
  });
  const bobAppPasswordsCookie = bobAppPasswordsLogin.response.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  const bobAppPasswords = await accountRequest(
    '/xrpc/com.atproto.server.listAppPasswords',
    { cookie: bobAppPasswordsCookie },
  );
  const revokeWithoutCsrf = await accountRequest(
    '/xrpc/com.atproto.server.revokeAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      payload: { name: 'Social CLI' },
    },
  );
  const revokedAppPassword = await accountRequest(
    '/xrpc/com.atproto.server.revokeAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Social CLI' },
    },
  );
  const sessionAfterPasswordRevoke = await xrpcRequest(
    '/xrpc/com.atproto.server.getSession',
    { token: rotatedAppPasswordSession.body.accessJwt },
  );
  const appPasswordsAfterRevoke = await accountRequest(
    '/xrpc/com.atproto.server.listAppPasswords',
    { cookie: aliceCookie },
  );
  if (
    appPasswordWithoutCsrf.response.status !== 403 ||
    createdAppPassword.response.status !== 200 ||
    !createdAppPassword.body.password ||
    createdAppPassword.body.name !== 'Social CLI' ||
    createdAppPassword.body.privileged !== true ||
    listedAppPasswords.response.status !== 200 ||
    listedAppPasswords.body.passwords?.length !== 1 ||
    listedAppPasswords.body.passwords[0]?.privileged !== true ||
    'password' in (listedAppPasswords.body.passwords[0] ?? {}) ||
    duplicateAppPassword.response.status !== 409 ||
    bobAppPasswords.response.status !== 200 ||
    bobAppPasswords.body.passwords?.length !== 0 ||
    revokeWithoutCsrf.response.status !== 403 ||
    revokedAppPassword.response.status !== 200 ||
    appPasswordsAfterRevoke.body.passwords?.length !== 0 ||
    appPasswordSession.response.status !== 200 ||
    !appPasswordSession.body.accessJwt ||
    !appPasswordSession.body.refreshJwt ||
    appPasswordGetSession.response.status !== 200 ||
    appPasswordGetSession.body.did !== appPasswordSession.body.did ||
    actorPreferencesBeforeWrite.response.status !== 200 ||
    actorPreferencesBeforeWrite.body.preferences?.length !== 0 ||
    actorPreferencesWrite.response.status !== 200 ||
    actorPreferencesAfterWrite.response.status !== 200 ||
    actorPreferencesAfterWrite.body.preferences?.[0]?.$type !==
      'app.bsky.actor.defs#adultContentPref' ||
    invalidActorPreferences.response.status !== 400 ||
    socialPreferencesAfterAtprotoWrite.body.preferences?.adultContentEnabled !==
      false ||
    socialPreferencesAfterAtprotoWrite.body.preferences?.feedViewPrefs
      ?.following?.hideReplies !== true ||
    rotatedAppPasswordSession.response.status !== 200 ||
    replayedRefreshSession.response.status !== 401 ||
    deletedAppPasswordSession.response.status !== 200 ||
    sessionAfterDelete.response.status !== 401 ||
    sharedAccountPasswordSession.response.status !== 200 ||
    !sharedAccountPasswordSession.body.accessJwt ||
    sessionAfterPasswordRevoke.response.status !== 401 ||
    !authHeadersPreflight.headers
      .get('Access-Control-Allow-Headers')
      ?.toLowerCase()
      .includes('authorization')
  ) {
    throw new Error(
      `AT Protocol app-password create/list/revoke boundaries failed: ${JSON.stringify(
        {
          createWithoutCsrf: [
            appPasswordWithoutCsrf.response.status,
            appPasswordWithoutCsrf.body,
          ],
          create: [createdAppPassword.response.status, createdAppPassword.body],
          list: [listedAppPasswords.response.status, listedAppPasswords.body],
          duplicate: [
            duplicateAppPassword.response.status,
            duplicateAppPassword.body,
          ],
          bob: [bobAppPasswords.response.status, bobAppPasswords.body],
          revokeWithoutCsrf: [
            revokeWithoutCsrf.response.status,
            revokeWithoutCsrf.body,
          ],
          revoke: [revokedAppPassword.response.status, revokedAppPassword.body],
          afterRevoke: [
            appPasswordsAfterRevoke.response.status,
            appPasswordsAfterRevoke.body,
          ],
          session: [
            appPasswordSession.response.status,
            appPasswordGetSession.response.status,
            rotatedAppPasswordSession.response.status,
            replayedRefreshSession.response.status,
            deletedAppPasswordSession.response.status,
            sessionAfterDelete.response.status,
            sessionAfterPasswordRevoke.response.status,
          ],
          actorPreferences: [
            actorPreferencesBeforeWrite.response.status,
            actorPreferencesWrite.response.status,
            actorPreferencesAfterWrite.response.status,
            invalidActorPreferences.response.status,
          ],
          sharedAccountPassword: sharedAccountPasswordSession.response.status,
          authorizationPreflight: authHeadersPreflight.status,
        },
      )}\n${workerOutput}`,
    );
  }

  const publicStoreCatalog = await storeRequest(
    '/games/all?q=teste&genre=Aventura',
  );
  const publicStoreGame = await storeRequest('/games/find/99001');
  const invalidStorePage = await storeRequest('/games/all?page=-1');
  const storeCheckoutPreflight = await fetch(`${baseUrl}/orders/checkout`, {
    method: 'OPTIONS',
    headers: {
      Origin: 'http://localhost:5176',
      'Access-Control-Request-Method': 'POST',
      'Access-Control-Request-Headers':
        'content-type,x-csrf-token,idempotency-key',
    },
  });
  if (
    publicStoreCatalog.response.status !== 200 ||
    publicStoreCatalog.body.totalElements !== 1 ||
    publicStoreCatalog.body.content?.[0]?.id !== 99001 ||
    publicStoreGame.response.status !== 200 ||
    publicStoreGame.body.price !== 12.99 ||
    invalidStorePage.response.status !== 400 ||
    invalidStorePage.body.code !== 'INVALID_PAGINATION' ||
    storeCheckoutPreflight.status !== 204 ||
    !storeCheckoutPreflight.headers
      .get('Access-Control-Allow-Headers')
      ?.toLowerCase()
      .includes('idempotency-key')
  ) {
    throw new Error('Public store catalog/search/details or validation failed');
  }
  for (const [path, code] of [
    ['/games/all?page=not-a-number', 'INVALID_QUERY'],
    ['/games/all?size=0', 'INVALID_PAGINATION'],
    ['/games/all?size=101', 'INVALID_PAGINATION'],
    ['/games/all?sort=unsafe', 'INVALID_PAGINATION'],
    ['/games/find/2147483647', 'GAME_NOT_FOUND'],
    ['/orders/missing-order', 'AUTH_REQUIRED'],
  ]) {
    const result = await storeRequest(path);
    if (result.response.status < 400 || result.body.code !== code)
      throw new Error(
        'Store validation failed: ' +
          JSON.stringify({
            path,
            status: result.response.status,
            body: result.body,
          }),
      );
  }
  for (const sort of ['title,asc', 'title,desc', 'id,asc', 'id,desc']) {
    const result = await storeRequest(
      '/games/all?' + new URLSearchParams({ sort, size: '1' }),
    );
    if (result.response.status !== 200 || result.body.content.length > 1)
      throw new Error('Store sorting failed: ' + sort);
  }
  const emptyCatalog = await storeRequest(
    '/games/all?q=missing-catalog-fixture',
  );
  if (
    emptyCatalog.response.status !== 200 ||
    emptyCatalog.body.totalPages !== 0 ||
    emptyCatalog.body.content.length !== 0
  )
    throw new Error('Empty store catalog pagination failed');
  const wrongStoreMethod = await storeRequest('/games/all', {
    method: 'DELETE',
  });
  if (
    wrongStoreMethod.response.status !== 405 ||
    wrongStoreMethod.body.code !== 'METHOD_NOT_ALLOWED'
  )
    throw new Error('Store method guard failed');
  const guestWishlist = await storeRequest('/wishlist/me');
  const guestCheckout = await storeRequest('/orders/checkout', {
    method: 'POST',
    payload: { gameIds: [99001], paymentMethod: 'CARD', redeemPoints: false },
  });
  if (
    guestWishlist.response.status !== 401 ||
    guestCheckout.response.status !== 401
  ) {
    throw new Error('Store account-only routes accepted a guest');
  }
  const wishlistWithoutCsrf = await storeRequest('/wishlist/99001', {
    method: 'POST',
    cookie: aliceCookie,
    payload: {},
    csrf: false,
  });
  const aliceWishlistAdd = await storeRequest('/wishlist/99001', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: {},
  });
  const aliceWishlist = await storeRequest('/wishlist/me', {
    cookie: aliceCookie,
  });
  if (
    wishlistWithoutCsrf.response.status !== 403 ||
    wishlistWithoutCsrf.body.code !== 'CSRF_INVALID' ||
    aliceWishlistAdd.response.status !== 200 ||
    aliceWishlist.body.length !== 1 ||
    aliceWishlist.body[0]?.id !== 99001
  ) {
    throw new Error('Store wishlist CSRF or account isolation failed');
  }
  const aliceCheckout = await storeRequest('/orders/checkout', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    idempotencyKey: 'checkout-alice-first-purchase-0001',
    payload: { gameIds: [99001], paymentMethod: 'CARD', redeemPoints: false },
  });
  const checkoutReplay = await storeRequest('/orders/checkout', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    idempotencyKey: 'checkout-alice-first-purchase-0001',
    payload: { gameIds: [99001], paymentMethod: 'CARD', redeemPoints: false },
  });
  const checkoutKeyPayloadMismatch = await storeRequest('/orders/checkout', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    idempotencyKey: 'checkout-alice-first-purchase-0001',
    payload: { gameIds: [99001], paymentMethod: 'STRIPE', redeemPoints: false },
  });
  const invalidIdempotencyKey = await storeRequest('/orders/checkout', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    idempotencyKey: 'bad key',
    payload: { gameIds: [99002], paymentMethod: 'CARD', redeemPoints: false },
  });
  const duplicateCheckout = await storeRequest('/orders/checkout', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: { gameIds: [99001], paymentMethod: 'CARD', redeemPoints: false },
  });
  const alicePurchases = await storeRequest('/purchases/me', {
    cookie: aliceCookie,
  });
  const aliceOrders = await storeRequest('/orders/me', { cookie: aliceCookie });
  const aliceRewards = await storeRequest('/rewards/me', {
    cookie: aliceCookie,
  });
  if (
    aliceCheckout.response.status !== 201 ||
    aliceCheckout.body.total !== 12.99 ||
    !aliceCheckout.body.paymentReference?.startsWith('DEMO-') ||
    checkoutReplay.response.status !== 200 ||
    checkoutReplay.body.id !== aliceCheckout.body.id ||
    checkoutKeyPayloadMismatch.response.status !== 409 ||
    checkoutKeyPayloadMismatch.body.code !== 'IDEMPOTENCY_KEY_REUSED' ||
    invalidIdempotencyKey.response.status !== 400 ||
    invalidIdempotencyKey.body.code !== 'INVALID_IDEMPOTENCY_KEY' ||
    duplicateCheckout.response.status !== 409 ||
    duplicateCheckout.body.code !== 'ALREADY_OWNED' ||
    alicePurchases.response.status !== 200 ||
    alicePurchases.body.length !== 1 ||
    aliceOrders.response.status !== 200 ||
    aliceOrders.body[0]?.id !== aliceCheckout.body.id ||
    aliceRewards.response.status !== 200 ||
    aliceRewards.body.balance !== 129
  ) {
    throw new Error('Store checkout receipt/library/rewards regression failed');
  }
  const concurrentCheckouts = await Promise.all(
    [99002, 99003].map((gameId, index) =>
      storeRequest('/orders/checkout', {
        method: 'POST',
        cookie: aliceCookie,
        csrfToken: aliceSession.csrfToken,
        idempotencyKey: `checkout-alice-concurrent-${index}-0001`,
        payload: {
          gameIds: [gameId],
          paymentMethod: 'CARD',
          redeemPoints: true,
        },
      }),
    ),
  );
  const rewardsAfterConcurrentCheckouts = await storeRequest('/rewards/me', {
    cookie: aliceCookie,
  });
  const successfulConcurrentCheckouts = concurrentCheckouts.filter(
    ({ response }) => response.status === 201,
  );
  if (
    successfulConcurrentCheckouts.length < 1 ||
    concurrentCheckouts.some(
      ({ response }) => ![201, 409].includes(response.status),
    ) ||
    successfulConcurrentCheckouts.filter(({ body }) => body.pointsRedeemed > 0)
      .length > 1 ||
    rewardsAfterConcurrentCheckouts.response.status !== 200 ||
    rewardsAfterConcurrentCheckouts.body.balance < 0
  ) {
    throw new Error(
      `Concurrent store checkouts violated reward balance invariants: ${JSON.stringify({ concurrentCheckouts, rewards: rewardsAfterConcurrentCheckouts.body })}`,
    );
  }
  const mediaPreflight = await fetch(`${baseUrl}/social/media`, {
    method: 'OPTIONS',
    headers: {
      Origin: 'http://localhost:5173',
      'Access-Control-Request-Method': 'POST',
      'Access-Control-Request-Headers': 'x-csrf-token',
    },
  });
  if (
    mediaPreflight.status !== 204 ||
    !mediaPreflight.headers
      .get('Access-Control-Allow-Headers')
      ?.includes('X-CSRF-Token')
  ) {
    throw new Error('Social media upload CORS preflight failed');
  }
  const unauthenticatedMediaForm = new FormData();
  unauthenticatedMediaForm.set(
    'file',
    new Blob(['x'], { type: 'image/png' }),
    'x.png',
  );
  const unauthenticatedMedia = await fetch(`${baseUrl}/social/media`, {
    method: 'POST',
    headers: { Origin: 'http://localhost:5173' },
    body: unauthenticatedMediaForm,
  });
  if (unauthenticatedMedia.status !== 401) {
    throw new Error('Social accepted an image upload without an account');
  }
  const invalidImageForm = new FormData();
  invalidImageForm.set(
    'file',
    new Blob(['not an image'], { type: 'image/png' }),
    'spoof.png',
  );
  const invalidImage = await fetch(`${baseUrl}/social/media`, {
    method: 'POST',
    headers: {
      Origin: 'http://localhost:5173',
      Cookie: aliceCookie,
      'X-CSRF-Token': aliceSession.csrfToken,
    },
    body: invalidImageForm,
  });
  if (invalidImage.status !== 415) {
    throw new Error('Social accepted an image with a spoofed MIME signature');
  }
  const oversizedImageForm = new FormData();
  const oversizedImageBytes = new Uint8Array(5 * 1024 * 1024 + 1);
  oversizedImageBytes.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  oversizedImageForm.set(
    'file',
    new Blob([oversizedImageBytes], { type: 'image/png' }),
    'too-large.png',
  );
  const oversizedImage = await fetch(`${baseUrl}/social/media`, {
    method: 'POST',
    headers: {
      Origin: 'http://localhost:5173',
      Cookie: aliceCookie,
      'X-CSRF-Token': aliceSession.csrfToken,
    },
    body: oversizedImageForm,
  });
  if (oversizedImage.status !== 413) {
    throw new Error('Social accepted an image above the 5 MiB limit');
  }
  const imageBytes = await readFile(
    new URL(
      '../../apps/web/public/images/platform/social-feedback.png',
      import.meta.url,
    ),
  );
  const mediaHeaders = {
    Origin: 'http://localhost:5173',
    Cookie: aliceCookie,
    'X-CSRF-Token': aliceSession.csrfToken,
  };
  const mediaCases = [
    { form: new FormData(), status: 400, code: 'MISSING_FILE' },
    {
      form: (() => {
        const f = new FormData();
        f.set('file', 'text');
        return f;
      })(),
      status: 400,
      code: 'MISSING_FILE',
    },
    {
      form: (() => {
        const f = new FormData();
        f.set('file', new Blob([], { type: 'image/png' }), 'empty.png');
        return f;
      })(),
      status: 413,
      code: 'MEDIA_TOO_LARGE',
    },
    {
      form: (() => {
        const f = new FormData();
        f.set(
          'file',
          new Blob([imageBytes], { type: 'image/jpeg' }),
          'wrong.jpg',
        );
        return f;
      })(),
      status: 415,
      code: 'IMAGE_TYPE_MISMATCH',
    },
  ];
  for (const { form, status, code } of mediaCases) {
    const response = await fetch(`${baseUrl}/social/media`, {
      method: 'POST',
      headers: mediaHeaders,
      body: form,
    });
    const body = await response.json();
    if (response.status !== status || body.code !== code)
      throw new Error(
        `Media validation failed: ${code}: ${JSON.stringify(body)}`,
      );
  }
  const invalidMediaType = await fetch(`${baseUrl}/social/media`, {
    method: 'POST',
    headers: { ...mediaHeaders, 'Content-Type': 'application/json' },
    body: '{}',
  });
  if (invalidMediaType.status !== 415)
    throw new Error('Media accepted a non-multipart body');
  const validImageForm = new FormData();
  validImageForm.set(
    'file',
    new Blob([imageBytes], { type: 'image/png' }),
    '../../social-feedback.png',
  );
  const validImageResponse = await fetch(`${baseUrl}/social/media`, {
    method: 'POST',
    headers: {
      Origin: 'http://localhost:5173',
      Cookie: aliceCookie,
      'X-CSRF-Token': aliceSession.csrfToken,
    },
    body: validImageForm,
  });
  const uploadedImage = await validImageResponse.json();
  if (
    validImageResponse.status !== 200 ||
    uploadedImage.contentType !== 'image/png' ||
    uploadedImage.byteSize !== imageBytes.byteLength ||
    uploadedImage.originalName !== 'social-feedback.png' ||
    !uploadedImage.sha256 ||
    !uploadedImage.url.includes('/social/media/')
  ) {
    throw new Error(
      `Social did not store a validated image: ${JSON.stringify(uploadedImage)}`,
    );
  }
  const privateImage = await fetch(
    uploadedImage.url.replace('localhost', '127.0.0.1'),
  );
  if (privateImage.status !== 404) {
    throw new Error(
      `Unpublished social media was available to anonymous visitors: ${privateImage.status} ${await privateImage.text()}\n${workerOutput}`,
    );
  }
  const aliceMediaLibrary = await fetch(`${baseUrl}/social/media`, {
    headers: {
      Origin: 'http://localhost:5173',
      Cookie: aliceCookie,
    },
  });
  const aliceMedia = await aliceMediaLibrary.json();
  if (
    aliceMediaLibrary.status !== 200 ||
    aliceMedia.length !== 1 ||
    aliceMedia[0].id !== uploadedImage.id
  ) {
    throw new Error('Uploaded media did not appear in the owner’s library');
  }

  const invalidCsrf = await jsonRequest(
    '/social/posts',
    { title: 'Post CSRF', bodyMarkdown: 'Não deve publicar' },
    { cookie: aliceCookie, csrfToken: 'wrong-token' },
  );
  if (
    invalidCsrf.response.status !== 403 ||
    invalidCsrf.body.code !== 'CSRF_INVALID'
  ) {
    throw new Error('Social accepted a post without the session CSRF token');
  }

  const createInput = {
    title: 'Publicação de teste',
    bodyMarkdown: 'Conteúdo de teste',
    postType: 'discussion',
    topic: 'games',
  };
  for (const [payload, status, code] of [
    [{ ...createInput, title: '' }, 400, 'INVALID_CONTENT'],
    [{ ...createInput, postType: 'unknown' }, 400, 'INVALID_CONTENT'],
    [{ ...createInput, topic: '' }, 400, 'INVALID_CONTENT'],
    [
      { ...createInput, bodyMarkdown: 'x'.repeat(17000) },
      413,
      'PAYLOAD_TOO_LARGE',
    ],
    [
      { ...createInput, projectUrl: 'javascript:alert(1)' },
      400,
      'INVALID_PROJECT_URL',
    ],
    [{ ...createInput, quotePostId: 'invalid' }, 400, 'INVALID_QUOTE'],
    [
      { ...createInput, quotePostId: '00000000-0000-4000-8000-000000000004' },
      404,
      'QUOTE_NOT_FOUND',
    ],
    [
      { ...createInput, bodyMarkdown: '![x](/social/media/invalid)' },
      400,
      'INVALID_MEDIA_URL',
    ],
    [
      {
        ...createInput,
        bodyMarkdown:
          '![x](/social/media/00000000-0000-4000-8000-000000000099)',
      },
      400,
      'MEDIA_NOT_OWNED',
    ],
  ]) {
    const result = await jsonRequest('/social/posts', payload, {
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    });
    if (result.response.status !== status || result.body.code !== code)
      throw new Error(
        `Post creation validation failed: ${code}: ${JSON.stringify(result.body)}`,
      );
  }
  const alicePost = await jsonRequest(
    '/social/posts',
    {
      title: 'Jogo da Alice',
      bodyMarkdown: `## Protótipo\n\nProjeto **feito por Alice**.\n\n![Imagem enviada](${uploadedImage.url})`,
      projectUrl: 'https://example.com/alice-game',
    },
    { cookie: aliceCookie, csrfToken: aliceSession.csrfToken },
  );
  if (alicePost.response.status !== 200 || !alicePost.body.id) {
    throw new Error('Alice could not publish a valid project');
  }
  const publicPostDetail = await accountRequest(
    `/social/posts/${alicePost.body.id}`,
  );
  const anonymousPostDetail = await accountRequest(
    `/social/posts/${alicePost.body.id}`,
    { method: 'GET' },
  );
  const aliceEdit = await accountRequest(`/social/posts/${alicePost.body.id}`, {
    method: 'PATCH',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: {
      title: 'Jogo da Alice atualizado',
      bodyMarkdown: `## Protótipo atualizado\n\nProjeto **feito por Alice**.\n\n![Imagem enviada](${uploadedImage.url})`,
      projectUrl: 'https://example.com/alice-game-v2',
      postType: 'project',
      topic: 'games',
    },
  });
  const updatedPostDetail = await accountRequest(
    `/social/posts/${alicePost.body.id}`,
  );
  const nativeRecords = await xrpcRequest(
    `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: repoDid, collection: 'app.bsky.feed.post' })}`,
  );
  const labelPostUri = nativeRecords.body.records?.[0]?.uri;
  const postLabel = await accountRequest('/site/admin/moderation/labels', {
    method: 'POST',
    cookie: labelAdminCookie,
    csrfToken: primaryAdminLogin.body.csrfToken,
    payload: { uri: labelPostUri, val: 'review-label' },
  });
  const labeledPosts = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPosts?${new URLSearchParams({ uris: labelPostUri })}`,
  );
  if (
    postLabel.response.status !== 200 ||
    !labeledPosts.body.posts?.[0]?.labels?.some((l) => l.val === 'review-label')
  ) {
    throw new Error(
      'Post label hydration failed: ' +
        JSON.stringify([postLabel.body, labeledPosts.body]),
    );
  }
  if (
    !nativeRecords.body.records?.some((record) =>
      record.value.text.includes('Jogo da Alice atualizado'),
    )
  ) {
    throw new Error('Native post edits did not update the signed repository');
  }
  const integrationPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Integration test', privileged: true },
    },
  );
  const integrationSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: repoDid,
        password: integrationPassword.body.password,
      },
    },
  );
  const integrationToken = integrationSession.body.accessJwt;
  for (const [method, field] of [
    ['reserveSigningKey', 'signingKey'],
    ['reserveKemKey', 'kemKey'],
  ]) {
    const path = '/xrpc/com.atproto.server.' + method;
    const valid = await xrpcRequest(path, {
      method: 'POST',
      payload: { did: 'did:plc:abcdefghijklmnopqrstuvwx' },
    });
    const repeated = await xrpcRequest(path, {
      method: 'POST',
      payload: { did: 'did:plc:abcdefghijklmnopqrstuvwx' },
    });
    const other = await xrpcRequest(path, {
      method: 'POST',
      payload: { did: 'did:plc:bcdefghijklmnopqrstuvwxy' },
    });
    const invalid = await xrpcRequest(path, {
      method: 'POST',
      payload: { did: 'did:web:example.com' },
    });
    const wrongMethod = await xrpcRequest(path);
    if (
      valid.response.status !== 200 ||
      !valid.body[field] ||
      valid.body[field] !== repeated.body[field] ||
      valid.body[field] === other.body[field] ||
      invalid.response.status !== 400 ||
      wrongMethod.response.status !== 405
    ) {
      throw new Error(
        'DID key reservation failed: ' +
          JSON.stringify([method, valid.body, invalid.body, wrongMethod.body]),
      );
    }
  }
  const topicSearch = '/xrpc/app.bsky.feed.searchTopics';
  for (const [query, status] of [
    ['', 200],
    ['?q=games&limit=1', 200],
    ['?limit=0', 400],
    ['?limit=101', 400],
    ['?limit=abc', 400],
    ['?q=' + 'a'.repeat(101), 400],
  ]) {
    const result = await xrpcRequest(topicSearch + query);
    if (
      result.response.status !== status ||
      (status === 200 && !Array.isArray(result.body.topics))
    ) {
      throw new Error(
        'Topic search contract failed: ' +
          JSON.stringify({
            query,
            status: result.response.status,
            body: result.body,
          }),
      );
    }
  }
  const authenticatedTopics = await xrpcRequest(topicSearch + '?q=games', {
    token: integrationToken,
  });
  const invalidTopics = await xrpcRequest(topicSearch, {
    token: 'invalid-token',
  });
  if (
    authenticatedTopics.response.status !== 200 ||
    invalidTopics.response.status !== 401
  ) {
    throw new Error('Topic search authorization failed');
  }
  const recommended = await xrpcRequest(
    '/xrpc/com.atproto.identity.getRecommendedDidCredentials',
    { token: integrationToken },
  );
  const anonymousCredentials = await xrpcRequest(
    '/xrpc/com.atproto.identity.getRecommendedDidCredentials',
  );
  if (
    recommended.response.status !== 200 ||
    !recommended.body.verificationMethods?.atproto?.startsWith('did:key:z') ||
    recommended.body.services?.atproto_pds?.type !==
      'AtprotoPersonalDataServer' ||
    !recommended.body.alsoKnownAs?.[0]?.startsWith('at://') ||
    anonymousCredentials.response.status !== 401
  ) {
    throw new Error(
      'Recommended DID credentials failed: ' + JSON.stringify(recommended.body),
    );
  }

  const federatedFollow = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.graph.follow',
        record: {
          $type: 'app.bsky.graph.follow',
          subject: 'did:plc:abcdefghijklmnopqrstuvwx',
          createdAt: new Date().toISOString(),
        },
      },
    },
  );
  const federatedTimeline = await xrpcRequest(
    '/xrpc/app.bsky.feed.getTimeline',
    { token: integrationToken },
  );
  const federatedFollowing = await xrpcRequest(
    '/xrpc/app.bsky.graph.getFollows?' +
      new URLSearchParams({ actor: repoDid }),
  );
  if (
    federatedFollow.response.status !== 200 ||
    !federatedTimeline.body.feed?.some((item) => item.post.uri === remoteUri) ||
    !federatedFollowing.body.follows?.some(
      (item) => item.did === 'did:plc:abcdefghijklmnopqrstuvwx',
    )
  ) {
    throw new Error(
      'Federated follow timeline failed: ' +
        JSON.stringify([
          federatedFollow.body,
          federatedTimeline.body,
          federatedFollowing.body,
        ]),
    );
  }
  const removedFederatedFollow = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.graph.follow',
        rkey: federatedFollow.body.uri.split('/').at(-1),
      },
    },
  );
  if (removedFederatedFollow.response.status !== 200)
    throw new Error('Federated unfollow failed');
  const emailSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'recovery@example.com',
        password: 'Nova senha de teste 456',
      },
    },
  );
  const emailAccess = emailSession.body.accessJwt;
  const noEmailAccess = await xrpcRequest(
    '/xrpc/com.atproto.server.requestEmailUpdate',
    {
      method: 'POST',
    },
  );
  const emailUpdate = await xrpcRequest(
    '/xrpc/com.atproto.server.requestEmailUpdate',
    {
      method: 'POST',
      token: emailAccess,
    },
  );
  const wrongEmailUpdate = await xrpcRequest(
    '/xrpc/com.atproto.server.updateEmail',
    {
      method: 'POST',
      token: emailAccess,
      payload: { email: 'new-recovery@example.com', token: 'x'.repeat(64) },
    },
  );
  const stagedEmail = await xrpcRequest(
    '/xrpc/com.atproto.server.updateEmail',
    {
      method: 'POST',
      token: emailAccess,
      payload: {
        email: 'new-recovery@example.com',
        token: emailUpdate.body.localToken,
      },
    },
  );
  const confirmedEmail = await xrpcRequest(
    '/xrpc/com.atproto.server.confirmEmail',
    {
      method: 'POST',
      token: emailAccess,
      payload: {
        email: 'new-recovery@example.com',
        token: stagedEmail.body.localToken,
      },
    },
  );
  const newEmailLogin = await jsonRequest('/auth/email/login', {
    email: 'new-recovery@example.com',
    password: 'Nova senha de teste 456',
  });
  if (
    noEmailAccess.response.status !== 401 ||
    emailUpdate.response.status !== 200 ||
    wrongEmailUpdate.response.status !== 400 ||
    stagedEmail.response.status !== 200 ||
    confirmedEmail.response.status !== 200 ||
    newEmailLogin.response.status !== 200
  ) {
    throw new Error(
      'Shared email update failed: ' +
        JSON.stringify([
          noEmailAccess.response.status,
          emailUpdate.response.status,
          wrongEmailUpdate.response.status,
          stagedEmail.response.status,
          confirmedEmail.response.status,
          newEmailLogin.response.status,
        ]),
    );
  }
  const scopedSuggestions = await xrpcRequest(
    '/xrpc/app.bsky.graph.getSuggestedFollowsByActor?' +
      new URLSearchParams({ actor: repoDid }),
    { token: integrationToken },
  );
  const invalidSuggestions = await xrpcRequest(
    '/xrpc/app.bsky.graph.getSuggestedFollowsByActor?actor=missing',
  );
  if (
    scopedSuggestions.response.status !== 200 ||
    !Array.isArray(scopedSuggestions.body.suggestions) ||
    scopedSuggestions.body.suggestions.some((a) => a.did === repoDid) ||
    invalidSuggestions.response.status !== 404
  ) {
    throw new Error(
      'Scoped follow suggestions failed: ' +
        JSON.stringify(scopedSuggestions.body),
    );
  }
  const renamedSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'new-recovery@example.com',
        password: 'Nova senha de teste 456',
      },
    },
  );
  const rename = await xrpcRequest('/xrpc/com.atproto.identity.updateHandle', {
    method: 'POST',
    token: renamedSession.body.accessJwt,
    payload: { handle: 'recovery-tester.social.baudeberries.com' },
  });
  const reservedHandle = await xrpcRequest(
    '/xrpc/com.atproto.identity.updateHandle',
    {
      method: 'POST',
      token: renamedSession.body.accessJwt,
      payload: { handle: 'admin.social.baudeberries.com' },
    },
  );
  const resolvedHandle = await xrpcRequest(
    '/xrpc/com.atproto.identity.resolveHandle?handle=recovery-tester.social.baudeberries.com',
  );
  if (
    rename.response.status !== 200 ||
    reservedHandle.response.status !== 400 ||
    resolvedHandle.body.did !== renamedSession.body.did
  ) {
    throw new Error(
      'Managed handle update failed: ' +
        JSON.stringify([
          rename.response.status,
          reservedHandle.response.status,
          resolvedHandle.body,
        ]),
    );
  }
  // Identity routes must reject unsupported methods and malformed inputs before mutation.
  const handleRoute = '/xrpc/com.atproto.identity.updateHandle';
  const availabilityRoute = '/xrpc/com.atproto.temp.checkHandleAvailability';
  const credentialsRoute =
    '/xrpc/com.atproto.identity.getRecommendedDidCredentials';
  for (const [path, options, status, error] of [
    [handleRoute, {}, 405, 'MethodNotAllowed'],
    [handleRoute, { method: 'POST' }, 401, 'AuthenticationRequired'],
    [
      handleRoute,
      { method: 'POST', token: 'invalid' },
      401,
      'AuthenticationRequired',
    ],
    [
      handleRoute,
      { method: 'POST', token: renamedSession.body.accessJwt, payload: {} },
      400,
      'InvalidHandle',
    ],
    [availabilityRoute, { method: 'POST' }, 405, 'MethodNotAllowed'],
    [availabilityRoute, {}, 400, 'InvalidRequest'],
    [
      availabilityRoute + '?handle=admin.social.baudeberries.com',
      {},
      400,
      'InvalidHandle',
    ],
    [credentialsRoute, { method: 'POST' }, 405, 'MethodNotAllowed'],
    [credentialsRoute, {}, 401, 'AuthenticationRequired'],
  ]) {
    const result = await xrpcRequest(path, options);
    if (result.response.status !== status || result.body?.error !== error)
      throw new Error(
        'Identity guard failed: ' +
          JSON.stringify({
            path,
            status: result.response.status,
            body: result.body,
          }),
      );
  }
  for (const [body, status, error] of [
    ['{', 400, 'InvalidRequest'],
    ['x'.repeat(1025), 413, 'PayloadTooLarge'],
  ]) {
    const response = await fetch(baseUrl + handleRoute, {
      method: 'POST',
      headers: {
        Origin: 'http://localhost:5173',
        Authorization: 'Bearer ' + renamedSession.body.accessJwt,
      },
      body,
    });
    const result = await response.json();
    if (response.status !== status || result.error !== error)
      throw new Error('Handle payload guard failed: ' + JSON.stringify(result));
  }
  for (const path of [handleRoute, availabilityRoute, credentialsRoute]) {
    const response = await fetch(baseUrl + path, {
      method: 'OPTIONS',
      headers: { Origin: 'http://localhost:5173' },
    });
    if (response.status !== 204)
      throw new Error('Identity preflight failed: ' + path);
  }
  const repeatedHandle = await xrpcRequest(handleRoute, {
    method: 'POST',
    token: renamedSession.body.accessJwt,
    payload: { handle: 'recovery-tester.social.baudeberries.com' },
  });
  if (repeatedHandle.response.status !== 200)
    throw new Error(
      'Repeated handle update failed: ' + JSON.stringify(repeatedHandle.body),
    );
  const handleCredentials = await xrpcRequest(credentialsRoute, {
    token: renamedSession.body.accessJwt,
  });
  if (
    handleCredentials.response.status !== 200 ||
    !handleCredentials.body.verificationMethods?.atproto ||
    !handleCredentials.body.verificationMethods?.atproto_kem
  )
    throw new Error(
      'Recommended DID credentials failed: ' +
        JSON.stringify(handleCredentials.body),
    );
  const restoreDid = renamedSession.body.did;
  const restoreToken = renamedSession.body.accessJwt;
  const restorePost = await xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
    method: 'POST',
    token: restoreToken,
    payload: {
      repo: restoreDid,
      collection: 'app.bsky.feed.post',
      record: {
        $type: 'app.bsky.feed.post',
        text: 'Backup para restauração',
        createdAt: new Date().toISOString(),
      },
    },
  });
  const backupResponse = await fetch(
    baseUrl +
      '/xrpc/com.atproto.sync.getRepo?' +
      new URLSearchParams({ did: restoreDid }),
  );
  const backup = await backupResponse.arrayBuffer();
  const importBackup = (car) =>
    fetch(baseUrl + '/xrpc/com.atproto.repo.importRepo', {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + restoreToken,
        'Content-Type': 'application/vnd.ipld.car',
      },
      body: car,
    });
  const nonemptyImport = await importBackup(backup);
  const restoreDelete = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: restoreToken,
      payload: {
        repo: restoreDid,
        collection: 'app.bsky.feed.post',
        rkey: restorePost.body.uri?.split('/').at(-1),
      },
    },
  );
  const restored = await importBackup(backup);
  const corrupt = await importBackup(new Uint8Array([1, 2, 3]));
  const restoredRecord = await xrpcRequest(
    '/xrpc/com.atproto.repo.getRecord?' +
      new URLSearchParams({
        repo: restoreDid,
        collection: 'app.bsky.feed.post',
        rkey: restorePost.body.uri?.split('/').at(-1),
      }),
  );
  if (
    restorePost.response.status !== 200 ||
    backupResponse.status !== 200 ||
    nonemptyImport.status !== 409 ||
    restoreDelete.response.status !== 200 ||
    restored.status !== 200 ||
    corrupt.status !== 400 ||
    restoredRecord.body.cid !== restorePost.body.cid
  ) {
    throw new Error(
      'Repository restore failed: ' +
        JSON.stringify([
          restorePost.body,
          backupResponse.status,
          nonemptyImport.status,
          restoreDelete.body,
          restored.status,
          corrupt.status,
          restoredRecord.body,
        ]),
    );
  }
  const videoAuth = await xrpcRequest(
    `/xrpc/com.atproto.server.getServiceAuth?${new URLSearchParams({
      aud: 'did:web:api.baudeberries.com#video',
      lxm: 'app.bsky.video.getUploadLimits',
    })}`,
    { token: integrationToken },
  );
  const videoLimits = await xrpcRequest(
    '/xrpc/app.bsky.video.getUploadLimits',
    {
      token: videoAuth.body.token,
    },
  );
  const wrongVideoMethod = await xrpcRequest(
    '/xrpc/app.bsky.video.uploadVideo',
    {
      method: 'POST',
      token: videoAuth.body.token,
    },
  );
  const unknownVideo = await xrpcRequest(
    `/xrpc/app.bsky.video.getJobStatus?${new URLSearchParams({ jobId: randomUUID() })}`,
  );
  const invalidVideoId = await xrpcRequest(
    '/xrpc/app.bsky.video.getJobStatus?jobId=invalid',
  );
  const videoMethod = await xrpcRequest('/xrpc/app.bsky.video.getJobStatus', {
    method: 'POST',
  });
  const uploadAuth = await xrpcRequest(
    '/xrpc/com.atproto.server.getServiceAuth?' +
      new URLSearchParams({
        aud: 'did:web:api.baudeberries.com#video',
        lxm: 'app.bsky.video.uploadVideo',
      }),
    { token: integrationToken },
  );
  const invalidUpload = await xrpcRequest('/xrpc/app.bsky.video.uploadVideo', {
    method: 'POST',
    token: uploadAuth.body.token,
  });
  if (
    invalidVideoId.response.status !== 400 ||
    videoMethod.response.status !== 405 ||
    uploadAuth.response.status !== 200 ||
    invalidUpload.response.status !== 400
  ) {
    throw new Error(
      'Video validation failed: ' +
        JSON.stringify([
          invalidVideoId.body,
          videoMethod.body,
          uploadAuth.body.error,
          invalidUpload.body,
        ]),
    );
  }
  const videoTokens = {};
  for (const method of [
    'startUpload',
    'uploadPart',
    'finishUpload',
    'abortUpload',
    'getUploadStatus',
  ]) {
    const auth = await xrpcRequest(
      '/xrpc/com.atproto.server.getServiceAuth?' +
        new URLSearchParams({
          aud: 'did:web:api.baudeberries.com#video',
          lxm: 'app.bsky.video.' + method,
        }),
      { token: integrationToken },
    );
    if (auth.response.status !== 200)
      throw new Error('Video service authorization failed: ' + method);
    videoTokens[method] = auth.body.token;
  }
  const videoCall = (method, payload) =>
    xrpcRequest('/xrpc/app.bsky.video.' + method, {
      method: 'POST',
      token: videoTokens[method],
      payload,
    });
  for (const [payload, status] of [
    [{ sizeBytes: 0, mimeType: 'video/mp4' }, 400],
    [{ sizeBytes: 30 * 1024 * 1024, mimeType: 'video/mp4' }, 400],
    [{ sizeBytes: 16, mimeType: 'video/webm' }, 400],
    [{ sizeBytes: 16, mimeType: 'video/mp4', durationMs: 180001 }, 400],
  ]) {
    const rejected = await videoCall('startUpload', payload);
    if (rejected.response.status !== status)
      throw new Error('Invalid video accepted: ' + JSON.stringify(payload));
  }
  const startedVideo = await videoCall('startUpload', {
    sizeBytes: 16,
    mimeType: 'video/mp4',
  });
  const videoId = startedVideo.body.jobId;
  if (startedVideo.response.status !== 200 || !videoId)
    throw new Error('Video upload reservation failed');
  const videoStatus = await xrpcRequest(
    '/xrpc/app.bsky.video.getUploadStatus?' +
      new URLSearchParams({ jobId: videoId }),
    {
      token: videoTokens.getUploadStatus,
    },
  );
  const missingParts = await videoCall('finishUpload', { jobId: videoId });
  const partUrl =
    '/xrpc/app.bsky.video.uploadPart?' +
    new URLSearchParams({ jobId: videoId, partNumber: '1' });
  const invalidPart = await fetch(baseUrl + partUrl, {
    method: 'POST',
    headers: {
      Authorization: 'Bearer ' + videoTokens.uploadPart,
      'Content-Type': 'text/plain',
    },
    body: 'invalid',
  });
  const invalidNumber = await fetch(
    baseUrl + partUrl.replace('partNumber=1', 'partNumber=2'),
    {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + videoTokens.uploadPart,
        'Content-Type': 'application/octet-stream',
      },
      body: Buffer.alloc(16),
    },
  );
  const invalidSize = await fetch(baseUrl + partUrl, {
    method: 'POST',
    headers: {
      Authorization: 'Bearer ' + videoTokens.uploadPart,
      'Content-Type': 'application/octet-stream',
    },
    body: Buffer.alloc(15),
  });
  const part = await fetch(baseUrl + partUrl, {
    method: 'POST',
    headers: {
      Authorization: 'Bearer ' + videoTokens.uploadPart,
      'Content-Type': 'application/octet-stream',
    },
    body: Buffer.alloc(16),
  });
  const invalidVideo = await videoCall('finishUpload', { jobId: videoId });
  const failedVideo = await xrpcRequest(
    '/xrpc/app.bsky.video.getUploadStatus?' +
      new URLSearchParams({ jobId: videoId }),
    {
      token: videoTokens.getUploadStatus,
    },
  );
  const abort = await videoCall('abortUpload', { jobId: videoId });
  const secondVideo = await videoCall('startUpload', {
    sizeBytes: 16,
    mimeType: 'video/mp4',
  });
  const aborted = await videoCall('abortUpload', {
    jobId: secondVideo.body.jobId,
  });
  const abortedAgain = await videoCall('abortUpload', {
    jobId: secondVideo.body.jobId,
  });
  const finishAborted = await videoCall('finishUpload', {
    jobId: secondVideo.body.jobId,
  });
  if (
    videoStatus.body.state !== 'created' ||
    missingParts.response.status !== 409 ||
    invalidPart.status !== 400 ||
    invalidNumber.status !== 400 ||
    invalidSize.status !== 400 ||
    part.status !== 200 ||
    invalidVideo.response.status !== 400 ||
    failedVideo.body.state !== 'failed' ||
    abort.body.state !== 'failed' ||
    aborted.body.state !== 'aborted' ||
    abortedAgain.body.state !== 'aborted' ||
    finishAborted.response.status !== 409
  ) {
    throw new Error(
      'Multipart video contract failed: ' +
        JSON.stringify({
          status: videoStatus.body,
          missing: missingParts.body,
          part: part.status,
          invalid: invalidVideo.body,
          failed: failedVideo.body,
          abort: abort.body,
        }),
    );
  }
  if (
    videoAuth.response.status !== 200 ||
    videoLimits.response.status !== 200 ||
    videoLimits.body.canUpload !== true ||
    wrongVideoMethod.response.status !== 401 ||
    unknownVideo.response.status !== 404
  )
    throw new Error(
      `Video service authorization failed: ${JSON.stringify([videoLimits.body, wrongVideoMethod.body, unknownVideo.body])}`,
    );
  const reportInput = {
    reasonType: 'com.atproto.moderation.defs#reasonSpam',
    subject: { $type: 'com.atproto.admin.defs#repoRef', did: repoDid },
    reason: 'Teste de denúncia de conta',
  };
  const report = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: integrationToken,
      payload: reportInput,
    },
  );
  const invalidReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: integrationToken,
      payload: { ...reportInput, subject: { did: 'invalid' } },
    },
  );
  const anonymousReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      payload: reportInput,
    },
  );
  if (
    report.response.status !== 200 ||
    !Number.isInteger(report.body.id) ||
    report.body.reportedBy !== repoDid ||
    invalidReport.response.status !== 400 ||
    anonymousReport.response.status !== 401
  )
    throw new Error(
      `Protocol moderation report failed: ${JSON.stringify(report)}`,
    );

  {
    const imageBytes = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/aX8AAAAASUVORK5CYII=',
      'base64',
    );
    const upload = await fetch(`${baseUrl}/xrpc/com.atproto.repo.uploadBlob`, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${integrationToken}`,
        'Content-Type': 'image/png',
      },
      body: imageBytes,
    });
    const uploaded = await upload.json();
    if (upload.status !== 200 || !uploaded.blob?.ref?.$link)
      throw new Error('Blob upload failed');
    const blobQuery = new URLSearchParams({
      did: repoDid,
      cid: uploaded.blob.ref.$link,
    });
    const privateBlob = await fetch(
      `${baseUrl}/xrpc/com.atproto.sync.getBlob?${blobQuery}`,
    );
    const imagePost = await xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        record: {
          $type: 'app.bsky.feed.post',
          text: 'Imagem de protocolo',
          createdAt: new Date().toISOString(),
          embed: {
            $type: 'app.bsky.embed.images',
            images: [{ alt: 'Pixel', image: uploaded.blob }],
          },
        },
      },
    });
    const threadMute = await xrpcRequest('/xrpc/app.bsky.graph.muteThread', {
      method: 'POST',
      token: integrationToken,
      payload: { root: imagePost.body.uri },
    });
    const threadUnmute = await xrpcRequest(
      '/xrpc/app.bsky.graph.unmuteThread',
      {
        method: 'POST',
        token: integrationToken,
        payload: { root: imagePost.body.uri },
      },
    );
    if (
      threadMute.response.status !== 200 ||
      threadUnmute.response.status !== 200
    ) {
      throw new Error(
        'Thread mute failed: ' +
          JSON.stringify([threadMute.body, threadUnmute.body]),
      );
    }
    const takenHandle = await xrpcRequest(
      '/xrpc/com.atproto.temp.checkHandleAvailability?' +
        new URLSearchParams({ handle: integrationSession.body.handle }),
    );
    const freeHandle = await xrpcRequest(
      '/xrpc/com.atproto.temp.checkHandleAvailability?' +
        new URLSearchParams({
          handle: 'unused-check-availability.social.baudeberries.com',
        }),
    );
    const invalidEmail = await xrpcRequest(
      '/xrpc/com.atproto.temp.checkHandleAvailability?' +
        new URLSearchParams({
          handle: 'unused-check-availability.social.baudeberries.com',
          email: 'invalid',
        }),
    );
    if (
      !takenHandle.body.result?.suggestions?.length ||
      freeHandle.body.result?.$type !==
        'com.atproto.temp.checkHandleAvailability#resultAvailable' ||
      invalidEmail.response.status !== 400
    )
      throw new Error(
        'Handle availability failed: ' +
          JSON.stringify([
            takenHandle.body,
            freeHandle.body,
            invalidEmail.body,
          ]),
      );
    const legacyHead = await xrpcRequest(
      '/xrpc/com.atproto.sync.getHead?' + new URLSearchParams({ did: repoDid }),
    );
    const latestHead = await xrpcRequest(
      '/xrpc/com.atproto.sync.getLatestCommit?' +
        new URLSearchParams({ did: repoDid }),
    );
    const legacyCheckout = await fetch(
      baseUrl +
        '/xrpc/com.atproto.sync.getCheckout?' +
        new URLSearchParams({ did: repoDid }),
    );
    if (
      legacyHead.response.status !== 200 ||
      legacyHead.body.root !== latestHead.body.cid ||
      legacyCheckout.status !== 200 ||
      legacyCheckout.headers.get('content-type') !== 'application/vnd.ipld.car'
    )
      throw new Error(
        'Legacy sync contracts failed: ' +
          JSON.stringify([legacyHead.body, latestHead.body]),
      );
    const missingBlobs = await xrpcRequest(
      '/xrpc/com.atproto.repo.listMissingBlobs',
      { token: integrationToken },
    );
    const invalidBlobCursor = await xrpcRequest(
      '/xrpc/com.atproto.repo.listMissingBlobs?cursor=invalid',
      { token: integrationToken },
    );
    const privateMissingBlobs = await xrpcRequest(
      '/xrpc/com.atproto.repo.listMissingBlobs',
    );
    if (
      missingBlobs.response.status !== 200 ||
      missingBlobs.body.blobs?.length !== 0 ||
      invalidBlobCursor.response.status !== 400 ||
      privateMissingBlobs.response.status !== 401
    )
      throw new Error(
        'Missing blob inventory failed: ' + JSON.stringify(missingBlobs.body),
      );
    const threadV2 = await xrpcRequest(
      '/xrpc/app.bsky.unspecced.getPostThreadV2?' +
        new URLSearchParams({ anchor: imagePost.body.uri }),
      { token: integrationToken },
    );
    if (
      threadV2.response.status !== 200 ||
      threadV2.body.thread?.[0]?.uri !== imagePost.body.uri ||
      threadV2.body.thread[0].depth !== 0 ||
      typeof threadV2.body.hasOtherReplies !== 'boolean'
    )
      throw new Error('Thread V2 failed: ' + JSON.stringify(threadV2.body));
    const createThreadRecord = (collection, record, rkey) =>
      xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
        method: 'POST',
        token: integrationToken,
        payload: {
          repo: repoDid,
          collection,
          record: {
            $type: collection,
            createdAt: new Date().toISOString(),
            ...record,
          },
          ...(rkey ? { rkey } : {}),
        },
      });
    const hiddenReply = await createThreadRecord('app.bsky.feed.post', {
      text: 'Resposta ocultada',
      reply: {
        root: { uri: imagePost.body.uri, cid: imagePost.body.cid },
        parent: { uri: imagePost.body.uri, cid: imagePost.body.cid },
      },
    });
    const gate = await createThreadRecord(
      'app.bsky.feed.threadgate',
      {
        post: imagePost.body.uri,
        hiddenReplies: [hiddenReply.body.uri],
      },
      imagePost.body.uri.split('/').at(-1),
    );
    const threadQuery = new URLSearchParams({ anchor: imagePost.body.uri });
    const visibleThread = await xrpcRequest(
      '/xrpc/app.bsky.unspecced.getPostThreadV2?' + threadQuery,
    );
    const hiddenThread = await xrpcRequest(
      '/xrpc/app.bsky.unspecced.getPostThreadOtherV2?' + threadQuery,
    );
    if (
      hiddenReply.response.status !== 200 ||
      gate.response.status !== 200 ||
      visibleThread.body.thread?.some(
        (entry) => entry.uri === hiddenReply.body.uri,
      ) ||
      !visibleThread.body.hasOtherReplies ||
      !hiddenThread.body.thread?.some(
        (entry) =>
          entry.uri === hiddenReply.body.uri && entry.value.hiddenByThreadgate,
      )
    )
      throw new Error(
        'Threadgate projection failed: ' +
          JSON.stringify([
            hiddenReply.body,
            gate.body,
            visibleThread.body,
            hiddenThread.body,
          ]),
      );
    const quoteRecord = await createThreadRecord('app.bsky.feed.post', {
      text: 'Citação de teste',
      embed: {
        $type: 'app.bsky.embed.record',
        record: { uri: imagePost.body.uri, cid: imagePost.body.cid },
      },
    });
    const quotesQuery = new URLSearchParams({
      uri: imagePost.body.uri,
      cid: imagePost.body.cid,
    });
    const beforeDetach = await xrpcRequest(
      '/xrpc/app.bsky.feed.getQuotes?' + quotesQuery,
    );
    const postGate = await createThreadRecord(
      'app.bsky.feed.postgate',
      {
        post: imagePost.body.uri,
        detachedEmbeddingUris: [quoteRecord.body.uri],
      },
      imagePost.body.uri.split('/').at(-1),
    );
    const afterDetach = await xrpcRequest(
      '/xrpc/app.bsky.feed.getQuotes?' + quotesQuery,
    );
    if (
      quoteRecord.response.status !== 200 ||
      postGate.response.status !== 200 ||
      !beforeDetach.body.posts?.some(
        (post) => post.uri === quoteRecord.body.uri,
      ) ||
      afterDetach.response.status !== 200 ||
      afterDetach.body.posts?.some((post) => post.uri === quoteRecord.body.uri)
    )
      throw new Error(
        'Quote detachment failed: ' +
          JSON.stringify([
            quoteRecord.body,
            postGate.body,
            beforeDetach.body,
            afterDetach.body,
          ]),
      );
    for (const [collection, uri] of [
      ['app.bsky.feed.postgate', imagePost.body.uri],
      ['app.bsky.feed.post', quoteRecord.body.uri],
    ]) {
      const deleted = await xrpcRequest('/xrpc/com.atproto.repo.deleteRecord', {
        method: 'POST',
        token: integrationToken,
        payload: { repo: repoDid, collection, rkey: uri.split('/').at(-1) },
      });
      if (deleted.response.status !== 200)
        throw new Error('Could not remove quote fixture');
    }
    const bookmarkPath = '/xrpc/app.bsky.bookmark.';
    const bookmarked = await xrpcRequest(bookmarkPath + 'createBookmark', {
      method: 'POST',
      token: integrationToken,
      payload: { uri: imagePost.body.uri, cid: imagePost.body.cid },
    });
    const bookmarks = await xrpcRequest(bookmarkPath + 'getBookmarks', {
      token: integrationToken,
    });
    const remoteBookmark = await xrpcRequest(bookmarkPath + 'createBookmark', {
      method: 'POST',
      token: integrationToken,
      payload: { uri: remoteUri, cid: 'bafypost' },
    });
    const firstBookmarkPage = await xrpcRequest(
      bookmarkPath + 'getBookmarks?limit=1',
      {
        token: integrationToken,
      },
    );
    const secondBookmarkPage = await xrpcRequest(
      bookmarkPath +
        'getBookmarks?' +
        new URLSearchParams({
          limit: '1',
          cursor: firstBookmarkPage.body.cursor ?? '',
        }),
      { token: integrationToken },
    );
    const remoteUnbookmark = await xrpcRequest(
      bookmarkPath + 'deleteBookmark',
      {
        method: 'POST',
        token: integrationToken,
        payload: { uri: remoteUri },
      },
    );
    const pagedBookmarks = [
      ...(firstBookmarkPage.body.bookmarks ?? []),
      ...(secondBookmarkPage.body.bookmarks ?? []),
    ];
    if (
      remoteBookmark.response.status !== 200 ||
      remoteUnbookmark.response.status !== 200 ||
      !firstBookmarkPage.body.cursor ||
      !pagedBookmarks.some(
        (b) =>
          b.subject.uri === remoteUri && b.item.record?.text === 'Remote post',
      ) ||
      !pagedBookmarks.some((b) => b.subject.uri === imagePost.body.uri)
    )
      throw new Error(
        'Federated bookmark pagination failed: ' +
          JSON.stringify(pagedBookmarks),
      );
    const privateBookmarks = await xrpcRequest(bookmarkPath + 'getBookmarks');
    const deletedBookmark = await xrpcRequest(bookmarkPath + 'deleteBookmark', {
      method: 'POST',
      token: integrationToken,
      payload: { uri: imagePost.body.uri },
    });
    const draftPath = '/xrpc/app.bsky.draft.';
    const draft = await xrpcRequest(draftPath + 'createDraft', {
      method: 'POST',
      token: integrationToken,
      payload: { draft: { posts: [{ text: 'Rascunho privado' }] } },
    });
    const updatedDraft = await xrpcRequest(draftPath + 'updateDraft', {
      method: 'POST',
      token: integrationToken,
      payload: {
        draft: {
          id: draft.body.id,
          draft: { posts: [{ text: 'Atualizado' }] },
        },
      },
    });
    const drafts = await xrpcRequest(draftPath + 'getDrafts', {
      token: integrationToken,
    });
    const deletedDraft = await xrpcRequest(draftPath + 'deleteDraft', {
      method: 'POST',
      token: integrationToken,
      payload: { id: draft.body.id },
    });
    if (
      [
        bookmarked,
        deletedBookmark,
        draft,
        updatedDraft,
        drafts,
        deletedDraft,
      ].some((r) => r.response.status !== 200) ||
      !bookmarks.body.bookmarks?.some(
        (b) => b.subject.uri === imagePost.body.uri,
      ) ||
      privateBookmarks.response.status !== 401 ||
      !drafts.body.drafts?.some(
        (d) => d.id === draft.body.id && d.draft.posts[0].text === 'Atualizado',
      )
    ) {
      throw new Error(
        'Private bookmarks/drafts lifecycle failed: ' +
          JSON.stringify([
            bookmarked.body,
            bookmarks.body,
            draft.body,
            drafts.body,
          ]),
      );
    }
    const publicBlob = await fetch(
      `${baseUrl}/xrpc/com.atproto.sync.getBlob?${blobQuery}`,
    );
    const publicBytes = Buffer.from(await publicBlob.arrayBuffer());
    const blobList = await xrpcRequest(
      `/xrpc/com.atproto.sync.listBlobs?${new URLSearchParams({ did: repoDid })}`,
    );
    const wrongMime = await fetch(
      `${baseUrl}/xrpc/com.atproto.repo.uploadBlob`,
      {
        method: 'POST',
        headers: {
          Authorization: `Bearer ${integrationToken}`,
          'Content-Type': 'image/jpeg',
        },
        body: imageBytes,
      },
    );
    if (
      privateBlob.status !== 404 ||
      imagePost.response.status !== 200 ||
      publicBlob.status !== 200 ||
      !publicBytes.equals(imageBytes) ||
      !blobList.body.cids?.includes(uploaded.blob.ref.$link) ||
      wrongMime.status !== 400
    )
      throw new Error(
        `Blob lifecycle failed: ${JSON.stringify({ private: privateBlob.status, post: imagePost.body, public: publicBlob.status, list: blobList.body, mime: wrongMime.status })}`,
      );
    const moderation = {
      createdBy: adminProtocolSession.body.did,
      subject: {
        $type: 'com.atproto.repo.strongRef',
        uri: imagePost.body.uri,
        cid: imagePost.body.cid,
      },
    };
    const takedown = await xrpcRequest(
      '/xrpc/tools.ozone.moderation.emitEvent',
      {
        method: 'POST',
        token: adminToken,
        payload: {
          ...moderation,
          subjectBlobCids: [uploaded.blob.ref.$link],
          event: { $type: 'tools.ozone.moderation.defs#modEventTakedown' },
        },
      },
    );
    const hiddenBlob = await fetch(
      `${baseUrl}/xrpc/com.atproto.sync.getBlob?${blobQuery}`,
    );
    const reversed = await xrpcRequest(
      '/xrpc/tools.ozone.moderation.emitEvent',
      {
        method: 'POST',
        token: adminToken,
        payload: {
          ...moderation,
          event: {
            $type: 'tools.ozone.moderation.defs#modEventReverseTakedown',
          },
        },
      },
    );
    const restoredBlob = await fetch(
      `${baseUrl}/xrpc/com.atproto.sync.getBlob?${blobQuery}`,
    );
    if (
      takedown.response.status !== 200 ||
      !takedown.body.subjectBlobCids?.includes(uploaded.blob.ref.$link) ||
      hiddenBlob.status !== 404 ||
      reversed.response.status !== 200 ||
      restoredBlob.status !== 200
    )
      throw new Error(
        'Ozone blob moderation failed: ' +
          JSON.stringify([
            takedown.body,
            hiddenBlob.status,
            reversed.body,
            restoredBlob.status,
          ]),
      );
  }
  const createGraphRecord = async (collection, value) =>
    xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection,
        record: {
          $type: collection,
          createdAt: new Date().toISOString(),
          ...value,
        },
      },
    });
  const list = await createGraphRecord('app.bsky.graph.list', {
    name: 'Lista de teste',
    purpose: 'app.bsky.graph.defs#curatelist',
  });
  const listItem = await createGraphRecord('app.bsky.graph.listitem', {
    list: list.body.uri,
    subject: repoDid,
  });
  const pack = await createGraphRecord('app.bsky.graph.starterpack', {
    name: 'Kit de teste',
    list: list.body.uri,
  });
  if ([list, listItem, pack].some((r) => r.response.status !== 200))
    throw new Error(
      `Could not create graph records: ${JSON.stringify([list.body, listItem.body, pack.body])}`,
    );
  const membershipQuery = new URLSearchParams({ actor: repoDid });
  const listMembership = await xrpcRequest(
    `/xrpc/app.bsky.graph.getListsWithMembership?${membershipQuery}`,
    { token: integrationToken },
  );
  const packMembership = await xrpcRequest(
    `/xrpc/app.bsky.graph.getStarterPacksWithMembership?${membershipQuery}`,
    { token: integrationToken },
  );
  const privateMembership = await xrpcRequest(
    `/xrpc/app.bsky.graph.getListsWithMembership?${membershipQuery}`,
  );
  if (
    listMembership.response.status !== 200 ||
    packMembership.response.status !== 200 ||
    privateMembership.response.status !== 401 ||
    !listMembership.body.listsWithMembership?.some(
      (x) =>
        x.list.uri === list.body.uri && x.listItem?.subject.did === repoDid,
    ) ||
    !packMembership.body.starterPacksWithMembership?.some(
      (x) =>
        x.starterPack.uri === pack.body.uri &&
        x.listItem?.subject.did === repoDid,
    )
  ) {
    throw new Error(
      'Graph membership failed: ' +
        JSON.stringify([listMembership.body, packMembership.body]),
    );
  }
  const listFeed = await xrpcRequest(
    `/xrpc/app.bsky.feed.getListFeed?${new URLSearchParams({ list: list.body.uri })}`,
  );
  const quotes = await xrpcRequest(
    `/xrpc/app.bsky.feed.getQuotes?${new URLSearchParams({ uri: nativeRecords.body.records[0].uri, sort: 'top' })}`,
  );
  if (
    listFeed.response.status !== 200 ||
    !Array.isArray(listFeed.body.feed) ||
    quotes.response.status !== 200 ||
    quotes.body.uri !== nativeRecords.body.records[0].uri ||
    !Array.isArray(quotes.body.posts)
  ) {
    throw new Error(
      'List feed or quotes failed: ' +
        JSON.stringify([listFeed.body, quotes.body]),
    );
  }
  const listView = await xrpcRequest(
    `/xrpc/app.bsky.graph.getList?${new URLSearchParams({ list: list.body.uri })}`,
  );
  const listsView = await xrpcRequest(
    `/xrpc/app.bsky.graph.getLists?${new URLSearchParams({ actor: repoDid })}`,
  );
  const packView = await xrpcRequest(
    `/xrpc/app.bsky.graph.getStarterPack?${new URLSearchParams({ starterPack: pack.body.uri })}`,
  );
  const packsView = await xrpcRequest(
    `/xrpc/app.bsky.graph.getActorStarterPacks?${new URLSearchParams({ actor: repoDid })}`,
  );
  for (const method of ['searchStarterPacks', 'searchStarterPacksV2']) {
    const search = await xrpcRequest(
      `/xrpc/app.bsky.graph.${method}?${new URLSearchParams({ q: 'Kit de teste' })}`,
    );
    if (
      search.response.status !== 200 ||
      !search.body.starterPacks?.some((p) => p.uri === pack.body.uri)
    )
      throw new Error(
        `Starter pack search failed: ${JSON.stringify(search.body)}`,
      );
  }
  const searchPackSkeleton = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.searchStarterPacksSkeleton?' +
      new URLSearchParams({ q: 'Kit de teste' }),
  );
  if (
    searchPackSkeleton.response.status !== 200 ||
    !searchPackSkeleton.body.starterPacks?.some(
      (p) => p.uri === pack.body.uri && Object.keys(p).length === 1,
    )
  )
    throw new Error('Starter pack skeleton search failed');
  if (
    listView.response.status !== 200 ||
    listView.body.items?.[0]?.subject?.did !== repoDid ||
    listView.body.list?.listItemCount !== 1 ||
    !listsView.body.lists?.some((v) => v.uri === list.body.uri) ||
    packView.body.starterPack?.uri !== pack.body.uri ||
    !packsView.body.starterPacks?.some((v) => v.uri === pack.body.uri)
  )
    throw new Error(
      `Graph projection failed: ${JSON.stringify([listView.body, listsView.body, packView.body, packsView.body])}
${workerOutput}`,
    );
  const protocolPost = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        record: {
          $type: 'app.bsky.feed.post',
          text: 'Publicação via protocolo para integração',
          createdAt: new Date().toISOString(),
        },
      },
    },
  );
  const protocolSearch = await (
    await fetch(
      `${baseUrl}/social/posts?q=${encodeURIComponent('Publicação via protocolo para integração')}`,
    )
  ).json();
  if (
    protocolPost.response.status !== 200 ||
    !protocolSearch.nodes?.some((post) =>
      post.bodyMarkdown?.includes('Publicação via protocolo'),
    )
  ) {
    throw new Error(
      `Protocol post failed: ${protocolPost.response.status} ${JSON.stringify(protocolPost.body)} search ${JSON.stringify(protocolSearch)}\n${workerOutput.slice(-5000)}`,
    );
  }
  const subject = {
    $type: 'com.atproto.repo.strongRef',
    uri: protocolPost.body.uri,
    cid: protocolPost.body.cid,
  };
  const statusPath = '/xrpc/com.atproto.admin.updateSubjectStatus';
  const deniedStatus = await xrpcRequest(statusPath, {
    method: 'POST',
    token: integrationToken,
    payload: { subject, takedown: { applied: true } },
  });
  const hiddenStatus = await xrpcRequest(statusPath, {
    method: 'POST',
    token: adminToken,
    payload: { subject, takedown: { applied: true, ref: 'integration-test' } },
  });
  const statusQuery = await xrpcRequest(
    '/xrpc/com.atproto.admin.getSubjectStatus?' +
      new URLSearchParams({ uri: subject.uri }),
    { token: adminToken },
  );
  const hiddenRecord = await xrpcRequest(
    '/xrpc/com.atproto.repo.getRecord?' +
      new URLSearchParams({
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        rkey: subject.uri.split('/').at(-1),
      }),
  );
  const visibleStatus = await xrpcRequest(statusPath, {
    method: 'POST',
    token: adminToken,
    payload: { subject, takedown: { applied: false } },
  });
  const visibleRecord = await xrpcRequest(
    '/xrpc/com.atproto.repo.getRecord?' +
      new URLSearchParams({
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        rkey: subject.uri.split('/').at(-1),
      }),
  );
  if (
    deniedStatus.response.status !== 403 ||
    hiddenStatus.response.status !== 200 ||
    statusQuery.body.takedown?.ref !== 'integration-test' ||
    hiddenRecord.response.status !== 400 ||
    visibleStatus.response.status !== 200 ||
    visibleRecord.response.status !== 200
  )
    throw new Error(
      'Subject moderation failed: ' +
        JSON.stringify([
          deniedStatus.body,
          hiddenStatus.body,
          statusQuery.body,
          hiddenRecord.body,
          visibleStatus.body,
          visibleRecord.body,
        ]),
    );
  const timelineRepost = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.repost',
        record: {
          $type: 'app.bsky.feed.repost',
          subject: { uri: protocolPost.body.uri, cid: protocolPost.body.cid },
          createdAt: new Date(Date.now() + 60000).toISOString(),
        },
      },
    },
  );
  const repostTimeline = await xrpcRequest('/xrpc/app.bsky.feed.getTimeline', {
    token: integrationToken,
  });
  if (
    timelineRepost.response.status !== 200 ||
    !repostTimeline.body.feed?.some(
      (item) =>
        item.post.uri === protocolPost.body.uri &&
        item.reason?.$type === 'app.bsky.feed.defs#reasonRepost' &&
        item.reason?.by?.did === repoDid,
    )
  ) {
    throw new Error(
      'Timeline repost reason failed: ' +
        JSON.stringify([timelineRepost.body, repostTimeline.body]),
    );
  }
  const removeTimelineRepost = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.repost',
        rkey: timelineRepost.body.uri.split('/').at(-1),
      },
    },
  );
  if (removeTimelineRepost.response.status !== 200)
    throw new Error('Repost removal failed');
  const protocolViews = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPosts?${new URLSearchParams({ uris: protocolPost.body.uri })}`,
  );
  const authorFeed = await xrpcRequest(
    `/xrpc/app.bsky.feed.getAuthorFeed?${new URLSearchParams({ actor: repoDid, limit: '50' })}`,
  );
  const graphqlAuthorResponse = await fetch(`${baseUrl}/graphql`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query:
        'mutation SocialGraph($method: String!, $input: JSON!) { socialGraph(method: $method, input: $input) }',
      variables: {
        method: 'app.bsky.feed.getAuthorFeed',
        input: { actor: repoDid, limit: 50 },
      },
    }),
  });
  const graphqlAuthor = await graphqlAuthorResponse.json();
  const profileRepository = (method, input, authenticated = true) =>
    jsonRequest(
      '/graphql',
      {
        query:
          'mutation Repo($method: String!, $input: JSON!) { socialRepository(method: $method, input: $input) }',
        variables: { method, input },
      },
      authenticated
        ? { cookie: aliceCookie, csrfToken: aliceSession.csrfToken }
        : {},
    );
  const profileRecord = {
    repo: repoDid,
    collection: 'app.bsky.actor.profile',
    rkey: 'self',
    record: {
      $type: 'app.bsky.actor.profile',
      pinnedPost: {
        uri: protocolPost.body.uri,
        cid: protocolPost.body.cid,
      },
    },
  };
  const deniedProfileWrite = await profileRepository(
    'putRecord',
    profileRecord,
    false,
  );
  const savedProfilePin = await profileRepository('putRecord', profileRecord);
  const readProfilePin = await profileRepository(
    'getRecord',
    {
      repo: repoDid,
      collection: 'app.bsky.actor.profile',
      rkey: 'self',
    },
    false,
  );
  if (
    !deniedProfileWrite.body.errors ||
    savedProfilePin.body.errors ||
    readProfilePin.body.data?.socialRepository?.value?.pinnedPost?.uri !==
      `at://did:web:social.baudeberries.com:accounts:00000000-0000-4000-8000-000000000101/app.bsky.feed.post/${protocolPost.body.uri.split('/').at(-1)}`
  ) {
    throw new Error(
      'Profile pin authorization or persistence failed: ' +
        JSON.stringify([
          deniedProfileWrite.body,
          savedProfilePin.body,
          readProfilePin.body,
        ]),
    );
  }
  const removedProfilePin = await profileRepository('deleteRecord', {
    repo: repoDid,
    collection: 'app.bsky.actor.profile',
    rkey: 'self',
  });
  if (removedProfilePin.body.errors)
    throw new Error('Profile pin cleanup failed');
  if (
    !graphqlAuthor.data?.socialGraph?.feed?.some(
      (item) => item.post.cid === protocolPost.body.cid,
    )
  ) {
    throw new Error(
      'GraphQL author feed did not return the account publication: ' +
        JSON.stringify(graphqlAuthor),
    );
  }
  const timelineWithoutAuth = await xrpcRequest(
    '/xrpc/app.bsky.feed.getTimeline',
  );
  const timeline = await xrpcRequest('/xrpc/app.bsky.feed.getTimeline', {
    token: integrationToken,
  });
  const protocolViewsSearch = await xrpcRequest(
    `/xrpc/app.bsky.feed.searchPosts?${new URLSearchParams({ q: 'Publicação via protocolo para integração' })}`,
  );
  if (
    protocolViews.body.posts?.[0]?.cid !== protocolPost.body.cid ||
    !authorFeed.body.feed?.some(
      (item) => item.post.uri === protocolPost.body.uri,
    ) ||
    timelineWithoutAuth.response.status !== 401 ||
    timeline.response.status !== 200 ||
    protocolViewsSearch.body.posts?.[0]?.uri !== protocolPost.body.uri
  ) {
    throw new Error(
      'AppView did not return shared posts or enforce timeline authentication',
    );
  }
  const rootRef = { uri: protocolPost.body.uri, cid: protocolPost.body.cid };
  const filteredSearch = await xrpcRequest(
    `/xrpc/app.bsky.feed.searchPostsV2?${new URLSearchParams({
      query: 'Publicação via protocolo para integração',
      authors: repoDid,
      excludeReplies: 'true',
    })}`,
  );
  const excludedSearch = await xrpcRequest(
    `/xrpc/app.bsky.feed.searchPostsV2?${new URLSearchParams({
      query: 'Publicação via protocolo para integração',
      excludeAuthors: repoDid,
    })}`,
  );
  if (
    filteredSearch.response.status !== 200 ||
    !filteredSearch.body.posts?.some((p) => p.uri === protocolPost.body.uri) ||
    excludedSearch.response.status !== 200 ||
    excludedSearch.body.posts?.length !== 0
  )
    throw new Error(
      `Filtered search failed: ${JSON.stringify([filteredSearch.body, excludedSearch.body])}`,
    );
  const versionRecord = {
    $type: 'app.bsky.feed.post',
    text: 'Versão original',
    tags: ['tendenciateste'],
    createdAt: new Date().toISOString(),
  };
  const versionPost = await xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: versionRecord.$type,
      record: versionRecord,
    },
  });
  const skeletonSearch = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.searchPostsSkeleton?' +
      new URLSearchParams({
        q: 'Versão original',
        tag: 'tendenciateste',
        author: repoDid,
        sort: 'latest',
      }),
  );
  const missingTag = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.searchPostsSkeleton?' +
      new URLSearchParams({
        q: 'Versão original',
        tag: 'tag-inexistente',
      }),
  );
  const invalidSkeleton = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.searchPostsSkeleton?q=',
  );
  if (
    skeletonSearch.response.status !== 200 ||
    skeletonSearch.body.posts?.[0]?.uri !== versionPost.body.uri ||
    missingTag.body.posts?.length !== 0 ||
    invalidSkeleton.response.status !== 400
  ) {
    throw new Error(
      'Post search skeleton failed: ' +
        JSON.stringify([
          skeletonSearch.body,
          missingTag.body,
          invalidSkeleton.body,
        ]),
    );
  }
  const versionEdit = await xrpcRequest('/xrpc/com.atproto.repo.putRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: versionRecord.$type,
      rkey: versionPost.body.uri.split('/').at(-1),
      record: { ...versionRecord, text: 'Versão editada' },
    },
  });
  // Synchronization and repository endpoints enforce method, origin and query contracts.
  for (const name of [
    'com.atproto.sync.getHead',
    'com.atproto.sync.getBlocks',
    'com.atproto.sync.getLatestCommit',
    'com.atproto.sync.getRepoStatus',
    'com.atproto.sync.listHosts',
    'com.atproto.sync.getHostStatus',
    'com.atproto.sync.listRepos',
    'com.atproto.sync.listReposByCollection',
    'com.atproto.sync.getRepo',
    'com.atproto.sync.getRecord',
    'com.atproto.repo.describeRepo',
    'com.atproto.repo.getRecord',
    'com.atproto.repo.listRecords',
  ]) {
    const url = baseUrl + '/xrpc/' + name;
    assert.equal((await fetch(url, { method: 'OPTIONS' })).status, 204, name);
    assert.equal((await fetch(url, { method: 'PUT' })).status, 405, name);
    assert.equal(
      (await fetch(url, { headers: { Origin: 'https://untrusted.example' } }))
        .status,
      403,
      name,
    );
  }
  for (const suffix of [
    'com.atproto.sync.getHead',
    'com.atproto.sync.getBlocks',
    'com.atproto.sync.getLatestCommit',
    'com.atproto.sync.getRepoStatus',
    'com.atproto.sync.getHostStatus',
    'com.atproto.sync.listReposByCollection',
    'com.atproto.sync.getRepo',
    'com.atproto.sync.getRecord',
    'com.atproto.repo.describeRepo',
    'com.atproto.repo.getRecord',
    'com.atproto.repo.listRecords',
    'com.atproto.sync.listHosts?limit=0',
    'com.atproto.sync.listRepos?limit=0',
    'com.atproto.sync.getHostStatus?hostname=not-present.example',
    'com.atproto.sync.listReposByCollection?collection=app.bsky.feed.post&limit=0',
    'com.atproto.sync.getBlocks?did=' + encodeURIComponent(repoDid),
    'com.atproto.repo.listRecords?' +
      new URLSearchParams({
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        limit: '0',
      }),
  ]) {
    const result = await xrpcRequest('/xrpc/' + suffix);
    assert.equal(
      result.response.status,
      400,
      suffix + ' ' + JSON.stringify(result.body),
    );
  }
  for (const name of [
    'createRecord',
    'putRecord',
    'deleteRecord',
    'applyWrites',
  ]) {
    const path = '/xrpc/com.atproto.repo.' + name;
    assert.equal((await xrpcRequest(path)).response.status, 405);
    assert.equal(
      (await xrpcRequest(path, { method: 'POST', payload: {} })).response
        .status,
      401,
    );
    assert.equal(
      (
        await xrpcRequest(path, {
          method: 'POST',
          token: integrationToken,
          payload: {},
        })
      ).response.status,
      400,
    );
    assert.equal(
      (
        await xrpcRequest(path, {
          method: 'POST',
          token: integrationToken,
          payload: { repo: 'did:plc:abcdefghijklmnopqrstuvwx' },
        })
      ).response.status,
      403,
    );
  }
  const trends = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getTrends?limit=25',
  );
  const skeletonTrends = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getTrendsSkeleton?limit=25',
  );
  const trendingTopics = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getTrendingTopics?limit=25',
    { token: integrationToken },
  );
  const matchingTopics = await xrpcRequest(
    '/xrpc/app.bsky.feed.searchTopics?q=tendencia&limit=1',
    { token: integrationToken },
  );
  if (
    matchingTopics.response.status !== 200 ||
    matchingTopics.body.topics?.[0]?.value !== 'tendenciateste' ||
    matchingTopics.body.topics[0].postCount < 1 ||
    matchingTopics.body.topics[0].postCountWindow < 1
  )
    throw new Error('Topic prefix did not return the indexed post');
  if (
    trendingTopics.response.status !== 200 ||
    !trendingTopics.body.topics?.some(
      (t) => t.topic === 'tendenciateste' && t.link.includes('tendenciateste'),
    ) ||
    !Array.isArray(trendingTopics.body.suggested)
  )
    throw new Error('Trending topics projection failed');
  for (const endpoint of [
    '/xrpc/app.bsky.feed.searchTopics',
    '/xrpc/app.bsky.unspecced.getTrends',
    '/xrpc/app.bsky.unspecced.getTrendsSkeleton',
    '/xrpc/app.bsky.unspecced.getTrendingTopics',
  ]) {
    for (const query of ['?limit=0', '?limit=invalid', '?limit=101']) {
      assert.equal(
        (await fetch(baseUrl + endpoint + query)).status,
        400,
        endpoint + query,
      );
    }
  }
  assert.equal(
    (
      await fetch(
        baseUrl + '/xrpc/app.bsky.feed.searchTopics?q=' + 'x'.repeat(101),
      )
    ).status,
    400,
  );
  for (const endpoint of [
    '/xrpc/app.bsky.feed.searchTopics',
    '/xrpc/app.bsky.unspecced.getTrends',
  ]) {
    for (const [options, expected] of [
      [{ method: 'POST' }, 405],
      [{ headers: { Origin: 'https://untrusted.example' } }, 403],
      [{ headers: { Authorization: 'Bearer invalid' } }, 401],
    ]) {
      const response = await fetch(baseUrl + endpoint, options);
      if (response.status !== expected)
        throw new Error(
          `${endpoint} expected ${expected}, got ${response.status}`,
        );
    }
  }
  if (
    trends.response.status !== 200 ||
    !trends.body.trends?.some(
      (t) =>
        t.topic === 'tendenciateste' && t.postCount >= 1 && t.actors.length > 0,
    ) ||
    !skeletonTrends.body.trends?.some(
      (t) => t.topic === 'tendenciateste' && t.dids.includes(repoDid),
    )
  )
    throw new Error(
      'Trend discovery failed: ' +
        JSON.stringify([trends.body, skeletonTrends.body]),
    );
  const generator = await xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: 'app.bsky.feed.generator',
      record: {
        $type: 'app.bsky.feed.generator',
        did: 'did:web:api.baudeberries.com',
        displayName: 'Comunidade',
        createdAt: new Date().toISOString(),
      },
    },
  });
  const generatorView = await xrpcRequest(
    '/xrpc/app.bsky.feed.getFeedGenerator?' +
      new URLSearchParams({ feed: generator.body.uri }),
  );
  const skeleton = await xrpcRequest(
    '/xrpc/app.bsky.feed.getFeedSkeleton?' +
      new URLSearchParams({ feed: generator.body.uri, limit: '2' }),
  );
  const generatedFeed = await xrpcRequest(
    '/xrpc/app.bsky.feed.getFeed?' +
      new URLSearchParams({ feed: generator.body.uri, limit: '2' }),
  );
  if (
    !generatorView.body.isOnline ||
    !skeleton.body.feed?.length ||
    generatedFeed.body.feed?.[0]?.post?.uri !== skeleton.body.feed[0].post
  )
    throw new Error(
      'Feed generator failed: ' +
        JSON.stringify([
          generator.body,
          generatorView.body,
          skeleton.body,
          generatedFeed.body,
        ]),
    );
  const labelerRecord = await xrpcRequest('/xrpc/com.atproto.repo.putRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: 'app.bsky.labeler.service',
      rkey: 'self',
      record: {
        $type: 'app.bsky.labeler.service',
        policies: { labelValues: ['spam'] },
        createdAt: new Date().toISOString(),
      },
    },
  });
  const labelerServices = await xrpcRequest(
    '/xrpc/app.bsky.labeler.getServices?' +
      new URLSearchParams({ dids: repoDid, detailed: 'true' }),
    { token: integrationToken },
  );
  if (
    labelerRecord.response.status !== 200 ||
    labelerServices.response.status !== 200 ||
    labelerServices.body.views?.[0]?.creator?.did !== repoDid ||
    !labelerServices.body.views?.[0]?.policies?.labelValues?.includes('spam')
  ) {
    throw new Error(
      'Labeler service discovery failed: ' +
        JSON.stringify(labelerServices.body),
    );
  }
  const feedbackPost = skeleton.body.feed[0].post;
  const feedback = async (event) =>
    xrpcRequest('/xrpc/app.bsky.feed.sendInteractions', {
      method: 'POST',
      token: integrationToken,
      payload: {
        feed: generator.body.uri,
        interactions: [
          { item: feedbackPost, event: 'app.bsky.feed.defs#' + event },
        ],
      },
    });
  const personalFeed = async () =>
    xrpcRequest(
      '/xrpc/app.bsky.feed.getFeedSkeleton?' +
        new URLSearchParams({ feed: generator.body.uri, limit: '100' }),
      { token: integrationToken },
    );
  const less = await feedback('requestLess');
  const afterLess = await personalFeed();
  const more = await feedback('requestMore');
  const afterMore = await personalFeed();
  const invalidFeedback = await feedback('unknown');
  if (
    less.response.status !== 200 ||
    more.response.status !== 200 ||
    afterLess.body.feed?.some((item) => item.post === feedbackPost) ||
    afterMore.body.feed?.[0]?.post !== feedbackPost ||
    invalidFeedback.response.status !== 400
  ) {
    throw new Error(
      'Feed feedback failed: ' +
        JSON.stringify([less.body, afterLess.body, more.body, afterMore.body]),
    );
  }
  const versions = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPostVersions?${new URLSearchParams({ uri: versionPost.body.uri })}`,
  );
  if (
    versionEdit.response.status !== 200 ||
    versions.response.status !== 200 ||
    versions.body.versions?.[0]?.cid !== versionEdit.body.cid ||
    versions.body.versions?.[1]?.cid !== versionPost.body.cid ||
    versions.body.versions?.[1]?.record?.text !== 'Versão original' ||
    !versions.body.versions?.[0]?.editedAt
  )
    throw new Error(
      `Post version history failed: ${JSON.stringify(versions.body)}`,
    );
  const protocolReply = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        record: {
          $type: 'app.bsky.feed.post',
          text: 'Resposta pelo protocolo',
          createdAt: new Date().toISOString(),
          reply: { root: rootRef, parent: rootRef },
        },
      },
    },
  );
  const nativeReplies = await (
    await fetch(
      `${baseUrl}/social/posts/${protocolSearch.nodes[0].id}/comments`,
    )
  ).json();
  if (
    protocolReply.response.status !== 200 ||
    !nativeReplies.some(
      (reply) => reply.bodyMarkdown === 'Resposta pelo protocolo',
    )
  ) {
    throw new Error(
      `Protocol reply was not projected to comments: ${JSON.stringify(protocolReply.body)} ${JSON.stringify(nativeReplies)}`,
    );
  }
  const thread = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPostThread?${new URLSearchParams({ uri: protocolPost.body.uri })}`,
  );
  const replyThread = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPostThread?${new URLSearchParams({ uri: protocolReply.body.uri })}`,
  );
  const replyViews = await xrpcRequest(
    `/xrpc/app.bsky.feed.getPosts?${new URLSearchParams({ uris: protocolReply.body.uri })}`,
  );
  if (
    thread.body.thread?.replies?.[0]?.post?.uri !== protocolReply.body.uri ||
    replyThread.body.thread?.parent?.post?.uri !== protocolPost.body.uri ||
    replyViews.body.posts?.[0]?.uri !== protocolReply.body.uri
  ) {
    throw new Error(
      'AppView thread did not preserve reply and parent references',
    );
  }
  const authorWithReplies = await xrpcRequest(
    `/xrpc/app.bsky.feed.getAuthorFeed?${new URLSearchParams({ actor: repoDid, filter: 'posts_with_replies', limit: '100' })}`,
  );
  const authorWithoutReplies = await xrpcRequest(
    `/xrpc/app.bsky.feed.getAuthorFeed?${new URLSearchParams({ actor: repoDid, filter: 'posts_no_replies', limit: '100' })}`,
  );
  const authorRepliesOnly = await xrpcRequest(
    `/xrpc/app.bsky.feed.getAuthorFeed?${new URLSearchParams({ actor: repoDid, filter: 'posts_and_replies_only', limit: '100' })}`,
  );
  if (
    !authorWithReplies.body.feed?.some(
      (item) => item.post.uri === protocolReply.body.uri,
    ) ||
    !authorRepliesOnly.body.feed?.some(
      (item) => item.post.uri === protocolReply.body.uri,
    ) ||
    authorWithoutReplies.body.feed?.some(
      (item) => item.post.uri === protocolReply.body.uri,
    )
  ) {
    throw new Error(
      'Author feed reply filter did not preserve the selected tab',
    );
  }
  const deleteReply = await xrpcRequest('/xrpc/com.atproto.repo.deleteRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: 'app.bsky.feed.post',
      rkey: protocolReply.body.uri?.split('/').at(-1),
    },
  });
  if (deleteReply.response.status !== 200)
    throw new Error('Protocol reply deletion failed');
  const protocolDelete = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        rkey: protocolPost.body.uri?.split('/').at(-1),
      },
    },
  );
  const afterProtocolDelete = await (
    await fetch(
      `${baseUrl}/social/posts?q=${encodeURIComponent('Publicação via protocolo para integração')}`,
    )
  ).json();
  if (
    protocolDelete.response.status !== 200 ||
    afterProtocolDelete.nodes?.length !== 0
  ) {
    throw new Error('Protocol deletion did not remove the native social post');
  }
  if (
    publicPostDetail.response.status !== 200 ||
    publicPostDetail.body.title !== 'Jogo da Alice' ||
    anonymousPostDetail.response.status !== 200 ||
    aliceEdit.response.status !== 200 ||
    updatedPostDetail.response.status !== 200 ||
    updatedPostDetail.body.title !== 'Jogo da Alice atualizado' ||
    updatedPostDetail.body.projectUrl !== 'https://example.com/alice-game-v2'
  ) {
    throw new Error(
      `Social post read/edit endpoints violated their contract: ${JSON.stringify({ publicStatus: publicPostDetail.response.status, publicTitle: publicPostDetail.body.title, anonymousStatus: anonymousPostDetail.response.status, editStatus: aliceEdit.response.status, editBody: aliceEdit.body, updatedStatus: updatedPostDetail.response.status, updatedTitle: updatedPostDetail.body.title, updatedProjectUrl: updatedPostDetail.body.projectUrl })}\n${workerOutput.slice(-3000)}`,
    );
  }
  const publicImage = await fetch(
    uploadedImage.url.replace('localhost', '127.0.0.1'),
  );
  const publicImageBytes = Buffer.from(await publicImage.arrayBuffer());
  if (
    publicImage.status !== 200 ||
    publicImage.headers.get('Content-Type') !== 'image/png' ||
    !publicImage.headers.get('Cache-Control')?.includes('public') ||
    !publicImageBytes.equals(imageBytes)
  ) {
    throw new Error(
      'Published social image did not stream from the R2 binding',
    );
  }

  const invalidProjectUrl = await jsonRequest(
    '/social/posts',
    {
      title: 'Projeto inválido',
      bodyMarkdown: 'Descrição',
      projectUrl: 'javascript:alert(1)',
    },
    { cookie: aliceCookie, csrfToken: aliceSession.csrfToken },
  );
  if (
    invalidProjectUrl.response.status !== 400 ||
    invalidProjectUrl.body.code !== 'INVALID_PROJECT_URL'
  ) {
    throw new Error('Social accepted an unsafe project URL');
  }

  const bobLogin = await jsonRequest('/__local/test-session', {
    account: 'bob',
  });
  const bobCookie = bobLogin.response.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  const bobSession = bobLogin.body;
  const postPath = '/social/posts/' + alicePost.body.id;
  const missingPost = '/social/posts/00000000-0000-4000-8000-000000000099';
  const aliceAuth = { cookie: aliceCookie, csrfToken: aliceSession.csrfToken };
  const bobAuth = { cookie: bobCookie, csrfToken: bobSession.csrfToken };
  const validEdit = {
    title: 'Edição',
    bodyMarkdown: 'Texto válido',
    postType: 'project',
    topic: 'games',
  };
  for (const [path, options, status] of [
    [postPath, { method: 'PATCH', payload: validEdit }, 401],
    [
      postPath,
      {
        ...aliceAuth,
        method: 'PATCH',
        csrfToken: undefined,
        payload: validEdit,
      },
      403,
    ],
    [postPath, { ...aliceAuth, method: 'PATCH', payload: {} }, 400],
    [postPath, { ...bobAuth, method: 'PATCH', payload: validEdit }, 403],
    [missingPost, { ...aliceAuth, method: 'PATCH', payload: validEdit }, 404],
    [postPath, { method: 'DELETE' }, 401],
    [postPath, { ...aliceAuth, method: 'DELETE', csrfToken: undefined }, 403],
    [postPath, { ...bobAuth, method: 'DELETE' }, 403],
    [missingPost, { ...aliceAuth, method: 'DELETE' }, 404],
    [postPath + '/comments', { method: 'POST' }, 415],
    [
      postPath + '/comments',
      { method: 'POST', payload: { bodyMarkdown: 'Comentário' } },
      401,
    ],
    [
      postPath + '/comments',
      { ...aliceAuth, method: 'POST', csrfToken: undefined, payload: {} },
      403,
    ],
    [
      postPath + '/comments',
      { ...aliceAuth, method: 'POST', payload: {} },
      400,
    ],
    [
      postPath + '/comments',
      { ...aliceAuth, method: 'POST', payload: { bodyMarkdown: '' } },
      400,
    ],
    [
      missingPost + '/comments',
      { ...aliceAuth, method: 'POST', payload: { bodyMarkdown: 'Comentário' } },
      404,
    ],
    ...['reaction', 'bookmark', 'repost'].flatMap((action) => [
      [postPath + '/' + action, { method: 'POST' }, 401],
      [
        postPath + '/' + action,
        { ...aliceAuth, method: 'POST', csrfToken: undefined },
        403,
      ],
      [missingPost + '/' + action, { ...aliceAuth, method: 'POST' }, 404],
      [postPath + '/' + action, { ...aliceAuth, method: 'PUT' }, 405],
    ]),
    ...['follow', 'block', 'mute'].flatMap((action) => [
      [
        '/social/accounts/' + aliceSession.account.id + '/' + action,
        { ...aliceAuth, method: 'POST' },
        400,
      ],
      [
        '/social/accounts/00000000-0000-4000-8000-000000000099/' + action,
        { ...aliceAuth, method: 'POST' },
        404,
      ],
      [
        '/social/accounts/' + bobSession.account.id + '/' + action,
        { method: 'POST' },
        401,
      ],
      [
        '/social/accounts/' + bobSession.account.id + '/' + action,
        { ...aliceAuth, method: 'POST', csrfToken: undefined },
        403,
      ],
    ]),
  ]) {
    const result = await accountRequest(path, options);
    assert.equal(
      result.response.status,
      status,
      path + ' ' + JSON.stringify(result.body),
    );
  }
  for (const [path, options, status] of [
    ['/social/notifications', {}, 401],
    [
      '/social/notifications/preferences',
      { ...aliceAuth, method: 'PATCH', payload: {} },
      400,
    ],
    [
      '/social/notifications/preferences',
      { ...aliceAuth, method: 'PATCH', csrfToken: undefined, payload: {} },
      403,
    ],
    [
      '/social/notifications/preferences',
      { ...aliceAuth, method: 'DELETE' },
      405,
    ],
    ['/social/notifications/read-all', { ...aliceAuth }, 405],
    [
      '/social/notifications/read-all',
      { ...aliceAuth, method: 'POST', csrfToken: undefined },
      403,
    ],
    [
      '/social/notifications/invalid/read',
      { ...aliceAuth, method: 'PATCH', payload: { read: true } },
      404,
    ],
    [
      '/social/notifications/00000000-0000-4000-8000-000000000099/read',
      { ...aliceAuth, method: 'PATCH', payload: {} },
      400,
    ],
    [
      '/social/notifications/00000000-0000-4000-8000-000000000099/read',
      { ...aliceAuth, method: 'PATCH', payload: { read: false } },
      404,
    ],
    ['/social/notifications?filter=invalid', aliceAuth, 400],
    ['/social/notifications?after=invalid', aliceAuth, 400],
    ['/site/admin/accounts/invalid', {}, 404],
    ['/site/admin/accounts', {}, 401],
    ['/site/admin/accounts', aliceAuth, 403],
    [
      '/site/admin/accounts/' + bobSession.account.id,
      { ...aliceAuth, method: 'DELETE', csrfToken: undefined },
      403,
    ],
    [
      '/site/admin/accounts/' + bobSession.account.id,
      { ...aliceAuth, method: 'DELETE' },
      403,
    ],
    [
      '/site/admin/accounts/' + bobSession.account.id + '/roles',
      { ...aliceAuth, method: 'PATCH', payload: {} },
      403,
    ],
  ]) {
    const result = await accountRequest(path, options);
    assert.equal(
      result.response.status,
      status,
      path + ' ' + JSON.stringify(result.body),
    );
  }
  const bobEditAttempt = await accountRequest(
    `/social/posts/${alicePost.body.id}`,
    {
      method: 'PATCH',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: {
        title: 'Tentativa de edição',
        bodyMarkdown: 'Não sou o autor.',
        postType: 'discussion',
        topic: 'games',
      },
    },
  );
  if (bobEditAttempt.response.status !== 403) {
    throw new Error('A member could edit another member’s post');
  }
  const editPath = `/social/posts/${alicePost.body.id}`;
  const editInput = {
    title: 'Jogo da Alice atualizado',
    bodyMarkdown: 'Descrição atualizada',
    postType: 'project',
    topic: 'games',
  };
  for (const [payload, status, code] of [
    [{ ...editInput, title: '' }, 400, 'INVALID_CONTENT'],
    [{ ...editInput, postType: 'unknown' }, 400, 'INVALID_CONTENT'],
    [{ ...editInput, topic: 'x'.repeat(41) }, 400, 'INVALID_CONTENT'],
    [
      { ...editInput, projectUrl: 'http://example.com' },
      400,
      'INVALID_PROJECT_URL',
    ],
    [{ ...editInput, quotePostId: 'invalid' }, 400, 'INVALID_QUOTE'],
    [{ ...editInput, quotePostId: alicePost.body.id }, 400, 'INVALID_QUOTE'],
    [
      { ...editInput, quotePostId: '00000000-0000-4000-8000-000000000004' },
      404,
      'QUOTE_NOT_FOUND',
    ],
    [
      { ...editInput, bodyMarkdown: '![x](/social/media/invalid)' },
      400,
      'INVALID_MEDIA_URL',
    ],
    [
      {
        ...editInput,
        bodyMarkdown:
          '![x](/social/media/00000000-0000-4000-8000-000000000099)',
      },
      400,
      'MEDIA_NOT_OWNED',
    ],
    [
      { ...editInput, bodyMarkdown: 'x'.repeat(17000) },
      413,
      'PAYLOAD_TOO_LARGE',
    ],
    [{ title: 'Incompleto' }, 400, 'INVALID_INPUT'],
  ]) {
    const result = await accountRequest(editPath, {
      method: 'PATCH',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload,
    });
    if (result.response.status !== status || result.body.code !== code)
      throw new Error(
        `Post edit validation failed: ${code}: ${JSON.stringify(result.body)}`,
      );
  }
  const missingEdit = await accountRequest(
    '/social/posts/00000000-0000-4000-8000-000000000099',
    {
      method: 'PATCH',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: editInput,
    },
  );
  if (
    missingEdit.response.status !== 404 ||
    missingEdit.body.code !== 'POST_NOT_FOUND'
  )
    throw new Error('Editing a nonexistent post was accepted');
  if (
    bobLogin.response.status !== 200 ||
    bobSession.account?.displayName !== 'Beto Teste' ||
    !bobCookie?.startsWith('forum_session=') ||
    bobCookie === aliceCookie
  ) {
    throw new Error(
      `Local Bob account was not isolated from Alice: status=${bobLogin.response.status}, displayName=${bobSession.account?.displayName ?? 'missing'}, cookieSet=${Boolean(bobCookie?.startsWith('forum_session='))}, distinctCookie=${bobCookie !== aliceCookie}`,
    );
  }
  const bobOrderAccess = await storeRequest(
    `/orders/${aliceCheckout.body.id}`,
    {
      cookie: bobCookie,
    },
  );
  if (
    bobOrderAccess.response.status !== 404 ||
    bobOrderAccess.body.code !== 'ORDER_NOT_FOUND'
  ) {
    throw new Error('Store exposed an order receipt to another account');
  }
  const bobPost = await jsonRequest(
    '/social/posts',
    {
      title: 'Ferramenta do Beto',
      bodyMarkdown: 'Compartilhando **uma ferramenta**.',
    },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (bobPost.response.status !== 200 || !bobPost.body.id) {
    throw new Error('Bob could not publish a project using his account');
  }
  {
    const modList = await createGraphRecord('app.bsky.graph.list', {
      name: 'Lista de moderação',
      purpose: 'app.bsky.graph.defs#modlist',
    });
    const bobDid = `did:web:api.baudeberries.com:users:${bobSession.account.id}`;
    await createGraphRecord('app.bsky.graph.listitem', {
      list: modList.body.uri,
      subject: bobDid,
    });
    const mute = await xrpcRequest('/xrpc/app.bsky.graph.muteActorList', {
      method: 'POST',
      token: integrationToken,
      payload: { list: modList.body.uri },
    });
    const mutedLists = await xrpcRequest('/xrpc/app.bsky.graph.getListMutes', {
      token: integrationToken,
    });
    const mutedFeed = await accountRequest('/social/posts', {
      cookie: aliceCookie,
    });
    const unmute = await xrpcRequest('/xrpc/app.bsky.graph.unmuteActorList', {
      method: 'POST',
      token: integrationToken,
      payload: { list: modList.body.uri },
    });
    const block = await createGraphRecord('app.bsky.graph.listblock', {
      subject: modList.body.uri,
    });
    const blockedLists = await xrpcRequest(
      '/xrpc/app.bsky.graph.getListBlocks',
      { token: integrationToken },
    );
    const blockedFeed = await accountRequest('/social/posts', {
      cookie: aliceCookie,
    });
    const removeBlock = await xrpcRequest(
      '/xrpc/com.atproto.repo.deleteRecord',
      {
        method: 'POST',
        token: integrationToken,
        payload: {
          repo: repoDid,
          collection: 'app.bsky.graph.listblock',
          rkey: block.body.uri?.split('/').at(-1),
        },
      },
    );
    if (
      mute.response.status !== 200 ||
      unmute.response.status !== 200 ||
      removeBlock.response.status !== 200 ||
      !mutedLists.body.lists?.some((v) => v.uri === modList.body.uri) ||
      !blockedLists.body.lists?.some((v) => v.uri === modList.body.uri) ||
      mutedFeed.body.nodes?.some((v) => v.id === bobPost.body.id) ||
      blockedFeed.body.nodes?.some((v) => v.id === bobPost.body.id)
    )
      throw new Error(
        `List moderation failed: ${JSON.stringify({ mute: mute.body, ms: mute.response.status, un: unmute.response.status, block: block.body, remove: removeBlock.response.status, muted: mutedLists.body, blocked: blockedLists.body, feed: mutedFeed.body.nodes?.map((v) => v.id), blockedFeed: blockedFeed.body.nodes?.map((v) => v.id), bob: bobPost.body.id })}`,
      );
  }
  const anonymousBookmarks = await fetch(
    `${baseUrl}/social/posts?feed=bookmarks`,
    { headers: { Origin: 'http://localhost:5173' } },
  );
  if (anonymousBookmarks.status !== 401) {
    throw new Error('Anonymous visitors could access a private bookmarks feed');
  }
  const savedPost = await accountRequest(
    `/social/posts/${alicePost.body.id}/bookmark`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
    },
  );
  const duplicateSave = await accountRequest(
    `/social/posts/${alicePost.body.id}/bookmark`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
    },
  );
  const bobBookmarks = await accountRequest('/social/posts?feed=bookmarks', {
    cookie: bobCookie,
  });
  if (
    savedPost.response.status !== 200 ||
    duplicateSave.response.status !== 200 ||
    bobBookmarks.response.status !== 200 ||
    !bobBookmarks.response.headers.get('Cache-Control')?.includes('no-store') ||
    bobBookmarks.body.nodes?.length !== 1 ||
    bobBookmarks.body.nodes[0].id !== alicePost.body.id ||
    bobBookmarks.body.nodes[0].viewerHasBookmarked !== true
  ) {
    throw new Error('A member could not save and retrieve a post privately');
  }
  const reaction = await accountRequest(
    `/social/posts/${alicePost.body.id}/reaction`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: { reaction: 'like' },
    },
  );
  const duplicateReaction = await accountRequest(
    `/social/posts/${alicePost.body.id}/reaction`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: { reaction: 'like' },
    },
  );
  const repost = await accountRequest(
    `/social/posts/${alicePost.body.id}/repost`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
    },
  );
  const duplicateRepost = await accountRequest(
    `/social/posts/${alicePost.body.id}/repost`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
    },
  );
  const hotPage = await (
    await fetch(`${baseUrl}/social/posts?feed=hot&first=2`)
  ).json();
  const hotFirst = await (
    await fetch(`${baseUrl}/social/posts?feed=hot&first=1`)
  ).json();
  const hotNext = await (
    await fetch(
      `${baseUrl}/social/posts?feed=hot&first=1&after=${encodeURIComponent(hotFirst.pageInfo.endCursor)}`,
    )
  ).json();
  if (
    hotFirst.nodes[0]?.id !== hotPage.nodes[0]?.id ||
    hotNext.nodes[0]?.id !== hotPage.nodes[1]?.id ||
    hotFirst.nodes[0]?.id === hotNext.nodes[0]?.id
  ) {
    throw new Error('Hot feed cursor does not preserve ranking across pages');
  }
  const mismatchedCursor = await fetch(
    `${baseUrl}/social/posts?feed=recent&after=${encodeURIComponent(hotFirst.pageInfo.endCursor)}`,
  );
  if (mismatchedCursor.status !== 400) {
    throw new Error('A hot cursor was accepted by the recent feed');
  }
  const bobPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: { name: 'Engagement integration', privileged: true },
    },
  );
  const bobProtocolSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: `did:web:api.baudeberries.com:users:${bobSession.account.id}`,
        password: bobPassword.body.password,
      },
    },
  );
  const bobProtocolToken = bobProtocolSession.body.accessJwt;
  const bobDid = bobProtocolSession.body.did;
  for (const [method, field] of [
    ['getSuggestionsSkeleton', 'actors'],
    ['getSuggestedFeedsSkeleton', 'feeds'],
    ['getSuggestedFeeds', 'feeds'],
  ]) {
    const result = await xrpcRequest(
      '/xrpc/app.bsky.unspecced.' + method + '?limit=2',
    );
    const invalid = await xrpcRequest(
      '/xrpc/app.bsky.unspecced.' +
        method +
        '?viewer=' +
        encodeURIComponent(bobDid),
    );
    if (
      result.response.status !== 200 ||
      !Array.isArray(result.body[field]) ||
      (method.endsWith('Skeleton') && invalid.response.status !== 403) ||
      (method === 'getSuggestionsSkeleton' &&
        result.body.actors.some((a) => typeof a.did !== 'string')) ||
      (method === 'getSuggestedFeedsSkeleton' &&
        result.body.feeds.some((uri) => typeof uri !== 'string'))
    )
      throw new Error(
        'Suggestion skeleton failed: ' +
          JSON.stringify([method, result.body, invalid.body]),
      );
  }
  const gateWrite = (token, repo, collection, record, rkey) =>
    xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
      method: 'POST',
      token,
      payload: {
        repo,
        collection,
        record: {
          $type: collection,
          createdAt: new Date().toISOString(),
          ...record,
        },
        ...(rkey ? { rkey } : {}),
      },
    });
  const gatedRoot = await gateWrite(
    integrationToken,
    repoDid,
    'app.bsky.feed.post',
    { text: 'Controle de respostas' },
  );
  const gatedRef = { uri: gatedRoot.body.uri, cid: gatedRoot.body.cid };
  const gatedReply = await gateWrite(
    bobProtocolToken,
    bobDid,
    'app.bsky.feed.post',
    {
      text: 'Resposta de outro usuário',
      reply: { root: gatedRef, parent: gatedRef },
    },
  );
  const gateRecord = await gateWrite(
    integrationToken,
    repoDid,
    'app.bsky.feed.threadgate',
    {
      post: gatedRoot.body.uri,
      allow: [],
    },
    gatedRoot.body.uri.split('/').at(-1),
  );
  const gatedQuery = new URLSearchParams({ anchor: gatedRoot.body.uri });
  const gatedView = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getPostThreadV2?' + gatedQuery,
  );
  if (
    gatedRoot.response.status !== 200 ||
    gatedReply.response.status !== 200 ||
    gateRecord.response.status !== 200 ||
    gatedView.response.status !== 200 ||
    gatedView.body.thread?.some((item) => item.uri === gatedReply.body.uri)
  )
    throw new Error(
      'Reply permissions failed: ' +
        JSON.stringify([
          gatedRoot.body,
          gatedReply.body,
          gateRecord.body,
          gatedView.body,
        ]),
    );
  const removedGate = await xrpcRequest('/xrpc/com.atproto.repo.deleteRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: 'app.bsky.feed.threadgate',
      rkey: gatedRoot.body.uri.split('/').at(-1),
    },
  });
  const ungatedView = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getPostThreadV2?' + gatedQuery,
  );
  if (
    removedGate.response.status !== 200 ||
    !ungatedView.body.thread?.some((item) => item.uri === gatedReply.body.uri)
  )
    throw new Error(
      'Removing reply permissions failed: ' + JSON.stringify(ungatedView.body),
    );

  for (const [token, repo, record] of [
    [bobProtocolToken, bobDid, gatedReply.body],
    [integrationToken, repoDid, gatedRoot.body],
  ]) {
    const removed = await xrpcRequest('/xrpc/com.atproto.repo.deleteRecord', {
      method: 'POST',
      token,
      payload: {
        repo,
        collection: 'app.bsky.feed.post',
        rkey: record.uri.split('/').at(-1),
      },
    });
    if (removed.response.status !== 200)
      throw new Error('Could not remove gate fixture');
  }
  const engagementRecords = async (collection) =>
    xrpcRequest(
      `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: bobDid, collection })}`,
    );
  const likes = await engagementRecords('app.bsky.feed.like');
  const reposts = await engagementRecords('app.bsky.feed.repost');
  const aliceRecord = nativeRecords.body.records.find((record) =>
    record.value.text.includes('Jogo da Alice atualizado'),
  );
  if (
    !bobProtocolToken ||
    likes.body.records?.length !== 1 ||
    reposts.body.records?.length !== 1 ||
    likes.body.records[0].value.subject.uri !== aliceRecord.uri ||
    likes.body.records[0].value.subject.cid !== aliceRecord.cid ||
    reposts.body.records[0].value.subject.uri !== aliceRecord.uri
  ) {
    throw new Error(
      'Native engagement did not produce signed like and repost records ' +
        JSON.stringify({
          sessionStatus: bobProtocolSession.response.status,
          sessionError: bobProtocolSession.body.error,
          did: bobDid,
          likes: likes.body,
          reposts: reposts.body,
          aliceRecord,
        }),
    );
  }
  const notifications = await xrpcRequest(
    '/xrpc/app.bsky.notification.listNotifications',
    {
      token: integrationToken,
    },
  );
  const notificationLikes = await xrpcRequest(
    '/xrpc/app.bsky.notification.listNotifications?reasons=like',
    { token: integrationToken },
  );
  const anonymousNotifications = await xrpcRequest(
    '/xrpc/app.bsky.notification.listNotifications',
  );
  if (
    notifications.response.status !== 200 ||
    notificationLikes.response.status !== 200 ||
    anonymousNotifications.response.status !== 401 ||
    !notificationLikes.body.notifications?.some(
      (n) =>
        n.reason === 'like' &&
        n.author.did === bobDid &&
        n.reasonSubject === aliceRecord.uri,
    )
  ) {
    throw new Error(
      'Notification projection failed: ' +
        JSON.stringify([notifications.body, notificationLikes.body]),
    );
  }
  const groupedNotifications = await xrpcRequest(
    '/xrpc/app.bsky.notification.getGroupedNotifications?feed=all&limit=50',
    { token: integrationToken },
  );
  const anonymousGroups = await xrpcRequest(
    '/xrpc/app.bsky.notification.getGroupedNotifications',
  );
  if (
    groupedNotifications.response.status !== 200 ||
    anonymousGroups.response.status !== 401 ||
    !groupedNotifications.body.groups?.some(
      (g) =>
        g.kind?.$type.endsWith('#likeGroup') &&
        g.kind.post === aliceRecord.uri &&
        g.kind.items.some((item) => item.actor === bobDid),
    )
  )
    throw new Error(
      'Grouped notification projection failed: ' +
        JSON.stringify(groupedNotifications.body),
    );
  const likesView = await xrpcRequest(
    `/xrpc/app.bsky.feed.getLikes?${new URLSearchParams({ uri: aliceRecord.uri })}`,
  );
  const repostView = await xrpcRequest(
    `/xrpc/app.bsky.feed.getRepostedBy?${new URLSearchParams({ uri: aliceRecord.uri })}`,
  );
  if (
    likesView.response.status !== 200 ||
    likesView.body.likes?.[0]?.actor.did !== bobDid ||
    repostView.response.status !== 200 ||
    repostView.body.repostedBy?.[0]?.did !== bobDid
  ) {
    throw new Error('Engagement views did not expose the signed interactions');
  }
  const actorLikesPath = `/xrpc/app.bsky.feed.getActorLikes?${new URLSearchParams({ actor: bobDid })}`;
  const privateLikes = await xrpcRequest(actorLikesPath);
  const otherLikes = await xrpcRequest(actorLikesPath, {
    token: integrationToken,
  });
  const ownLikes = await xrpcRequest(actorLikesPath, {
    token: bobProtocolToken,
  });
  if (
    privateLikes.response.status !== 401 ||
    otherLikes.response.status !== 403 ||
    ownLikes.response.status !== 200 ||
    ownLikes.body.feed?.[0]?.post?.uri !== aliceRecord.uri
  ) {
    throw new Error('Actor likes were not restricted to their owner');
  }
  const bobPosts = await xrpcRequest(
    `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: bobDid, collection: 'app.bsky.feed.post' })}`,
  );
  const bobRecord = bobPosts.body.records[0];
  const externalLike = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.like',
        record: {
          $type: 'app.bsky.feed.like',
          subject: { uri: bobRecord.uri, cid: bobRecord.cid },
          createdAt: new Date().toISOString(),
        },
      },
    },
  );
  const bobDetail = await accountRequest(`/social/posts/${bobPost.body.id}`);
  if (
    externalLike.response.status !== 200 ||
    bobDetail.body.reactionCount !== 1
  ) {
    throw new Error(
      `Protocol like was not projected: ${JSON.stringify(externalLike.body)} ${JSON.stringify(bobDetail.body)}`,
    );
  }
  const removedExternalLike = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.like',
        rkey: externalLike.body.uri.split('/').at(-1),
      },
    },
  );
  const bobDetailAfter = await accountRequest(
    `/social/posts/${bobPost.body.id}`,
  );
  if (
    removedExternalLike.response.status !== 200 ||
    bobDetailAfter.body.reactionCount !== 0
  ) {
    throw new Error('Protocol like deletion was not projected');
  }
  const nativeBlock = await accountRequest(
    `/social/accounts/${bobSession.account.id}/block`,
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    },
  );
  const relationshipPath = `/xrpc/app.bsky.graph.getRelationships?${new URLSearchParams(
    [
      ['actor', repoDid],
      ['others', bobDid],
      ['others', 'did:plc:invalid'],
    ],
  )}`;
  const blockedRelationship = await xrpcRequest(relationshipPath);
  const signedBlocks = await xrpcRequest(
    `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: repoDid, collection: 'app.bsky.graph.block' })}`,
  );
  if (
    nativeBlock.response.status !== 200 ||
    signedBlocks.body.records?.length !== 1 ||
    blockedRelationship.body.relationships?.[0]?.blocking !==
      signedBlocks.body.records[0].uri ||
    blockedRelationship.body.relationships?.[1]?.notFound !== true
  ) {
    throw new Error('Native block was not projected to the signed graph');
  }
  const nativeUnblock = await accountRequest(
    `/social/accounts/${bobSession.account.id}/block`,
    {
      method: 'DELETE',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    },
  );
  const protocolBlock = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: bobProtocolToken,
      payload: {
        repo: bobDid,
        collection: 'app.bsky.graph.block',
        record: {
          $type: 'app.bsky.graph.block',
          subject: repoDid,
          createdAt: new Date().toISOString(),
        },
      },
    },
  );
  const reverseRelationship = await xrpcRequest(relationshipPath);
  const protocolUnblock = await xrpcRequest(
    '/xrpc/com.atproto.repo.deleteRecord',
    {
      method: 'POST',
      token: bobProtocolToken,
      payload: {
        repo: bobDid,
        collection: 'app.bsky.graph.block',
        rkey: protocolBlock.body.uri?.split('/').at(-1),
      },
    },
  );
  if (
    nativeUnblock.response.status !== 200 ||
    protocolBlock.response.status !== 200 ||
    reverseRelationship.body.relationships?.[0]?.blockedBy !==
      protocolBlock.body.uri ||
    protocolUnblock.response.status !== 200
  )
    throw new Error('Protocol block graph synchronization failed');
  const interactionFeed = await fetch(
    `${baseUrl}/social/posts?q=${encodeURIComponent('Jogo da Alice')}`,
    { headers: { Origin: 'http://localhost:5173', Cookie: bobCookie } },
  );
  const interactionFeedBody = await interactionFeed.json();
  if (
    reaction.response.status !== 200 ||
    duplicateReaction.response.status !== 200 ||
    repost.response.status !== 200 ||
    duplicateRepost.response.status !== 200 ||
    interactionFeedBody.nodes?.[0]?.reactionCount !== 1 ||
    interactionFeedBody.nodes[0].repostCount !== 1 ||
    interactionFeedBody.nodes[0].viewerReaction !== 'like' ||
    interactionFeedBody.nodes[0].viewerHasReposted !== true ||
    interactionFeedBody.nodes[0].viewerHasBookmarked !== true ||
    !interactionFeed.headers.get('Cache-Control')?.includes('no-store')
  ) {
    throw new Error(
      'Social post summaries omitted interaction state and counts',
    );
  }
  const quotePost = await jsonRequest(
    '/social/posts',
    {
      title: 'Uma citação da comunidade',
      bodyMarkdown: 'Comentário sobre a publicação original.',
      quotePostId: bobPost.body.id,
    },
    { cookie: aliceCookie, csrfToken: aliceSession.csrfToken },
  );
  const quoteFeed = await fetch(`${baseUrl}/social/posts?q=citação`, {
    headers: { Origin: 'http://localhost:5173', Cookie: bobCookie },
  });
  const quoteFeedBody = await quoteFeed.json();
  if (
    quotePost.response.status !== 200 ||
    !quotePost.body.id ||
    quoteFeed.status !== 200 ||
    quoteFeedBody.nodes?.[0]?.quotePostId !== bobPost.body.id ||
    quoteFeedBody.nodes[0].quotePostTitle !== 'Ferramenta do Beto' ||
    quoteFeedBody.nodes[0].quotePostAuthorDisplayName !== 'Beto Teste'
  ) {
    throw new Error(
      `A quoted post did not retain its public source record: quoteStatus=${quotePost.response.status}, quote=${JSON.stringify(quotePost.body)}, feedStatus=${quoteFeed.status}, feed=${JSON.stringify(quoteFeedBody)}\n${workerOutput}`,
    );
  }
  const invalidQuote = await jsonRequest(
    '/social/posts',
    {
      title: 'Citação inválida',
      bodyMarkdown: 'Não deve ser publicada.',
      quotePostId: '00000000-0000-4000-8000-000000000004',
    },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (
    invalidQuote.response.status !== 404 ||
    invalidQuote.body.code !== 'QUOTE_NOT_FOUND'
  ) {
    throw new Error('The social API allowed quoting a hidden post');
  }
  const aliceFollowsBob = await accountRequest(
    `/social/accounts/${bobSession.account.id}/follow`,
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    },
  );
  if (aliceFollowsBob.response.status !== 200) {
    throw new Error('Alice could not follow Bob without an approval step');
  }
  const subscription = await xrpcRequest(
    '/xrpc/app.bsky.notification.putActivitySubscription',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        subject: bobDid,
        activitySubscription: { post: true, reply: true },
      },
    },
  );
  const subscriptions = await xrpcRequest(
    '/xrpc/app.bsky.notification.listActivitySubscriptions',
    {
      token: integrationToken,
    },
  );
  const subscribedPost = await jsonRequest(
    '/social/posts',
    {
      title: 'Publicação de atividade',
      bodyMarkdown: 'Teste de inscrição de atividade.',
    },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  const activityNotifications = await xrpcRequest(
    '/xrpc/app.bsky.notification.listNotifications?reasons=subscribed-post',
    { token: integrationToken },
  );
  if (
    subscription.response.status !== 200 ||
    !subscriptions.body.subscriptions?.some((s) => s.did === bobDid) ||
    subscribedPost.response.status !== 200 ||
    !activityNotifications.body.notifications?.some(
      (n) => n.author.did === bobDid && n.reason === 'subscribed-post',
    )
  )
    throw new Error(
      `Activity subscription failed: ${JSON.stringify([subscription.body, subscriptions.body, activityNotifications.body])}`,
    );
  const signedFollows = await xrpcRequest(
    `/xrpc/com.atproto.repo.listRecords?${new URLSearchParams({ repo: repoDid, collection: 'app.bsky.graph.follow' })}`,
  );
  if (
    !signedFollows.body.records?.some(
      (record) =>
        record.value.subject ===
        `did:web:api.baudeberries.com:users:${bobSession.account.id}`,
    )
  ) {
    throw new Error('Native follows did not update the signed repository');
  }
  const bobHandle = `member-${bobSession.account.id.replaceAll('-', '').slice(-12)}`;
  const aliceHandle = `member-${aliceSession.account.id.replaceAll('-', '').slice(-12)}`;
  const bobAtprotoHandle = `${bobHandle}.social.baudeberries.com`;
  const aliceAtprotoHandle = `${aliceHandle}.social.baudeberries.com`;
  const atprotoFollows = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollows?actor=${encodeURIComponent(aliceHandle)}&limit=1`,
  );
  const atprotoTopFollows = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollows?actor=${encodeURIComponent(aliceHandle)}&sort=top&limit=1`,
  );
  const graphReadAppPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Graph read integration', privileged: true },
    },
  );
  const graphReadSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: aliceHandle,
        password: graphReadAppPassword.body.password,
      },
    },
  );
  const atprotoKnownFollowers = await xrpcRequest(
    `/xrpc/app.bsky.graph.getKnownFollowers?actor=${encodeURIComponent(bobHandle)}&limit=10`,
    { token: graphReadSession.body.accessJwt },
  );
  const unauthenticatedAtprotoKnownFollowers = await xrpcRequest(
    `/xrpc/app.bsky.graph.getKnownFollowers?actor=${encodeURIComponent(bobHandle)}`,
  );
  const knownFollowersPath = '/xrpc/app.bsky.graph.getKnownFollowers';
  for (const [query, token, status, error] of [
    ['', undefined, 400, 'InvalidRequest'],
    [
      '?actor=' + encodeURIComponent(bobHandle) + '&limit=0',
      undefined,
      400,
      'InvalidRequest',
    ],
    [
      '?actor=' + encodeURIComponent(bobHandle) + '&cursor=invalid',
      undefined,
      400,
      'InvalidRequest',
    ],
    [
      '?actor=' +
        encodeURIComponent(bobHandle) +
        '&cursor=' +
        Buffer.from(
          JSON.stringify({ rank: 1, createdAt: 'x', accountId: 'x' }),
        ).toString('base64url'),
      undefined,
      400,
      'InvalidRequest',
    ],
    ['?actor=' + encodeURIComponent(bobHandle), 'invalid', 401, 'InvalidToken'],
    [
      '?actor=missing.example',
      graphReadSession.body.accessJwt,
      404,
      'ActorNotFound',
    ],
  ]) {
    const result = await xrpcRequest(knownFollowersPath + query, { token });
    if (result.response.status !== status || result.body.code !== error)
      throw new Error(
        'Known followers validation failed: ' + JSON.stringify(result.body),
      );
  }
  const knownOptions = await fetch(baseUrl + knownFollowersPath, {
    method: 'OPTIONS',
    headers: { Origin: 'http://localhost:5173' },
  });
  const knownPost = await xrpcRequest(knownFollowersPath, {
    method: 'POST',
    payload: {},
  });
  const knownOrigin = await fetch(baseUrl + knownFollowersPath, {
    headers: { Origin: 'https://untrusted.example' },
  });
  if (
    knownOptions.status !== 204 ||
    knownPost.response.status !== 405 ||
    knownOrigin.status !== 403
  )
    throw new Error('Known followers method or origin guard failed');
  const revokeGraphReadAppPassword = await accountRequest(
    '/xrpc/com.atproto.server.revokeAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Graph read integration' },
    },
  );
  const atprotoProfile = await xrpcRequest(
    `/xrpc/app.bsky.actor.getProfile?actor=${encodeURIComponent(bobAtprotoHandle)}`,
  );
  const atprotoProfiles = await xrpcRequest(
    `/xrpc/app.bsky.actor.getProfiles?actors=${encodeURIComponent(bobHandle)}&actors=${encodeURIComponent(aliceHandle)}&actors=missing.example`,
  );
  const atprotoActorSearch = await xrpcRequest(
    `/xrpc/app.bsky.actor.searchActors?q=${encodeURIComponent(bobHandle)}&limit=5`,
  );
  const actorSkeleton = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.searchActorsSkeleton?' +
      new URLSearchParams({
        q: bobHandle,
        typeahead: 'true',
        limit: '5',
      }),
  );
  if (
    actorSkeleton.response.status !== 200 ||
    actorSkeleton.body.actors?.[0]?.did !==
      atprotoActorSearch.body.actors?.[0]?.did ||
    Object.keys(actorSkeleton.body.actors?.[0] ?? {}).length !== 1
  ) {
    throw new Error(
      'Actor search skeleton failed: ' + JSON.stringify(actorSkeleton.body),
    );
  }
  const atprotoActorTypeahead = await xrpcRequest(
    `/xrpc/app.bsky.actor.searchActorsTypeahead?q=${encodeURIComponent(bobHandle.slice(0, 8))}`,
  );
  const atprotoSuggestionsPage = await xrpcRequest(
    '/xrpc/app.bsky.actor.getSuggestions?limit=1',
  );
  const atprotoSuggestionsNextPage = await xrpcRequest(
    `/xrpc/app.bsky.actor.getSuggestions?limit=1&cursor=${encodeURIComponent(atprotoSuggestionsPage.body.cursor ?? '')}`,
  );
  const invalidAtprotoActorSearchCursor = await xrpcRequest(
    `/xrpc/app.bsky.actor.searchActors?q=${encodeURIComponent(bobHandle)}&cursor=invalid`,
  );
  const invalidAtprotoSuggestionsCursor = await xrpcRequest(
    '/xrpc/app.bsky.actor.getSuggestions?cursor=invalid',
  );
  const atprotoFollowers = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollowers?actor=${encodeURIComponent(bobHandle)}&limit=1`,
  );
  const invalidAtprotoGraphCursor = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollows?actor=${encodeURIComponent(aliceHandle)}&cursor=not-a-cursor`,
  );
  const invalidAtprotoGraphSort = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollows?actor=${encodeURIComponent(aliceHandle)}&sort=random`,
  );
  const invalidAtprotoGraphLimit = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollows?actor=${encodeURIComponent(aliceHandle)}&limit=101`,
  );
  const unknownAtprotoGraphActor = await xrpcRequest(
    '/xrpc/app.bsky.graph.getFollowers?actor=missing.example',
  );
  const atprotoServerDescription = await xrpcRequest(
    '/xrpc/com.atproto.server.describeServer',
  );
  const atprotoResolvedHandle = await xrpcRequest(
    `/xrpc/com.atproto.identity.resolveHandle?handle=${encodeURIComponent(aliceAtprotoHandle)}`,
  );
  const atprotoResolvedDid = await xrpcRequest(
    `/xrpc/com.atproto.identity.resolveDid?did=${encodeURIComponent(`did:web:api.baudeberries.com:users:${aliceSession.account.id}`)}`,
  );
  const atprotoResolvedIdentity = await xrpcRequest(
    `/xrpc/com.atproto.identity.resolveIdentity?identifier=${encodeURIComponent(aliceAtprotoHandle)}`,
  );
  const refreshedIdentity = await xrpcRequest(
    '/xrpc/com.atproto.identity.refreshIdentity',
    {
      method: 'POST',
      payload: { identifier: aliceAtprotoHandle },
    },
  );
  const invalidRefresh = await xrpcRequest(
    '/xrpc/com.atproto.identity.refreshIdentity',
    {
      method: 'POST',
      payload: {},
    },
  );
  if (
    refreshedIdentity.response.status !== 200 ||
    refreshedIdentity.body.did !== atprotoResolvedIdentity.body.did ||
    invalidRefresh.response.status !== 400
  )
    throw new Error(
      'Identity refresh failed: ' +
        JSON.stringify([refreshedIdentity.body, invalidRefresh.body]),
    );
  const unknownAtprotoHandle = await xrpcRequest(
    '/xrpc/com.atproto.identity.resolveHandle?handle=missing.social.baudeberries.com',
  );
  if (
    atprotoFollows.response.status !== 200 ||
    atprotoFollows.body.subject?.handle !== aliceAtprotoHandle ||
    atprotoFollows.body.follows?.[0]?.handle !== bobAtprotoHandle ||
    !Number.isFinite(Date.parse(atprotoFollows.body.subject?.createdAt)) ||
    atprotoTopFollows.response.status !== 200 ||
    atprotoTopFollows.body.follows?.[0]?.handle !== bobAtprotoHandle ||
    atprotoKnownFollowers.response.status !== 200 ||
    graphReadAppPassword.response.status !== 200 ||
    graphReadSession.response.status !== 200 ||
    atprotoKnownFollowers.body.subject?.handle !== bobAtprotoHandle ||
    !Array.isArray(atprotoKnownFollowers.body.followers) ||
    !atprotoKnownFollowers.response.headers
      .get('Cache-Control')
      ?.includes('no-store') ||
    unauthenticatedAtprotoKnownFollowers.response.status !== 401 ||
    revokeGraphReadAppPassword.response.status !== 200 ||
    atprotoProfile.response.status !== 200 ||
    atprotoProfile.body.handle !== bobAtprotoHandle ||
    atprotoProfile.body.followersCount < 1 ||
    atprotoProfiles.response.status !== 200 ||
    atprotoProfiles.body.profiles?.length !== 2 ||
    !atprotoProfiles.body.profiles.some(
      (profile) =>
        profile.did ===
        `did:web:api.baudeberries.com:users:${bobSession.account.id}`,
    ) ||
    atprotoActorSearch.response.status !== 200 ||
    !atprotoActorSearch.body.actors?.some(
      (profile) =>
        profile.did ===
        `did:web:api.baudeberries.com:users:${bobSession.account.id}`,
    ) ||
    atprotoActorTypeahead.response.status !== 200 ||
    !atprotoActorTypeahead.body.actors?.some(
      (profile) =>
        profile.did ===
        `did:web:api.baudeberries.com:users:${bobSession.account.id}`,
    ) ||
    atprotoSuggestionsPage.response.status !== 200 ||
    atprotoSuggestionsPage.body.actors?.length !== 1 ||
    !atprotoSuggestionsPage.body.cursor ||
    atprotoSuggestionsNextPage.response.status !== 200 ||
    atprotoSuggestionsNextPage.body.actors?.length !== 1 ||
    atprotoSuggestionsNextPage.body.actors[0]?.did ===
      atprotoSuggestionsPage.body.actors[0]?.did ||
    invalidAtprotoActorSearchCursor.response.status !== 400 ||
    invalidAtprotoSuggestionsCursor.response.status !== 400 ||
    atprotoFollowers.response.status !== 200 ||
    atprotoFollowers.body.subject?.handle !== bobAtprotoHandle ||
    atprotoFollowers.body.followers?.[0]?.handle !== aliceAtprotoHandle ||
    invalidAtprotoGraphCursor.response.status !== 400 ||
    invalidAtprotoGraphSort.response.status !== 400 ||
    invalidAtprotoGraphLimit.response.status !== 400 ||
    unknownAtprotoGraphActor.response.status !== 404 ||
    atprotoServerDescription.response.status !== 200 ||
    atprotoServerDescription.body.did !== 'did:web:api.baudeberries.com' ||
    atprotoResolvedHandle.response.status !== 200 ||
    atprotoResolvedHandle.body.did !==
      `did:web:api.baudeberries.com:users:${aliceSession.account.id}` ||
    atprotoResolvedDid.response.status !== 200 ||
    atprotoResolvedDid.body.didDoc?.id !==
      `did:web:api.baudeberries.com:users:${aliceSession.account.id}` ||
    atprotoResolvedIdentity.response.status !== 200 ||
    atprotoResolvedIdentity.body.handle !== aliceAtprotoHandle ||
    unknownAtprotoHandle.response.status !== 400
  ) {
    throw new Error(
      `AT Protocol graph/profile read APIs failed: ${JSON.stringify({ follows: atprotoFollows.body, followers: atprotoFollowers.body, profile: { status: atprotoProfile.response.status, body: atprotoProfile.body }, profiles: { status: atprotoProfiles.response.status, body: atprotoProfiles.body }, actorSearch: { status: atprotoActorSearch.response.status, body: atprotoActorSearch.body }, typeahead: { status: atprotoActorTypeahead.response.status, body: atprotoActorTypeahead.body }, suggestions: { page: atprotoSuggestionsPage.body, next: atprotoSuggestionsNextPage.body }, knownFollowers: { status: atprotoKnownFollowers.response.status, body: atprotoKnownFollowers.body, cacheControl: atprotoKnownFollowers.response.headers.get('Cache-Control') }, unauthenticatedKnownFollowers: unauthenticatedAtprotoKnownFollowers.response.status, invalidCursor: invalidAtprotoGraphCursor.response.status, unknownActor: unknownAtprotoGraphActor.response.status })}`,
    );
  }
  const bobPublicProfile = await accountRequest(
    `/social/profiles/${bobHandle}`,
    { cookie: aliceCookie },
  );
  if (
    bobPublicProfile.response.status !== 200 ||
    bobPublicProfile.body.profile?.handle !== bobHandle ||
    bobPublicProfile.body.profile?.followerCount !== 1 ||
    !bobPublicProfile.body.posts?.nodes?.some(
      (post) => post.id === bobPost.body.id,
    )
  ) {
    throw new Error(
      'Public profile did not include the account and published post',
    );
  }
  const bobFollowers = await getJson(
    `/social/profiles/${bobHandle}/followers?first=1`,
  );
  if (
    bobFollowers.nodes.length !== 1 ||
    bobFollowers.nodes[0].id !== aliceSession.account.id ||
    bobFollowers.pageInfo.hasNextPage
  ) {
    throw new Error('Public profile follower list did not show Alice');
  }
  const invalidFollowerCursor = await accountRequest(
    `/social/profiles/${bobHandle}/followers?first=1&after=invalid`,
  );
  if (
    invalidFollowerCursor.response.status !== 400 ||
    invalidFollowerCursor.body.code !== 'INVALID_CURSOR'
  ) {
    throw new Error('Follower pagination accepted a malformed cursor');
  }
  const aliceFollowingFeed = await accountRequest(
    '/social/posts?first=10&feed=following',
    { cookie: aliceCookie },
  );
  if (
    aliceFollowingFeed.response.status !== 200 ||
    !aliceFollowingFeed.body.nodes.some((post) => post.id === bobPost.body.id)
  ) {
    throw new Error('Following feed did not include the followed account post');
  }
  const bobNotificationPreferences = await accountRequest(
    '/social/notifications/preferences',
    { cookie: bobCookie },
  );
  const mobileFollow = await accountRequest(
    `/social/accounts/${bobSession.account.id}/follow`,
    {
      method: 'POST',
      cookie: mobileCookie,
      csrfToken: mobileExchange.body.csrfToken,
    },
  );
  const bobNotifications = await accountRequest(
    '/social/notifications?first=1',
    {
      cookie: bobCookie,
    },
  );
  if (
    bobNotifications.body.unreadCount < 1 ||
    !bobNotifications.body.pageInfo?.hasNextPage ||
    !bobNotifications.body.pageInfo?.endCursor
  ) {
    throw new Error('Following did not create an unread notification for Bob');
  }
  const bobNotificationPageTwo = await accountRequest(
    `/social/notifications?first=1&after=${encodeURIComponent(bobNotifications.body.pageInfo.endCursor)}`,
    { cookie: bobCookie },
  );
  const followNotice = [
    ...(bobNotifications.body.nodes ?? []),
    ...(bobNotificationPageTwo.body.nodes ?? []),
  ].find(
    (notice) =>
      notice.kind === 'follow' && notice.actor?.id === aliceSession.account.id,
  );
  const savedNotificationPreferences = await accountRequest(
    '/social/notifications/preferences',
    {
      method: 'PATCH',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: {
        followsEnabled: false,
        commentsEnabled: true,
        reactionsEnabled: true,
        repostsEnabled: true,
        mentionsEnabled: true,
      },
    },
  );
  const mobileUnfollow = await accountRequest(
    `/social/accounts/${bobSession.account.id}/follow`,
    {
      method: 'DELETE',
      cookie: mobileCookie,
      csrfToken: mobileExchange.body.csrfToken,
    },
  );
  const mutedFollow = await accountRequest(
    `/social/accounts/${bobSession.account.id}/follow`,
    {
      method: 'POST',
      cookie: mobileCookie,
      csrfToken: mobileExchange.body.csrfToken,
    },
  );
  const bobUnreadNotifications = await accountRequest(
    '/social/notifications?filter=unread',
    { cookie: bobCookie },
  );
  const bobHistoryNotifications = await accountRequest(
    '/social/notifications?filter=history',
    { cookie: bobCookie },
  );
  const invalidNotificationCursor = await accountRequest(
    '/social/notifications?after=invalid',
    { cookie: bobCookie },
  );
  const invalidNotificationFilter = await accountRequest(
    '/social/notifications?filter=private',
    { cookie: bobCookie },
  );
  const bobAtprotoAppPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: { name: 'Notification client', privileged: true },
    },
  );
  const bobAtprotoSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'member-000000000102',
        password: bobAtprotoAppPassword.body.password,
      },
    },
  );
  // Private chat must use the shared identity and enforce membership.
  const chatPassword = await accountRequest(
    '/xrpc/com.atproto.server.createAppPassword',
    {
      method: 'POST',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
      payload: { name: 'Chat integration', privileged: true },
    },
  );
  const chatSession = await xrpcRequest(
    '/xrpc/com.atproto.server.createSession',
    {
      method: 'POST',
      payload: {
        identifier: 'member-000000000101',
        password: chatPassword.body.password,
      },
    },
  );
  const chatToken = chatSession.body.accessJwt;
  const chatMetadataPath =
    '/xrpc/chat.bsky.moderation.getActorMetadata?' +
    new URLSearchParams({ actor: chatSession.body.did });
  const chatMetadata = await xrpcRequest(chatMetadataPath, {
    token: adminToken,
  });
  const chatMetadataDenied = await xrpcRequest(chatMetadataPath, {
    token: chatToken,
  });
  const chatMetadataAnonymous = await xrpcRequest(chatMetadataPath);
  if (
    chatMetadata.response.status !== 200 ||
    chatMetadata.body.all?.messagesSent !== 0 ||
    chatMetadataDenied.response.status !== 403 ||
    chatMetadataAnonymous.response.status !== 401 ||
    chatMetadata.response.headers.get('cache-control') !== 'private, no-store'
  )
    throw new Error('Chat moderation metadata authorization failed');
  if (!chatToken)
    throw new Error(`Chat session failed: ${JSON.stringify(chatSession.body)}`);
  const chat = '/xrpc/chat.bsky.convo.';
  // A conta destinatária aceita apenas pessoas seguidas por padrão.
  const chatMembersPath =
    chat +
    'getConvoForMembers?' +
    new URLSearchParams([
      ['members', repoDid],
      ['members', bobAtprotoSession.body.did],
    ]);
  const defaultChat = await xrpcRequest(chatMembersPath, { token: chatToken });
  assert.equal(defaultChat.response.status, 403);
  const chatDeclaration = await xrpcRequest(
    '/xrpc/com.atproto.repo.putRecord',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: {
        repo: bobAtprotoSession.body.did,
        collection: 'chat.bsky.actor.declaration',
        rkey: 'self',
        record: { $type: 'chat.bsky.actor.declaration', allowIncoming: 'all' },
      },
    },
  );
  assert.equal(
    chatDeclaration.response.status,
    200,
    JSON.stringify(chatDeclaration.body),
  );
  const convo = await xrpcRequest(
    `${chat}getConvoForMembers?${new URLSearchParams([
      ['members', repoDid],
      ['members', bobAtprotoSession.body.did],
    ])}`,
    { token: chatToken },
  );
  if (convo.response.status !== 200 || !convo.body.convo?.id)
    throw new Error(`Chat creation failed: ${JSON.stringify(convo.body)}`);
  const convoId = convo.body.convo.id;
  const moderationConvo = await xrpcRequest(
    '/xrpc/chat.bsky.moderation.getConvo?' + new URLSearchParams({ convoId }),
    { token: adminToken },
  );
  const moderationMembers = await xrpcRequest(
    '/xrpc/chat.bsky.moderation.getConvoMembers?' +
      new URLSearchParams({ convoId, limit: '1' }),
    { token: adminToken },
  );
  const moderationList = await xrpcRequest(
    '/xrpc/chat.bsky.moderation.getConvos?' +
      new URLSearchParams([
        ['convoIds', convoId],
        ['convoIds', 'missing'],
      ]),
    { token: adminToken },
  );
  const moderationDenied = await xrpcRequest(
    '/xrpc/chat.bsky.moderation.getConvo?' + new URLSearchParams({ convoId }),
    { token: chatToken },
  );
  if (
    moderationConvo.body.convo?.id !== convoId ||
    moderationConvo.body.convo?.lastMessage ||
    moderationMembers.body.members?.length !== 1 ||
    !moderationMembers.body.cursor ||
    moderationList.body.convos?.length !== 1 ||
    moderationDenied.response.status !== 403
  )
    throw new Error('Chat moderation conversation isolation failed');
  const sent = await xrpcRequest(`${chat}sendMessage`, {
    method: 'POST',
    token: chatToken,
    payload: { convoId, message: { text: 'Mensagem privada de teste' } },
  });
  if (
    sent.response.status !== 200 ||
    sent.body.text !== 'Mensagem privada de teste'
  )
    throw new Error('Chat message was not stored');
  const exportChat = (token) =>
    fetch(`${baseUrl}/xrpc/chat.bsky.actor.exportAccountData`, {
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
  const exported = await exportChat(chatToken);
  const exportRows = (await exported.text()).trim().split('\n').map(JSON.parse);
  const otherExport = await exportChat(adminToken);
  const otherRows = (await otherExport.text())
    .trim()
    .split('\n')
    .filter(Boolean)
    .map(JSON.parse);
  const anonymousExport = await exportChat();
  if (
    exported.status !== 200 ||
    !exported.headers.get('content-type')?.includes('application/jsonl') ||
    exported.headers.get('cache-control') !== 'private, no-store' ||
    !exportRows.some(
      (r) =>
        r.type === 'message' &&
        r.id === sent.body.id &&
        r.input?.text === 'Mensagem privada de teste',
    ) ||
    otherExport.status !== 200 ||
    otherRows.some((r) => r.type === 'message' && r.id === sent.body.id) ||
    anonymousExport.status !== 401
  )
    throw new Error('Chat account export isolation failed');
  const chatSubject = {
    $type: 'chat.bsky.convo.defs#messageRef',
    did: chatSession.body.did,
    convoId,
    messageId: sent.body.id,
  };
  const contextPath =
    '/xrpc/chat.bsky.moderation.getMessageContext?' +
    new URLSearchParams({ convoId, messageId: sent.body.id });
  const unreportedContext = await xrpcRequest(contextPath, {
    token: adminToken,
  });
  const chatReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: {
        reasonType: 'com.atproto.moderation.defs#reasonSpam',
        subject: chatSubject,
      },
    },
  );
  const forgedReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: {
        reasonType: 'com.atproto.moderation.defs#reasonSpam',
        subject: { ...chatSubject, did: bobAtprotoSession.body.did },
      },
    },
  );
  const wrongConvo = await xrpcRequest(
    '/xrpc/chat.bsky.moderation.getMessageContext?' +
      new URLSearchParams({ convoId: 'wrong', messageId: sent.body.id }),
    { token: adminToken },
  );
  const negativeWindow = await xrpcRequest(contextPath + '&before=-1', {
    token: adminToken,
  });
  const reportedContext = await xrpcRequest(contextPath, { token: adminToken });
  const deniedContext = await xrpcRequest(contextPath, { token: chatToken });
  if (
    unreportedContext.response.status !== 400 ||
    forgedReport.response.status !== 400 ||
    wrongConvo.response.status !== 400 ||
    negativeWindow.response.status !== 400 ||
    chatReport.response.status !== 200 ||
    reportedContext.response.status !== 200 ||
    !reportedContext.body.messages?.some((m) => m.id === sent.body.id) ||
    deniedContext.response.status !== 403
  )
    throw new Error('Reported chat context authorization failed');
  const accessPath = '/xrpc/chat.bsky.moderation.updateActorAccess';
  const setChatAccess = (allowAccess, token) =>
    xrpcRequest(accessPath, {
      method: 'POST',
      token,
      payload: {
        actor: chatSession.body.did,
        allowAccess,
        ref: 'test-chat-access',
      },
    });
  const accessDenied = await setChatAccess(false, chatToken);
  const accessChanged = await setChatAccess(false, adminToken);
  const blockedStatus = await xrpcRequest('/xrpc/chat.bsky.actor.getStatus', {
    token: chatToken,
  });
  const blockedSend = await xrpcRequest(chat + 'sendMessage', {
    method: 'POST',
    token: chatToken,
    payload: { convoId, message: { text: 'blocked' } },
  });
  const blockedRead = await xrpcRequest(
    chat + 'getMessages?' + new URLSearchParams({ convoId }),
    { token: chatToken },
  );
  const blockedPrefs = await xrpcRequest(
    '/xrpc/chat.bsky.notification.getPreferences',
    { token: chatToken },
  );
  const invalidAccess = await xrpcRequest(accessPath, {
    method: 'POST',
    token: adminToken,
    payload: { actor: chatSession.body.did, allowAccess: 'false' },
  });
  const accessRestored = await setChatAccess(true, adminToken);
  if (
    accessDenied.response.status !== 403 ||
    accessChanged.response.status !== 200 ||
    blockedStatus.body.chatDisabled !== true ||
    blockedSend.response.status !== 403 ||
    accessRestored.response.status !== 200 ||
    blockedRead.response.status !== 403 ||
    blockedPrefs.response.status !== 403 ||
    invalidAccess.response.status !== 400
  )
    throw new Error('Chat actor access enforcement failed');
  const chatQuery = new URLSearchParams({ convoId });
  const bobMessages = await xrpcRequest(`${chat}getMessages?${chatQuery}`, {
    token: bobAtprotoSession.body.accessJwt,
  });
  const anonymousMessages = await xrpcRequest(
    `${chat}getMessages?${chatQuery}`,
  );
  if (
    bobMessages.body.messages?.[0]?.id !== sent.body.id ||
    anonymousMessages.response.status !== 401
  )
    throw new Error('Private chat access control failed');
  const hidden = await xrpcRequest(`${chat}deleteMessageForSelf`, {
    method: 'POST',
    token: bobAtprotoSession.body.accessJwt,
    payload: { convoId, messageId: sent.body.id },
  });
  const afterHide = await xrpcRequest(`${chat}getMessages?${chatQuery}`, {
    token: bobAtprotoSession.body.accessJwt,
  });
  const senderMessages = await xrpcRequest(`${chat}getMessages?${chatQuery}`, {
    token: chatToken,
  });
  if (
    hidden.response.status !== 200 ||
    afterHide.body.messages?.length !== 0 ||
    senderMessages.body.messages?.[0]?.id !== sent.body.id
  )
    throw new Error('Chat deletion leaked across accounts');
  {
    const chatPost = (method, payload, token = chatToken) =>
      xrpcRequest(chat + method, { method: 'POST', token, payload });
    const batch = await chatPost('sendMessageBatch', {
      items: [
        { convoId, message: { text: 'Primeira mensagem em lote' } },
        { convoId, message: { text: 'Segunda mensagem em lote' } },
      ],
    });
    const invalidBatch = await chatPost('sendMessageBatch', { items: [] });
    const invalidMessage = await chatPost('sendMessage', {
      convoId,
      message: { text: 'x'.repeat(1001) },
    });
    if (
      batch.response.status !== 200 ||
      batch.body.items?.length !== 2 ||
      invalidBatch.response.status !== 400 ||
      invalidMessage.response.status !== 400
    )
      throw new Error('Chat batch validation failed');
    const messageId = batch.body.items[0].id;
    const reaction = await chatPost(
      'addReaction',
      { convoId, messageId, value: '👍' },
      bobAtprotoSession.body.accessJwt,
    );
    const badReaction = await chatPost(
      'addReaction',
      { convoId, messageId, value: '' },
      bobAtprotoSession.body.accessJwt,
    );
    const removedReaction = await chatPost(
      'removeReaction',
      { convoId, messageId, value: '👍' },
      bobAtprotoSession.body.accessJwt,
    );
    if (
      reaction.body.message?.reactions?.[0]?.value !== '👍' ||
      badReaction.response.status !== 400 ||
      removedReaction.body.message?.reactions?.length
    )
      throw new Error('Chat reaction lifecycle failed');
    const read = await chatPost(
      'updateRead',
      { convoId, messageId },
      bobAtprotoSession.body.accessJwt,
    );
    const muted = await chatPost('muteConvo', { convoId });
    const unmuted = await chatPost('unmuteConvo', { convoId });
    const allRead = await chatPost('updateAllRead', { status: 'accepted' });
    const badRead = await chatPost('updateAllRead', { status: 'unknown' });
    const logs = await xrpcRequest(chat + 'getLog?cursor=0', {
      token: chatToken,
    });
    const badLog = await xrpcRequest(chat + 'getLog?cursor=-1', {
      token: chatToken,
    });
    const badList = await xrpcRequest(chat + 'listConvos?limit=101', {
      token: chatToken,
    });
    if (
      [read, muted, unmuted, allRead, logs].some(
        (r) => r.response.status !== 200,
      ) ||
      !Array.isArray(logs.body.logs) ||
      badRead.response.status !== 400 ||
      badLog.response.status !== 400 ||
      badList.response.status !== 400
    )
      throw new Error('Chat read state and log validation failed');
  }
  // Seed verified challenges locally; the real SMS provider is exercised separately.
  const contactKey = 'local-contact-test-secret-at-least-32-bytes';
  const phoneA = '+15550101001';
  const phoneB = '+15550101002';
  const phoneDigest = (phone) =>
    createHmac('sha256', contactKey)
      .update('baudeberries:contact:v1:')
      .update(phone)
      .digest('hex');
  const tokenDigest = (token) =>
    createHash('sha256').update(token).digest('hex');
  const tokenA = 'contact-test-token-a-0000000000000000000000';
  const tokenB = 'contact-test-token-b-0000000000000000000000';
  const contactFixture = spawnSync(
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
      '--persist-to',
      persistDirectory,
      '--command',
      `INSERT INTO atproto_contact_tokens(token_hash,account_id,phone_hash,expires_at)
    SELECT '${tokenDigest(tokenA)}',id,'${phoneDigest(phoneA)}',unixepoch()+600 FROM forum_accounts WHERE atproto_did='${chatSession.body.did}';
    INSERT INTO atproto_contact_tokens(token_hash,account_id,phone_hash,expires_at)
    SELECT '${tokenDigest(tokenB)}',id,'${phoneDigest(phoneB)}',unixepoch()+600 FROM forum_accounts WHERE atproto_did='${bobAtprotoSession.body.did}';`,
    ],
    { stdio: 'ignore' },
  );
  if (contactFixture.status !== 0) throw new Error('Contact fixture failed');
  const contactCall = (method, token, payload) =>
    xrpcRequest('/xrpc/app.bsky.contact.' + method, {
      token,
      ...(payload ? { method: 'POST', payload } : {}),
    });
  const importA = await contactCall('importContacts', chatToken, {
    token: tokenA,
    contacts: [phoneB],
  });
  const importB = await contactCall(
    'importContacts',
    bobAtprotoSession.body.accessJwt,
    { token: tokenB, contacts: [phoneA] },
  );
  const matchesA = await contactCall(
    'getMatches',
    bobAtprotoSession.body.accessJwt,
  );
  const reuse = await contactCall('importContacts', chatToken, {
    token: tokenA,
    contacts: [phoneB],
  });
  const dismiss = await contactCall(
    'dismissMatch',
    bobAtprotoSession.body.accessJwt,
    { subject: chatSession.body.did },
  );
  const afterDismiss = await contactCall(
    'getMatches',
    bobAtprotoSession.body.accessJwt,
  );
  const removedContacts = await contactCall(
    'removeData',
    bobAtprotoSession.body.accessJwt,
    {},
  );
  const contactStatus = await contactCall(
    'getSyncStatus',
    bobAtprotoSession.body.accessJwt,
  );
  if (
    importA.response.status !== 200 ||
    importB.response.status !== 200 ||
    matchesA.body.matches?.[0]?.did !== chatSession.body.did ||
    reuse.response.status !== 400 ||
    dismiss.response.status !== 200 ||
    afterDismiss.body.matches?.length !== 0 ||
    removedContacts.response.status !== 200 ||
    contactStatus.body.syncStatus
  )
    throw new Error(
      'Contact discovery failed: ' +
        JSON.stringify([
          importA.body,
          importB.body,
          matchesA.body,
          afterDismiss.body,
          contactStatus.body,
        ]),
    );
  const suggestedPacks = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getSuggestedStarterPacks?limit=2',
    { token: chatToken },
  );
  const packSkeleton = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getSuggestedStarterPacksSkeleton?limit=2',
    { token: chatToken },
  );
  if (
    suggestedPacks.response.status !== 200 ||
    packSkeleton.response.status !== 200 ||
    JSON.stringify(suggestedPacks.body.starterPacks.map((p) => p.uri)) !==
      JSON.stringify(packSkeleton.body.starterPacks)
  )
    throw new Error('Suggested starter pack contracts failed');
  const suggestedUsers = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getSuggestedUsersForDiscover?limit=2',
    { token: chatToken },
  );
  const suggestedSkeleton = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getSuggestedUsersForDiscoverSkeleton?limit=2',
    { token: chatToken },
  );
  const forgedViewer = await xrpcRequest(
    '/xrpc/app.bsky.unspecced.getSuggestedUsersSkeleton?viewer=did:plc:aaaaaaaaaaaaaaaaaaaaaaaa',
  );
  if (
    suggestedUsers.response.status !== 200 ||
    suggestedSkeleton.response.status !== 200 ||
    JSON.stringify(suggestedUsers.body.actors.map((a) => a.did)) !==
      JSON.stringify(suggestedSkeleton.body.dids) ||
    forgedViewer.response.status !== 403
  )
    throw new Error('Suggested users contracts failed');
  const chatStatus = await xrpcRequest('/xrpc/chat.bsky.actor.getStatus', {
    token: chatToken,
  });
  const privateChatStatus = await xrpcRequest(
    '/xrpc/chat.bsky.actor.getStatus',
  );
  if (
    chatStatus.body.chatDisabled !== false ||
    chatStatus.body.groupMemberLimit !== 100 ||
    privateChatStatus.response.status !== 401
  )
    throw new Error('Chat status authorization failed');
  const chatPrefsPath = '/xrpc/chat.bsky.notification.';
  for (const method of [
    'startUpload',
    'uploadPart',
    'finishUpload',
    'abortUpload',
    'getUploadStatus',
  ]) {
    const denied = await xrpcRequest('/xrpc/app.bsky.video.' + method, {
      method: method === 'getUploadStatus' ? 'GET' : 'POST',
    });
    if (denied.response.status !== 401)
      throw new Error('Unauthenticated video upload accepted: ' + method);
  }
  const chatPrefs = await xrpcRequest(chatPrefsPath + 'getPreferences', {
    token: chatToken,
  });
  const chatPrefsWrite = await xrpcRequest(chatPrefsPath + 'putPreferences', {
    method: 'POST',
    token: chatToken,
    payload: { chatRequest: { include: 'follows', push: true } },
  });
  const chatPrefsAfter = await xrpcRequest(chatPrefsPath + 'getPreferences', {
    token: chatToken,
  });
  const chatPrefsInvalid = await xrpcRequest(chatPrefsPath + 'putPreferences', {
    method: 'POST',
    token: chatToken,
    payload: { chat: { include: 'invalid', push: true } },
  });
  const chatPrefsAnonymous = await xrpcRequest(
    chatPrefsPath + 'getPreferences',
  );
  if (
    chatPrefs.response.status !== 200 ||
    chatPrefsWrite.response.status !== 200 ||
    chatPrefsAfter.body.preferences.chatRequest.include !== 'follows' ||
    chatPrefsAfter.body.preferences.chatRequest.push !== true ||
    chatPrefsAfter.body.preferences.chat.include !==
      chatPrefs.body.preferences.chat.include ||
    chatPrefsInvalid.response.status !== 400 ||
    chatPrefsAnonymous.response.status !== 401
  )
    throw new Error('Chat notification preferences failed');
  const group = '/xrpc/chat.bsky.group.';
  const groupCall = (method, payload, token = chatToken) =>
    xrpcRequest(group + method, { method: 'POST', token, payload });
  const createdGroup = await groupCall('createGroup', {
    name: 'Equipe de teste',
    members: [bobAtprotoSession.body.did],
  });
  const groupId = createdGroup.body.convo?.id;
  if (!groupId || createdGroup.body.convo.kind?.name !== 'Equipe de teste')
    throw new Error('Group creation failed');
  const convoCall = (method, payload, token = chatToken) =>
    xrpcRequest(chat + method, { method: 'POST', token, payload });
  const deniedLock = await convoCall(
    'lockConvo',
    { convoId: groupId },
    bobAtprotoSession.body.accessJwt,
  );
  const lockedGroup = await convoCall('lockConvo', { convoId: groupId });
  const lockedSend = await convoCall('sendMessage', {
    convoId: groupId,
    message: { text: 'Bloqueado' },
  });
  const unlockedGroup = await convoCall('unlockConvo', { convoId: groupId });
  if (
    deniedLock.response.status !== 403 ||
    lockedGroup.body.convo?.kind?.lockStatus !== 'locked' ||
    lockedSend.response.status !== 403 ||
    unlockedGroup.body.convo?.kind?.lockStatus !== 'unlocked'
  )
    throw new Error(
      'Group locking failed: ' +
        JSON.stringify([
          deniedLock.body,
          lockedGroup.body,
          lockedSend.body,
          unlockedGroup.body,
        ]),
    );
  const forbiddenEdit = await groupCall(
    'editGroup',
    { convoId: groupId, name: 'Alteração indevida' },
    bobAtprotoSession.body.accessJwt,
  );
  if (forbiddenEdit.response.status !== 403)
    throw new Error('Group owner authorization failed');
  const removedMember = await groupCall('removeMembers', {
    convoId: groupId,
    members: [bobAtprotoSession.body.did],
  });
  if (removedMember.response.status !== 200)
    throw new Error('Group member removal failed');
  const createdLink = await groupCall('createJoinLink', {
    convoId: groupId,
    joinRule: 'anyone',
    requireApproval: true,
  });
  const joinCode = createdLink.body.joinLink?.code;
  if (!joinCode) throw new Error('Group join link creation failed');
  const join = await groupCall(
    'requestJoin',
    { code: joinCode },
    bobAtprotoSession.body.accessJwt,
  );
  if (join.body.status !== 'pending')
    throw new Error('Group join request failed');
  const requests = await xrpcRequest(
    group + 'listJoinRequests?' + new URLSearchParams({ convoId: groupId }),
    { token: chatToken },
  );
  if (
    requests.body.requests?.[0]?.requestedBy?.did !== bobAtprotoSession.body.did
  )
    throw new Error('Group join request listing failed');
  const approved = await groupCall('approveJoinRequest', {
    convoId: groupId,
    member: bobAtprotoSession.body.did,
  });
  const groupMessage = await xrpcRequest(chat + 'sendMessage', {
    method: 'POST',
    token: bobAtprotoSession.body.accessJwt,
    payload: { convoId: groupId, message: { text: 'Mensagem do grupo' } },
  });
  if (
    approved.response.status !== 200 ||
    groupMessage.body.text !== 'Mensagem do grupo'
  )
    throw new Error('Group approval or messaging failed');
  await groupCall('disableJoinLink', { convoId: groupId });
  const previews = await xrpcRequest(
    group + 'getJoinLinkPreviews?' + new URLSearchParams({ codes: joinCode }),
    { token: chatToken },
  );
  if (
    previews.body.joinLinkPreviews?.[0]?.$type !==
    'chat.bsky.group.defs#disabledJoinLinkPreviewView'
  )
    throw new Error('Disabled group link preview failed');
  // Exercise group validation and the complete join-link lifecycle.
  for (const [method, payload, status, code] of [
    ['createGroup', { name: '', members: [] }, 400, 'InvalidRequest'],
    ['createGroup', { name: 'Teste', members: [null] }, 400, 'InvalidRequest'],
    [
      'createGroup',
      { name: 'Teste', members: ['did:plc:unknown'] },
      400,
      'RecipientUnavailable',
    ],
    ['editGroup', { convoId: groupId, name: '' }, 400, 'InvalidRequest'],
    ['editGroup', { convoId: 'missing', name: 'Teste' }, 404, 'ConvoNotFound'],
    [
      'createJoinLink',
      { convoId: groupId, joinRule: 'anyone' },
      409,
      'JoinLinkAlreadyExists',
    ],
    [
      'editJoinLink',
      { convoId: groupId, joinRule: 'invalid' },
      400,
      'InvalidRequest',
    ],
    ['requestJoin', {}, 400, 'InvalidRequest'],
    ['requestJoin', { code: joinCode }, 404, 'InvalidJoinLink'],
    ['approveJoinRequest', { convoId: groupId }, 400, 'InvalidRequest'],
    [
      'rejectJoinRequest',
      { convoId: groupId, member: 'did:plc:unknown' },
      404,
      'RequestNotFound',
    ],
    ['addMembers', { convoId: groupId, members: [] }, 400, 'InvalidRequest'],
    [
      'addMembers',
      { convoId: groupId, members: [null] },
      400,
      'InvalidRequest',
    ],
    [
      'removeMembers',
      { convoId: groupId, members: ['did:plc:unknown'] },
      400,
      'RecipientUnavailable',
    ],
  ]) {
    const result = await groupCall(method, payload);
    if (result.response.status !== status || result.body.error !== code)
      throw new Error(
        'Group validation ' +
          method +
          ': ' +
          JSON.stringify([result.response.status, result.body]),
      );
  }
  const renamedGroup = await groupCall('editGroup', {
    convoId: groupId,
    name: 'Equipe atualizada',
  });
  const editedLink = await groupCall('editJoinLink', {
    convoId: groupId,
    joinRule: 'anyone',
    requireApproval: false,
  });
  const enabledLink = await groupCall('enableJoinLink', { convoId: groupId });
  if (
    renamedGroup.body.convo?.kind?.name !== 'Equipe atualizada' ||
    editedLink.response.status !== 200 ||
    enabledLink.response.status !== 200
  )
    throw new Error('Group settings update failed');
  const removedAgain = await groupCall('removeMembers', {
    convoId: groupId,
    members: [bobAtprotoSession.body.did],
  });
  const directJoin = await groupCall(
    'requestJoin',
    { code: joinCode },
    bobAtprotoSession.body.accessJwt,
  );
  if (
    removedAgain.response.status !== 200 ||
    directJoin.body.status !== 'joined'
  )
    throw new Error('Group direct join failed');
  const mutualGroups = await xrpcRequest(
    group +
      'listMutualGroups?' +
      new URLSearchParams({ subject: bobAtprotoSession.body.did }),
    { token: chatToken },
  );
  if (!mutualGroups.body.convos?.some((c) => c.id === groupId))
    throw new Error('Mutual group listing failed');
  const readded = await groupCall('addMembers', {
    convoId: groupId,
    members: [bobAtprotoSession.body.did],
  });
  const readRequests = await groupCall('updateJoinRequestsRead', {
    convoId: groupId,
  });
  if (readded.response.status !== 200 || readRequests.response.status !== 200)
    throw new Error('Group membership update failed');
  const pushRegistration = {
    serviceDid: 'did:web:api.baudeberries.com',
    token: 'local-test-device-token',
    platform: 'android',
    appId: 'com.baudeberries.test',
  };
  const registerPush = await xrpcRequest(
    '/xrpc/app.bsky.notification.registerPush',
    {
      method: 'POST',
      token: chatToken,
      payload: pushRegistration,
    },
  );
  const invalidPush = await xrpcRequest(
    '/xrpc/app.bsky.notification.registerPush',
    {
      method: 'POST',
      token: chatToken,
      payload: { ...pushRegistration, serviceDid: 'did:web:other.example' },
    },
  );
  const anonymousPush = await xrpcRequest(
    '/xrpc/app.bsky.notification.registerPush',
    {
      method: 'POST',
      payload: pushRegistration,
    },
  );
  const unregisterPush = await xrpcRequest(
    '/xrpc/app.bsky.notification.unregisterPush',
    {
      method: 'POST',
      token: chatToken,
      payload: pushRegistration,
    },
  );
  if (
    registerPush.response.status !== 200 ||
    invalidPush.response.status !== 400 ||
    anonymousPush.response.status !== 401 ||
    unregisterPush.response.status !== 200
  )
    throw new Error('Push registration authorization failed');
  const accountStatus = await xrpcRequest(
    '/xrpc/com.atproto.server.checkAccountStatus',
    { token: chatToken },
  );
  const privateStatus = await xrpcRequest(
    '/xrpc/com.atproto.server.checkAccountStatus',
  );
  if (
    accountStatus.response.status !== 200 ||
    !accountStatus.body.activated ||
    !accountStatus.body.repoCommit ||
    accountStatus.body.repoBlocks < 1 ||
    privateStatus.response.status !== 401
  )
    throw new Error('Account inventory failed');
  const deleteChat = (token) =>
    xrpcRequest('/xrpc/chat.bsky.actor.deleteAccount', {
      method: 'POST',
      token,
    });
  const eraseProbe = await xrpcRequest(chat + 'sendMessage', {
    method: 'POST',
    token: chatToken,
    payload: { convoId, message: { text: 'Conteúdo para apagar' } },
  });
  const anonymousDelete = await deleteChat();
  const erased = await deleteChat(chatToken);
  const erasedAgain = await deleteChat(chatToken);
  const remaining = await xrpcRequest(
    chat + 'getMessages?' + new URLSearchParams({ convoId }),
    { token: bobAtprotoSession.body.accessJwt },
  );
  const tombstone = remaining.body.messages?.find(
    (m) => m.id === eraseProbe.body.id,
  );
  const stillActive = await xrpcRequest(
    '/xrpc/com.atproto.server.checkAccountStatus',
    { token: chatToken },
  );
  if (
    eraseProbe.response.status !== 200 ||
    anonymousDelete.response.status !== 401 ||
    erased.response.status !== 200 ||
    erasedAgain.response.status !== 200 ||
    stillActive.response.status !== 200 ||
    tombstone?.$type !== 'chat.bsky.convo.defs#deletedMessageView' ||
    tombstone.text !== undefined
  )
    throw new Error('Chat erasure isolation or idempotency failed');
  const authenticatedAtprotoFollowers = await xrpcRequest(
    `/xrpc/app.bsky.graph.getFollowers?actor=${encodeURIComponent(bobHandle)}`,
    { token: bobAtprotoSession.body.accessJwt },
  );
  const authenticatedAtprotoSuggestions = await xrpcRequest(
    '/xrpc/app.bsky.actor.getSuggestions?limit=10',
    { token: bobAtprotoSession.body.accessJwt },
  );
  const muteAlice = await accountRequest(
    `/social/accounts/${aliceSession.account.id}/mute`,
    {
      method: 'POST',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
    },
  );
  const authenticatedAtprotoMutes = await xrpcRequest(
    '/xrpc/app.bsky.graph.getMutes?limit=10',
    { token: bobAtprotoSession.body.accessJwt },
  );
  const unmuteAlice = await accountRequest(
    `/social/accounts/${aliceSession.account.id}/mute`,
    {
      method: 'DELETE',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
    },
  );
  const scopedMute = await xrpcRequest('/xrpc/app.bsky.graph.muteActor', {
    method: 'POST',
    token: bobAtprotoSession.body.accessJwt,
    payload: { actor: aliceHandle, onlyReposts: true },
  });
  const scopedList = await xrpcRequest('/xrpc/app.bsky.graph.getMutes', {
    token: bobAtprotoSession.body.accessJwt,
  });
  const scopedProfile = await xrpcRequest(
    '/xrpc/app.bsky.actor.getProfile?' +
      new URLSearchParams({ actor: aliceHandle }),
    {
      token: bobAtprotoSession.body.accessJwt,
    },
  );
  const publicProfile = await xrpcRequest(
    '/xrpc/app.bsky.actor.getProfile?' +
      new URLSearchParams({ actor: aliceHandle }),
  );
  const invalidMute = await xrpcRequest('/xrpc/app.bsky.graph.muteActor', {
    method: 'POST',
    token: bobAtprotoSession.body.accessJwt,
    payload: { actor: bobAtprotoSession.body.did },
  });
  const unmuteScoped = await xrpcRequest('/xrpc/app.bsky.graph.unmuteActor', {
    method: 'POST',
    token: bobAtprotoSession.body.accessJwt,
    payload: { actor: aliceHandle },
  });
  if (
    scopedProfile.body.viewer?.muted !== false ||
    scopedProfile.body.viewer?.mutedOnlyReposts !== true ||
    publicProfile.body.viewer !== undefined ||
    scopedMute.response.status !== 200 ||
    invalidMute.response.status !== 400 ||
    unmuteScoped.response.status !== 200 ||
    !scopedList.body.mutes?.some(
      (a) => a.handle === aliceHandle + '.social.baudeberries.com',
    )
  )
    throw new Error(
      'Scoped actor mute failed: ' +
        JSON.stringify([
          scopedMute.body,
          scopedList.body,
          invalidMute.body,
          unmuteScoped.body,
        ]),
    );
  const authenticatedAtprotoBlocks = await xrpcRequest(
    '/xrpc/app.bsky.graph.getBlocks?limit=10',
    { token: bobAtprotoSession.body.accessJwt },
  );
  const unauthenticatedAtprotoBlocks = await xrpcRequest(
    '/xrpc/app.bsky.graph.getBlocks?limit=10',
  );
  const bobAtprotoNotificationPreferencesBefore = await xrpcRequest(
    '/xrpc/app.bsky.notification.getPreferences',
    { token: bobAtprotoSession.body.accessJwt },
  );
  const bobAtprotoNotificationPreferencesUpdated = await xrpcRequest(
    '/xrpc/app.bsky.notification.putPreferencesV2',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: {
        follow: { include: 'follows', list: true, push: false },
        like: { include: 'all', list: false, push: false },
      },
    },
  );
  const bobAtprotoNotificationPreferencesAfter = await xrpcRequest(
    '/xrpc/app.bsky.notification.getPreferences',
    { token: bobAtprotoSession.body.accessJwt },
  );
  const invalidAtprotoNotificationPreferences = await xrpcRequest(
    '/xrpc/app.bsky.notification.putPreferencesV2',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: { follow: { include: 'everyone', list: true, push: true } },
    },
  );
  const socialNotificationPreferencesAfterAtprotoUpdate = await accountRequest(
    '/social/notifications/preferences',
    { cookie: bobCookie },
  );
  const legacyNotificationPriority = await xrpcRequest(
    '/xrpc/app.bsky.notification.putPreferences',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: { priority: false },
    },
  );
  const bobUnreadCountBeforeSeen = await xrpcRequest(
    '/xrpc/app.bsky.notification.getUnreadCount',
    { token: bobAtprotoSession.body.accessJwt },
  );
  const bobNotificationSeen = await xrpcRequest(
    '/xrpc/app.bsky.notification.updateSeen',
    {
      method: 'POST',
      token: bobAtprotoSession.body.accessJwt,
      payload: { seenAt: new Date().toISOString() },
    },
  );
  const bobUnreadCountAfterSeen = await xrpcRequest(
    '/xrpc/app.bsky.notification.getUnreadCount',
    { token: bobAtprotoSession.body.accessJwt },
  );
  if (
    bobNotificationPageTwo.response.status !== 200 ||
    bobNotificationPageTwo.body.nodes?.length !== 1 ||
    !followNotice ||
    bobNotificationPreferences.body.followsEnabled !== true ||
    savedNotificationPreferences.response.status !== 200 ||
    savedNotificationPreferences.body.followsEnabled !== false ||
    mobileFollow.response.status !== 200 ||
    mobileUnfollow.response.status !== 200 ||
    mutedFollow.response.status !== 200 ||
    bobUnreadNotifications.body.nodes?.length !== 2 ||
    bobHistoryNotifications.body.nodes?.length !== 0 ||
    invalidNotificationCursor.response.status !== 400 ||
    invalidNotificationFilter.response.status !== 400 ||
    bobAtprotoAppPassword.response.status !== 200 ||
    bobAtprotoSession.response.status !== 200 ||
    authenticatedAtprotoFollowers.response.status !== 200 ||
    !authenticatedAtprotoFollowers.body.followers?.some(
      (profile) => profile.handle === aliceAtprotoHandle,
    ) ||
    authenticatedAtprotoSuggestions.response.status !== 200 ||
    authenticatedAtprotoSuggestions.body.actors?.some(
      (profile) =>
        profile.did ===
        `did:web:api.baudeberries.com:users:${bobSession.account.id}`,
    ) ||
    !authenticatedAtprotoSuggestions.body.actors?.some(
      (profile) =>
        profile.did ===
        `did:web:api.baudeberries.com:users:${aliceSession.account.id}`,
    ) ||
    !authenticatedAtprotoSuggestions.response.headers
      .get('Cache-Control')
      ?.includes('no-store') ||
    muteAlice.response.status !== 200 ||
    authenticatedAtprotoMutes.response.status !== 200 ||
    !authenticatedAtprotoMutes.body.mutes?.some(
      (profile) => profile.handle === aliceAtprotoHandle,
    ) ||
    !authenticatedAtprotoMutes.response.headers
      .get('Cache-Control')
      ?.includes('no-store') ||
    unmuteAlice.response.status !== 200 ||
    authenticatedAtprotoBlocks.response.status !== 200 ||
    !Array.isArray(authenticatedAtprotoBlocks.body.blocks) ||
    unauthenticatedAtprotoBlocks.response.status !== 401 ||
    bobUnreadCountBeforeSeen.response.status !== 200 ||
    bobUnreadCountBeforeSeen.body.count < 1 ||
    bobNotificationSeen.response.status !== 200 ||
    bobUnreadCountAfterSeen.response.status !== 200 ||
    bobUnreadCountAfterSeen.body.count !== 0 ||
    bobAtprotoNotificationPreferencesBefore.response.status !== 200 ||
    bobAtprotoNotificationPreferencesBefore.body.preferences?.follow?.list !==
      false ||
    bobAtprotoNotificationPreferencesUpdated.response.status !== 200 ||
    bobAtprotoNotificationPreferencesAfter.body.preferences?.follow?.push !==
      false ||
    bobAtprotoNotificationPreferencesAfter.body.preferences?.follow?.include !==
      'follows' ||
    bobAtprotoNotificationPreferencesAfter.body.preferences?.like?.list !==
      false ||
    invalidAtprotoNotificationPreferences.response.status !== 400 ||
    socialNotificationPreferencesAfterAtprotoUpdate.body.followsEnabled !==
      true ||
    socialNotificationPreferencesAfterAtprotoUpdate.body.reactionsEnabled !==
      false ||
    legacyNotificationPriority.response.status !== 200
  ) {
    throw new Error(
      `Notification pagination, preferences, or AT Protocol seen state failed: ${JSON.stringify({ before: bobUnreadCountBeforeSeen.body, after: bobUnreadCountAfterSeen.body, seen: bobNotificationSeen.response.status, preferencesBefore: bobAtprotoNotificationPreferencesBefore.body, preferencesUpdateStatus: bobAtprotoNotificationPreferencesUpdated.response.status, preferencesAfter: bobAtprotoNotificationPreferencesAfter.body, invalidPreferences: invalidAtprotoNotificationPreferences.response.status, socialPreferences: socialNotificationPreferencesAfterAtprotoUpdate.body, legacyPriority: legacyNotificationPriority.response.status, authenticatedGraph: { status: authenticatedAtprotoFollowers.response.status, handles: authenticatedAtprotoFollowers.body.followers?.map((profile) => profile.handle) }, followNotifications: { first: bobNotifications.body.nodes?.length, second: bobNotificationPageTwo.body.nodes?.length, followNotice: Boolean(followNotice) } })}`,
    );
  }
  const markedNotifications = await Promise.all(
    [
      ...(bobNotifications.body.nodes ?? []),
      ...(bobNotificationPageTwo.body.nodes ?? []),
    ].map((notice) =>
      accountRequest(`/social/notifications/${notice.id}/read`, {
        method: 'PATCH',
        cookie: bobCookie,
        csrfToken: bobSession.csrfToken,
        payload: { read: true },
      }),
    ),
  );
  const readNotifications = await accountRequest(
    '/social/notifications?filter=unread',
    {
      cookie: bobCookie,
    },
  );
  const bobReadHistory = await accountRequest(
    '/social/notifications?filter=history',
    { cookie: bobCookie },
  );
  if (
    markedNotifications.some((result) => result.response.status !== 200) ||
    readNotifications.body.unreadCount !== 0 ||
    readNotifications.body.nodes?.length !== 0 ||
    !bobReadHistory.body.nodes?.some((notice) => notice.id === followNotice.id)
  ) {
    throw new Error('Notification read state did not update for Bob');
  }
  for (const [path, method, cookie, csrfToken, payload, status, code] of [
    [
      '/social/notifications/preferences',
      'PATCH',
      bobCookie,
      'invalid',
      {},
      403,
      'CSRF_INVALID',
    ],
    [
      '/social/notifications/preferences',
      'PATCH',
      bobCookie,
      bobSession.csrfToken,
      {},
      400,
      'INVALID_INPUT',
    ],
    [
      '/social/notifications/read-all',
      'POST',
      bobCookie,
      'invalid',
      undefined,
      403,
      'CSRF_INVALID',
    ],
    [
      '/social/notifications/read-all',
      'GET',
      bobCookie,
      undefined,
      undefined,
      405,
      'METHOD_NOT_ALLOWED',
    ],
    [
      '/social/notifications/invalid/read',
      'PATCH',
      bobCookie,
      bobSession.csrfToken,
      { read: true },
      404,
      'NOT_FOUND',
    ],
    [
      `/social/notifications/${followNotice.id}/read`,
      'PATCH',
      bobCookie,
      bobSession.csrfToken,
      {},
      400,
      'INVALID_INPUT',
    ],
    [
      `/social/notifications/${followNotice.id}/read`,
      'PATCH',
      aliceCookie,
      aliceSession.csrfToken,
      { read: true },
      404,
      'NOT_FOUND',
    ],
  ]) {
    const result = await accountRequest(path, {
      method,
      cookie,
      csrfToken,
      payload,
    });
    if (result.response.status !== status || result.body.code !== code)
      throw new Error(
        `Notification guard failed: ${path}: ${JSON.stringify(result.body)}`,
      );
  }
  const unreadAgain = await accountRequest(
    `/social/notifications/${followNotice.id}/read`,
    {
      method: 'PATCH',
      cookie: bobCookie,
      csrfToken: bobSession.csrfToken,
      payload: { read: false },
    },
  );
  const afterUnread = await accountRequest(
    '/social/notifications?filter=unread',
    { cookie: bobCookie },
  );
  const readAll = await accountRequest('/social/notifications/read-all', {
    method: 'POST',
    cookie: bobCookie,
    csrfToken: bobSession.csrfToken,
  });
  const afterReadAll = await accountRequest(
    '/social/notifications?filter=unread',
    { cookie: bobCookie },
  );
  if (
    unreadAgain.response.status !== 200 ||
    !afterUnread.body.nodes.some((n) => n.id === followNotice.id) ||
    readAll.response.status !== 200 ||
    afterReadAll.body.unreadCount !== 0
  )
    throw new Error('Notification read/unread transitions failed');
  const adminLogin = await jsonRequest('/__local/test-session', {
    account: 'admin',
  });
  const adminCookie = adminLogin.response.headers
    .get('set-cookie')
    ?.split(';', 1)[0];
  const adminSession = adminLogin.body;
  const federationPath = '/site/admin/federation/sync';
  const unauthorizedSync = await accountRequest(federationPath, {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: { did: 'did:plc:abcdefghijklmnopqrstuvwx' },
  });
  const unsafeSync = await accountRequest(federationPath, {
    method: 'POST',
    cookie: adminCookie,
    csrfToken: adminSession.csrfToken,
    payload: { did: 'did:web:127.0.0.1' },
  });
  const missingCsrfSync = await accountRequest(federationPath, {
    method: 'POST',
    cookie: adminCookie,
    payload: { did: 'did:web:example.com' },
  });
  if (
    unauthorizedSync.response.status !== 403 ||
    unsafeSync.response.status !== 400 ||
    missingCsrfSync.response.status !== 403
  )
    throw new Error('Federation sync authorization or DID validation failed');

  if (
    adminLogin.response.status !== 200 ||
    !adminSession.account?.roles?.includes('site_admin') ||
    !adminCookie
  ) {
    throw new Error('Local admin role was not loaded from the account record');
  }
  const ozoneReport = await xrpcRequest(
    '/xrpc/tools.ozone.report.getReport?' +
      new URLSearchParams({ id: String(report.body.id) }),
    { token: adminToken },
  );
  const ozoneOpen = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryReports?status=open&limit=100',
    { token: adminToken },
  );
  const ozoneDenied = await xrpcRequest(
    '/xrpc/tools.ozone.report.getReport?' +
      new URLSearchParams({ id: String(report.body.id) }),
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    ozoneReport.response.status !== 200 ||
    ozoneReport.body.reportedBy !== repoDid ||
    !Number.isInteger(ozoneReport.body.eventId) ||
    !ozoneOpen.body.reports?.some((r) => r.id === report.body.id) ||
    ozoneDenied.response.status !== 403
  )
    throw new Error(
      'Ozone report projection failed: ' +
        JSON.stringify([ozoneReport.body, ozoneOpen.body, ozoneDenied.body]),
    );
  const ozoneAssign = await xrpcRequest(
    '/xrpc/tools.ozone.report.assignModerator',
    {
      method: 'POST',
      token: adminToken,
      payload: { reportId: report.body.id, isPermanent: true },
    },
  );
  const ozoneAssignments = await xrpcRequest(
    '/xrpc/tools.ozone.report.getAssignments?' +
      new URLSearchParams({ reportIds: String(report.body.id) }),
    { token: adminToken },
  );
  const ozoneAssigned = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryReports?status=assigned',
    { token: adminToken },
  );
  const ozoneUnassign = await xrpcRequest(
    '/xrpc/tools.ozone.report.unassignModerator',
    {
      method: 'POST',
      token: adminToken,
      payload: { reportId: report.body.id },
    },
  );
  if (
    ozoneAssign.response.status !== 200 ||
    !ozoneAssignments.body.assignments?.some(
      (a) => a.reportId === report.body.id,
    ) ||
    !ozoneAssigned.body.reports?.some((r) => r.id === report.body.id) ||
    !ozoneUnassign.body.endAt
  )
    throw new Error(
      'Ozone assignment failed: ' +
        JSON.stringify([
          ozoneAssign.body,
          ozoneAssignments.body,
          ozoneAssigned.body,
          ozoneUnassign.body,
        ]),
    );
  const closeFixture = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: integrationToken,
      payload: reportInput,
    },
  );
  const ozoneClosed = await xrpcRequest(
    '/xrpc/tools.ozone.report.closeReports',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        subject: repoDid,
        reportId: closeFixture.body.id,
        reportTypes: ['never-matches'],
      },
    },
  );
  if (!ozoneClosed.body.reportIds?.includes(closeFixture.body.id))
    throw new Error(
      'Ozone closure failed: ' + JSON.stringify(ozoneClosed.body),
    );
  const createdOzoneQueue = await xrpcRequest(
    '/xrpc/tools.ozone.queue.createQueue',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        name: 'Spam de teste',
        reportTypes: [reportInput.reasonType],
        strictAccess: true,
      },
    },
  );
  const queueId = createdOzoneQueue.body.queue?.id;
  if (!queueId)
    throw new Error(
      'Ozone queue creation failed: ' + JSON.stringify(createdOzoneQueue.body),
    );
  const routedReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: integrationToken,
      payload: reportInput,
    },
  );
  const queuedReports = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryReports?' +
      new URLSearchParams({ status: 'queued', queueId: String(queueId) }),
    { token: adminToken },
  );
  const listedQueues = await xrpcRequest('/xrpc/tools.ozone.queue.listQueues', {
    token: adminToken,
  });
  const queueAssignment = await xrpcRequest(
    '/xrpc/tools.ozone.queue.assignModerator',
    {
      method: 'POST',
      token: adminToken,
      payload: { queueId, did: adminProtocolSession.body.did },
    },
  );
  const queueAssignments = await xrpcRequest(
    '/xrpc/tools.ozone.queue.getAssignments?' +
      new URLSearchParams({
        queueIds: String(queueId),
        dids: adminProtocolSession.body.did,
        limit: '1',
      }),
    { token: adminToken },
  );
  const deniedQueueAssignments = await xrpcRequest(
    '/xrpc/tools.ozone.queue.getAssignments',
    {
      token: memberCredentialSession.body.accessJwt,
    },
  );
  if (
    queueAssignment.response.status !== 200 ||
    !queueAssignments.body.assignments?.some(
      (a) => a.queue.id === queueId && a.did === adminProtocolSession.body.did,
    ) ||
    deniedQueueAssignments.response.status !== 403
  )
    throw new Error(
      'Ozone queue assignments failed: ' +
        JSON.stringify([
          queueAssignment.body,
          queueAssignments.body,
          deniedQueueAssignments.body,
        ]),
    );
  const unroute = await xrpcRequest('/xrpc/tools.ozone.report.reassignQueue', {
    method: 'POST',
    token: adminToken,
    payload: {
      reportId: routedReport.body.id,
      queueId: -1,
      comment: 'Revisão',
    },
  });
  const rerouted = await xrpcRequest('/xrpc/tools.ozone.queue.routeReports', {
    method: 'POST',
    token: adminToken,
    payload: {
      startReportId: routedReport.body.id,
      endReportId: routedReport.body.id,
    },
  });
  const invalidRoute = await xrpcRequest(
    '/xrpc/tools.ozone.queue.routeReports',
    {
      method: 'POST',
      token: adminToken,
      payload: { startReportId: 1, endReportId: 5001 },
    },
  );
  if (rerouted.body.assigned !== 1 || invalidRoute.body.error !== 'OutOfRange')
    throw new Error(
      'Ozone bulk routing failed: ' +
        JSON.stringify([rerouted.body, invalidRoute.body]),
    );
  const deletedQueue = await xrpcRequest(
    '/xrpc/tools.ozone.queue.deleteQueue',
    {
      method: 'POST',
      token: adminToken,
      payload: { queueId },
    },
  );
  if (
    !queuedReports.body.reports?.some(
      (r) => r.id === routedReport.body.id && r.queue?.id === queueId,
    ) ||
    !listedQueues.body.queues?.some((q) => q.id === queueId) ||
    unroute.body.report?.queue ||
    deletedQueue.body.deleted !== true
  )
    throw new Error(
      'Ozone queue routing failed: ' +
        JSON.stringify([
          queuedReports.body,
          listedQueues.body,
          unroute.body,
          deletedQueue.body,
        ]),
    );
  const ozoneSubject = {
    $type: 'com.atproto.admin.defs#repoRef',
    did: repoDid,
  };
  const ozoneEvent = {
    createdBy: adminProtocolSession.body.did,
    subject: ozoneSubject,
    event: {
      $type: 'tools.ozone.moderation.defs#modEventTag',
      add: ['integration'],
      remove: [],
    },
    externalId: 'integration-tag',
  };
  const emitted = await xrpcRequest('/xrpc/tools.ozone.moderation.emitEvent', {
    method: 'POST',
    token: adminToken,
    payload: ozoneEvent,
  });
  const duplicateEvent = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvent',
    { method: 'POST', token: adminToken, payload: ozoneEvent },
  );
  const eventView = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getEvent?' +
      new URLSearchParams({ id: String(emitted.body.id) }),
    { token: adminToken },
  );
  const eventList = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryEvents?' +
      new URLSearchParams({ subject: repoDid }),
    { token: adminToken },
  );
  const deniedEvent = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvent',
    {
      method: 'POST',
      token: memberCredentialSession.body.accessJwt,
      payload: ozoneEvent,
    },
  );
  const bulkEvents = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvents',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        createdBy: adminProtocolSession.body.did,
        subjects: [
          { subject: ozoneSubject },
          {
            subject: {
              $type: 'com.atproto.admin.defs#repoRef',
              did: 'did:plc:abcdefghijklmnopqrstuvwx',
            },
          },
        ],
        event: {
          $type: 'tools.ozone.moderation.defs#modEventTag',
          add: ['bulk-test'],
          remove: [],
        },
      },
    },
  );
  const targetReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: integrationToken,
      payload: reportInput,
    },
  );
  const acknowledged = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvent',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        createdBy: adminProtocolSession.body.did,
        subject: ozoneSubject,
        event: { $type: 'tools.ozone.moderation.defs#modEventAcknowledge' },
        reportAction: { ids: [targetReport.body.id] },
      },
    },
  );
  const targetView = await xrpcRequest(
    '/xrpc/tools.ozone.report.getReport?' +
      new URLSearchParams({ id: String(targetReport.body.id) }),
    { token: adminToken },
  );
  if (
    emitted.response.status !== 200 ||
    duplicateEvent.body.error !== 'DuplicateExternalId' ||
    eventView.body.id !== emitted.body.id ||
    !eventList.body.events?.some((e) => e.id === emitted.body.id) ||
    deniedEvent.response.status !== 403 ||
    bulkEvents.body.events?.length !== 1 ||
    bulkEvents.body.failedEvents?.length !== 1 ||
    acknowledged.response.status !== 200 ||
    targetView.body.status !== 'closed'
  )
    throw new Error(
      'Ozone moderation events failed: ' +
        JSON.stringify([
          emitted.body,
          duplicateEvent.body,
          eventView.body,
          bulkEvents.body,
          acknowledged.body,
          targetView.body,
        ]),
    );
  const activityCreated = await xrpcRequest(
    '/xrpc/tools.ozone.report.createActivity',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        reportId: targetReport.body.id,
        activity: { $type: 'tools.ozone.report.defs#noteActivity' },
        internalNote: 'Revisão interna',
      },
    },
  );
  const activityList = await xrpcRequest(
    '/xrpc/tools.ozone.report.listActivities?' +
      new URLSearchParams({ reportId: String(targetReport.body.id) }),
    { token: adminToken },
  );
  const latestReport = await xrpcRequest(
    '/xrpc/tools.ozone.report.getLatestReport',
    { token: adminToken },
  );
  if (
    !activityCreated.body.activity?.id ||
    !activityList.body.activities?.some(
      (a) => a.id === activityCreated.body.activity.id,
    ) ||
    !latestReport.body.report?.id
  )
    throw new Error(
      'Ozone report activity failed: ' +
        JSON.stringify([
          activityCreated.body,
          activityList.body,
          latestReport.body,
        ]),
    );
  const activityQuery = new URLSearchParams({
    sortDirection: 'asc',
    limit: '1',
    createdAfter: '2000-01-01T00:00:00.000Z',
    createdBefore: '2100-01-01T00:00:00.000Z',
  });
  const activityPage = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryActivities?' + activityQuery,
    { token: adminToken },
  );
  if (!activityPage.body.activities?.length || !activityPage.body.cursor)
    throw new Error(
      'Activity query failed: ' + JSON.stringify(activityPage.body),
    );
  activityQuery.set('cursor', activityPage.body.cursor);
  const activityNext = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryActivities?' + activityQuery,
    { token: adminToken },
  );
  if (
    !activityNext.body.activities?.length ||
    activityNext.body.activities[0].id === activityPage.body.activities[0].id
  )
    throw new Error(
      'Activity query pagination failed: ' + JSON.stringify(activityNext.body),
    );
  const spaceCall = (method, payload, token = adminToken) =>
    xrpcRequest('/xrpc/com.atproto.space.' + method, {
      method: 'POST',
      token,
      payload,
    });
  const spaceCreated = await spaceCall('createSpace', {
    spaceType: 'com.example.group',
    skey: 'test',
    policy: {
      $type: 'com.atproto.memberspace.policy',
      publishPolicy: true,
      publishMembers: true,
    },
  });
  const spaceUri = spaceCreated.body.space;
  const delegation = await xrpcRequest(
    '/xrpc/com.atproto.space.getDelegationToken?' +
      new URLSearchParams({ space: spaceUri }),
    { token: memberCredentialSession.body.accessJwt },
  );
  const delegationParts = delegation.body.token?.split('.');
  const delegationHeader =
    delegationParts && JSON.parse(Buffer.from(delegationParts[0], 'base64url'));
  const delegationClaims =
    delegationParts && JSON.parse(Buffer.from(delegationParts[1], 'base64url'));
  if (
    delegationHeader?.typ !== 'atproto-space-delegation+jwt' ||
    delegationClaims?.sub !== spaceUri ||
    delegationClaims?.iss !== memberCredentialSession.body.did ||
    delegationClaims?.aud !== adminProtocolSession.body.did + '#atproto_pds' ||
    delegationClaims?.exp - delegationClaims?.iat !== 60
  )
    throw new Error(
      'Space delegation failed: ' + JSON.stringify(delegationClaims),
    );
  const spaceRead = await xrpcRequest(
    '/xrpc/com.atproto.space.getSpace?' +
      new URLSearchParams({ space: spaceUri }),
    { token: adminToken },
  );
  const unauthorizedSpace = await xrpcRequest(
    '/xrpc/com.atproto.space.getSpace?' +
      new URLSearchParams({ space: spaceUri }),
    { token: memberCredentialSession.body.accessJwt },
  );
  const memberAdded = await xrpcRequest(
    '/xrpc/com.atproto.memberspace.putMembers',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        space: spaceUri,
        members: [
          { did: memberCredentialSession.body.did, read: true, write: true },
        ],
      },
    },
  );
  const syncRequest = (payload) =>
    xrpcRequest('/xrpc/com.atproto.space.authorizeSpaceSync', {
      method: 'POST',
      payload,
    });
  const syncKey = 'did:key:zDnaepsL7AXenJkVYdkh5KuKsSU7Ykh7kyXaLLU7auN9FWSiZ';
  const syncDenied = await syncRequest({
    space: spaceUri,
    credentialKey: syncKey,
  });
  const syncAllowed = await syncRequest({
    space: spaceUri,
    credentialKey: syncKey,
    delegationToken: delegation.body.token,
  });
  const syncReplay = await syncRequest({
    space: spaceUri,
    credentialKey: syncKey,
    delegationToken: delegation.body.token,
  });
  // Reject malformed and replayed credentials before issuing a space token.
  for (const [extra, expected] of [
    [{ clientAttestation: 123 }, 'InvalidClientAttestation'],
    [{ clientAttestation: 'x'.repeat(8193) }, 'InvalidClientAttestation'],
    [{ clientAttestation: 'not.a.jwt' }, 'InvalidClientAttestation'],
    [{ delegationToken: 123 }, 'InvalidDelegationToken'],
    [{ delegationToken: 'not.a.jwt' }, 'InvalidDelegationToken'],
    [
      {
        delegationToken:
          delegation.body.token.split('.').slice(0, 2).join('.') + '.invalid',
      },
      'InvalidDelegationToken',
    ],
  ]) {
    const denied = await syncRequest({
      space: spaceUri,
      credentialKey: syncKey,
      ...extra,
    });
    if (denied.response.status !== 400 || denied.body.error !== expected)
      throw new Error(
        'Space credential guard failed: ' + JSON.stringify(denied.body),
      );
  }
  const syncRoute = '/xrpc/com.atproto.space.authorizeSpaceSync';
  const syncMethod = await xrpcRequest(syncRoute);
  if (syncMethod.response.status !== 405)
    throw new Error('Space sync method guard failed');
  for (const [body, expectedStatus] of [
    ['{', 400],
    ['x'.repeat(16385), 413],
  ]) {
    const response = await fetch(baseUrl + syncRoute, {
      method: 'POST',
      headers: { Origin: 'http://localhost:5173' },
      body,
    });
    if (response.status !== expectedStatus)
      throw new Error('Space sync size guard failed');
  }
  const syncParts = syncAllowed.body.credential?.split('.');
  const syncClaims =
    syncParts && JSON.parse(Buffer.from(syncParts[1], 'base64url'));
  if (
    syncDenied.body.error !== 'SpaceNotFound' ||
    syncClaims?.cnf?.kid !== syncKey ||
    syncClaims?.sub !== spaceUri ||
    syncClaims?.iss !== adminProtocolSession.body.did ||
    syncReplay.body.error !== 'InvalidDelegationToken'
  )
    throw new Error(
      'Space sync authorization failed: ' +
        JSON.stringify([syncDenied.body, syncAllowed.body, syncReplay.body]),
    );
  const publishedSpacePolicy = await xrpcRequest(
    '/xrpc/com.atproto.space.getRecord?' +
      new URLSearchParams({
        space: spaceUri,
        repo: adminProtocolSession.body.did,
        collection: 'com.atproto.space.policy',
        rkey: 'self',
      }),
    { token: adminToken },
  );
  const publishedSpaceMember = await xrpcRequest(
    '/xrpc/com.atproto.space.getRecord?' +
      new URLSearchParams({
        space: spaceUri,
        repo: adminProtocolSession.body.did,
        collection: 'com.atproto.memberspace.member',
        rkey: memberCredentialSession.body.did,
      }),
    { token: adminToken },
  );
  if (
    publishedSpacePolicy.body.value?.policy?.publishMembers !== true ||
    publishedSpaceMember.body.value?.write !== true
  )
    throw new Error(
      'Space publication failed: ' +
        JSON.stringify([publishedSpacePolicy.body, publishedSpaceMember.body]),
    );
  const metaExport = await fetch(
    baseUrl +
      '/xrpc/com.atproto.space.exportSpaceMeta?' +
      new URLSearchParams({ space: spaceUri }),
    { headers: { Authorization: 'Bearer ' + adminToken } },
  );
  const metaBytes = Buffer.from(await metaExport.arrayBuffer());
  const metaDenied = await fetch(
    baseUrl + '/xrpc/com.atproto.space.importSpaceMeta',
    {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
        'Content-Type': 'application/vnd.dasl.star',
      },
      body: metaBytes,
    },
  );
  const metaDuplicate = await fetch(
    baseUrl + '/xrpc/com.atproto.space.importSpaceMeta',
    {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + adminToken,
        'Content-Type': 'application/vnd.dasl.star',
      },
      body: metaBytes,
    },
  );
  if (
    metaExport.status !== 200 ||
    !metaBytes.subarray(0, 4).equals(Buffer.from([0x2a, 0x6c, 1, 0])) ||
    metaDenied.status !== 403 ||
    (await metaDuplicate.json()).error !== 'SpaceAlreadyExists'
  )
    throw new Error('Space metadata export/import authorization failed');
  // A metadata archive can restore a new space owned by the same account.
  const restoredSpaceUri = spaceUri.replace(/\/test$/, '/best');
  if (
    restoredSpaceUri === spaceUri ||
    !metaBytes.includes(Buffer.from(spaceUri))
  )
    throw new Error('Space metadata fixture does not contain the expected URI');
  const restoredMeta = Buffer.from(metaBytes);
  restoredMeta.write(
    restoredSpaceUri,
    restoredMeta.indexOf(Buffer.from(spaceUri)),
    'utf8',
  );
  const importMeta = (body) =>
    fetch(baseUrl + '/xrpc/com.atproto.space.importSpaceMeta', {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + adminToken,
        'Content-Type': 'application/vnd.dasl.star',
      },
      body,
    });
  for (const body of [
    Buffer.alloc(0),
    Buffer.from('invalid STAR'),
    Buffer.concat([metaBytes, Buffer.from([0])]),
  ]) {
    const invalid = await importMeta(body);
    if (
      invalid.status !== 400 ||
      (await invalid.json()).error !== 'InvalidSpaceMeta'
    )
      throw new Error('Malformed space metadata accepted');
  }
  const restoredMetaResponse = await importMeta(restoredMeta);
  if (restoredMetaResponse.status !== 200)
    throw new Error(
      'Space metadata restore failed: ' + (await restoredMetaResponse.text()),
    );
  const restoredMetaDuplicate = await importMeta(restoredMeta);
  if ((await restoredMetaDuplicate.json()).error !== 'SpaceAlreadyExists')
    throw new Error('Space metadata duplicate was accepted');
  const restoredMembers = await xrpcRequest(
    '/xrpc/com.atproto.memberspace.listMembers?' +
      new URLSearchParams({ space: restoredSpaceUri }),
    { token: adminToken },
  );
  if (
    restoredMembers.response.status !== 200 ||
    !JSON.stringify(restoredMembers.body).includes(
      memberCredentialSession.body.did,
    )
  )
    throw new Error(
      'Restored space members missing: ' + JSON.stringify(restoredMembers.body),
    );
  const malformedMeta = Buffer.from(metaBytes);
  malformedMeta[0] ^= 1;
  const malformedMetaResponse = await importMeta(malformedMeta);
  if (
    malformedMetaResponse.status !== 400 ||
    (await malformedMetaResponse.json()).error !== 'InvalidSpaceMeta'
  )
    throw new Error('Malformed space metadata accepted');

  const members = await xrpcRequest(
    '/xrpc/com.atproto.memberspace.listMembers?' +
      new URLSearchParams({ space: spaceUri }),
    { token: adminToken },
  );
  const spaceRecordInput = {
    space: spaceUri,
    repo: memberCredentialSession.body.did,
    collection: 'com.example.note',
    rkey: 'first',
    record: { $type: 'com.example.note', text: 'private' },
  };
  const recordCreated = await spaceCall(
    'createRecord',
    spaceRecordInput,
    memberCredentialSession.body.accessJwt,
  );
  const memberSpaces = await xrpcRequest('/xrpc/com.atproto.space.listSpaces', {
    token: memberCredentialSession.body.accessJwt,
  });
  const duplicateSpaceRecord = await spaceCall(
    'createRecord',
    spaceRecordInput,
    memberCredentialSession.body.accessJwt,
  );
  const spaceRecordQuery = new URLSearchParams({
    space: spaceUri,
    repo: spaceRecordInput.repo,
    collection: spaceRecordInput.collection,
    rkey: spaceRecordInput.rkey,
  });
  const recordRead = await xrpcRequest(
    '/xrpc/com.atproto.space.getRecord?' + spaceRecordQuery,
    { token: memberCredentialSession.body.accessJwt },
  );
  {
    const proofKey = createECDH('prime256v1');
    const privateScalar = Buffer.alloc(32);
    privateScalar[31] = 1;
    proofKey.setPrivateKey(privateScalar);
    const point = proofKey.getPublicKey();
    const proofSigner = createPrivateKey({
      format: 'jwk',
      key: {
        kty: 'EC',
        crv: 'P-256',
        d: privateScalar.toString('base64url'),
        x: point.subarray(1, 33).toString('base64url'),
        y: point.subarray(33).toString('base64url'),
      },
    });
    const authorization =
      'Atproto-Space-Credential ' + syncAllowed.body.credential;
    const audience = spaceRecordInput.repo;
    const signatureParams =
      '("authorization" "atproto-space-audience");tag="atproto-space-credential"';
    const signatureBase = `"authorization": ${authorization}\n"atproto-space-audience": ${audience}\n"@signature-params": ${signatureParams}`;
    const proof = sign('sha256', Buffer.from(signatureBase), {
      key: proofSigner,
      dsaEncoding: 'ieee-p1363',
    }).toString('base64');
    const proofHeaders = {
      Authorization: authorization,
      'Atproto-Space-Audience': audience,
      'Signature-Input': 'sig=' + signatureParams,
      Signature: 'sig=:' + proof + ':',
      'Accept-Signature': `mac=("atproto-space-record";sf);keyid="${syncKey}";tag="atproto-space-record"`,
    };
    const credentialReadUrl =
      baseUrl + '/xrpc/com.atproto.space.getRecord?' + spaceRecordQuery;
    const credentialRead = await fetch(credentialReadUrl, {
      headers: proofHeaders,
    });
    const credentialBody = await credentialRead.json();
    const badProof = await fetch(credentialReadUrl, {
      headers: { ...proofHeaders, Signature: 'sig=:AAAA:' },
    });
    if (
      credentialRead.status !== 200 ||
      credentialBody.cid !== recordCreated.body.cid ||
      !credentialRead.headers.get('Signature') ||
      !credentialRead.headers.get('Atproto-Space-Record') ||
      badProof.status !== 401
    )
      throw new Error(
        'Credential read failed: ' +
          JSON.stringify([credentialBody, badProof.status]),
      );
    {
      const commitHeaders = {
        ...proofHeaders,
        'Accept-Signature': `mac=("atproto-space-commit";sf);keyid="${syncKey}";tag="atproto-space-commit"`,
      };
      const commitResponse = await fetch(
        baseUrl +
          '/xrpc/com.atproto.space.getLatestCommit?' +
          new URLSearchParams({ space: spaceUri, repo: spaceRecordInput.repo }),
        { headers: commitHeaders },
      );
      const commitBody = await commitResponse.json();
      if (
        commitResponse.status !== 200 ||
        commitBody.commit?.repo !== spaceRecordInput.repo ||
        commitBody.commit?.space !== spaceUri ||
        Buffer.from(commitBody.commit?.data?.$bytes ?? '', 'base64').length !==
          32 ||
        !commitResponse.headers.get('Atproto-Space-Commit') ||
        !commitResponse.headers.get('Signature')
      )
        throw new Error('Space commit failed: ' + JSON.stringify(commitBody));
    }
    const writerAudience = adminProtocolSession.body.did;
    const writerBase = `"authorization": ${authorization}\n"atproto-space-audience": ${writerAudience}\n"@signature-params": ${signatureParams}`;
    const writerProof = sign('sha256', Buffer.from(writerBase), {
      key: proofSigner,
      dsaEncoding: 'ieee-p1363',
    }).toString('base64');
    const writerHeaders = {
      ...proofHeaders,
      'Atproto-Space-Audience': writerAudience,
      Signature: 'sig=:' + writerProof + ':',
    };
    const writersUrl =
      baseUrl +
      '/xrpc/com.atproto.space.listWriters?' +
      new URLSearchParams({ space: spaceUri });
    const writersBefore = await (
      await fetch(writersUrl, { headers: writerHeaders })
    ).json();
    const removedWriter = await xrpcRequest(
      '/xrpc/com.atproto.space.removeWriter',
      {
        method: 'POST',
        token: adminToken,
        payload: { space: spaceUri, repo: spaceRecordInput.repo },
      },
    );
    const writersAfter = await (
      await fetch(writersUrl, { headers: writerHeaders })
    ).json();
    if (
      !writersBefore.repos?.some(
        (r) =>
          r.repo === spaceRecordInput.repo && r.$type.endsWith('#repoWrite'),
      ) ||
      removedWriter.response.status !== 200 ||
      !writersAfter.repos?.some(
        (r) =>
          r.repo === spaceRecordInput.repo && r.$type.endsWith('#repoRemoved'),
      )
    )
      throw new Error(
        'Writer set failed: ' +
          JSON.stringify([writersBefore, removedWriter.body, writersAfter]),
      );
  }
  const recordUpdated = await spaceCall(
    'putRecord',
    {
      ...spaceRecordInput,
      record: { ...spaceRecordInput.record, text: 'updated' },
    },
    memberCredentialSession.body.accessJwt,
  );
  const recordList = await xrpcRequest(
    '/xrpc/com.atproto.space.listRecords?' +
      new URLSearchParams({ space: spaceUri, repo: spaceRecordInput.repo }),
    { token: memberCredentialSession.body.accessJwt },
  );
  const recordDeleted = await spaceCall(
    'deleteRecord',
    spaceRecordInput,
    memberCredentialSession.body.accessJwt,
  );
  if (
    !recordCreated.body.cid ||
    duplicateSpaceRecord.body.error !== 'RecordAlreadyExists' ||
    recordRead.body.value?.text !== 'private' ||
    recordUpdated.body.cid === recordCreated.body.cid ||
    recordList.body.records?.length !== 1 ||
    recordDeleted.response.status !== 200
  )
    throw new Error(
      'Space records failed: ' +
        JSON.stringify([
          recordCreated.body,
          duplicateSpaceRecord.body,
          recordRead.body,
          recordUpdated.body,
          recordList.body,
          recordDeleted.body,
        ]),
    );
  const spaceTestBatchWrites = await spaceCall(
    'applyWrites',
    {
      space: spaceUri,
      repo: spaceRecordInput.repo,
      writes: [
        {
          $type: 'com.atproto.space.applyWrites#create',
          collection: 'com.example.note',
          rkey: 'batch-a',
          value: spaceRecordInput.record,
        },
        {
          $type: 'com.atproto.space.applyWrites#create',
          collection: 'com.example.note',
          rkey: 'batch-b',
          value: spaceRecordInput.record,
        },
      ],
    },
    memberCredentialSession.body.accessJwt,
  );
  const spaceTestFailedBatch = await spaceCall(
    'applyWrites',
    {
      space: spaceUri,
      repo: spaceRecordInput.repo,
      writes: [
        {
          $type: 'com.atproto.space.applyWrites#create',
          collection: 'com.example.note',
          rkey: 'batch-c',
          value: spaceRecordInput.record,
        },
        {
          $type: 'com.atproto.space.applyWrites#update',
          collection: 'com.example.note',
          rkey: 'missing',
          value: spaceRecordInput.record,
        },
      ],
    },
    memberCredentialSession.body.accessJwt,
  );
  const spaceTestBeforeClear = await xrpcRequest(
    '/xrpc/com.atproto.space.listRecords?' +
      new URLSearchParams({ space: spaceUri, repo: spaceRecordInput.repo }),
    { token: memberCredentialSession.body.accessJwt },
  );
  const opsQuery = new URLSearchParams({
    space: spaceUri,
    repo: spaceRecordInput.repo,
    limit: '1',
  });
  const opsPage = await xrpcRequest(
    '/xrpc/com.atproto.space.listRepoOps?' + opsQuery,
    { token: memberCredentialSession.body.accessJwt },
  );
  for (const [parameter, value, error] of [
    ['limit', '0', 'InvalidRequest'],
    ['limit', '1001', 'InvalidRequest'],
    ['since', 'invalid', 'InvalidRequest'],
    ['cursor', 'invalid', 'InvalidCursor'],
    ['cursor', '3jzfcijpj2z2a/-1', 'InvalidCursor'],
  ]) {
    const invalid = new URLSearchParams(opsQuery);
    invalid.set(parameter, value);
    const result = await xrpcRequest(
      '/xrpc/com.atproto.space.listRepoOps?' + invalid,
      {
        token: memberCredentialSession.body.accessJwt,
      },
    );
    if (result.response.status !== 400 || result.body.error !== error)
      throw new Error(
        `Space operation pagination accepted ${parameter}=${value}`,
      );
  }
  if (!opsPage.body.ops?.length || !opsPage.body.cursor || !opsPage.body.commit)
    throw new Error(
      'Space operations page failed: ' + JSON.stringify(opsPage.body),
    );
  opsQuery.set('cursor', opsPage.body.cursor);
  const opsNext = await xrpcRequest(
    '/xrpc/com.atproto.space.listRepoOps?' + opsQuery,
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    !opsNext.body.ops?.length ||
    JSON.stringify(opsNext.body.ops[0]) === JSON.stringify(opsPage.body.ops[0])
  )
    throw new Error(
      'Space operations pagination failed: ' + JSON.stringify(opsNext.body),
    );
  const repoExport = await fetch(
    baseUrl +
      '/xrpc/com.atproto.space.getRepo?' +
      new URLSearchParams({ space: spaceUri, repo: spaceRecordInput.repo }),
    {
      headers: {
        Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
      },
    },
  );
  const repoBytes = Buffer.from(await repoExport.arrayBuffer());
  const repoImport = await fetch(
    baseUrl + '/xrpc/com.atproto.space.importRepo',
    {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
        'Content-Type': 'application/vnd.dasl.star',
      },
      body: repoBytes,
    },
  );
  const importSpaceRepo = (body) =>
    fetch(baseUrl + '/xrpc/com.atproto.space.importRepo', {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
        'Content-Type': 'application/vnd.dasl.star',
      },
      body,
    });
  const wrongRepo = Buffer.from(repoBytes);
  const spaceRepoDid = memberCredentialSession.body.did;
  const repoDidOffset = wrongRepo.indexOf(Buffer.from(spaceRepoDid));
  if (repoDidOffset < 0)
    throw new Error('Space archive does not contain its repository DID');
  wrongRepo[repoDidOffset + Buffer.byteLength(spaceRepoDid) - 1] ^= 1;
  const wrongRepoResponse = await importSpaceRepo(wrongRepo);
  if (
    wrongRepoResponse.status !== 400 ||
    (await wrongRepoResponse.json()).error !== 'RepoMismatch'
  )
    throw new Error('Space archive accepted another repository');
  const changedRecord = Buffer.from(repoBytes);
  const recordKey = Buffer.from('com.example.note');
  const recordOffset = changedRecord.indexOf(recordKey);
  if (recordOffset < 0) throw new Error('Space archive has no expected record');
  {
    changedRecord[recordOffset + recordKey.length - 2] ^= 1;
    const changedResponse = await importSpaceRepo(changedRecord);
    if (
      changedResponse.status !== 400 ||
      (await changedResponse.json()).error !== 'InvalidRepoFile'
    )
      throw new Error('Space archive accepted a modified record');
  }
  const trailingRepo = await importSpaceRepo(
    Buffer.concat([repoBytes, Buffer.from([0])]),
  );
  if (
    trailingRepo.status !== 400 ||
    (await trailingRepo.json()).error !== 'InvalidRepoFile'
  )
    throw new Error('Space archive accepted trailing bytes');
  const corruptRepo = Buffer.from(repoBytes);
  corruptRepo[0] ^= 1;
  const invalidRepo = await fetch(
    baseUrl + '/xrpc/com.atproto.space.importRepo',
    {
      method: 'POST',
      headers: {
        Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
        'Content-Type': 'application/vnd.dasl.star',
      },
      body: corruptRepo,
    },
  );
  if (
    repoExport.status !== 200 ||
    !repoBytes.subarray(0, 4).equals(Buffer.from([0x2a, 0x6c, 1, 0])) ||
    repoImport.status !== 200 ||
    invalidRepo.status !== 400
  )
    throw new Error(
      'Space repo archive failed: ' +
        JSON.stringify([
          repoExport.status,
          repoImport.status,
          invalidRepo.status,
        ]),
    );
  {
    const privateImage = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/aX8AAAAASUVORK5CYII=',
      'base64',
    );
    const privateUpload = await fetch(
      baseUrl + '/xrpc/com.atproto.repo.uploadBlob',
      {
        method: 'POST',
        headers: {
          Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
          'Content-Type': 'image/png',
        },
        body: privateImage,
      },
    );
    const privateBlob = (await privateUpload.json()).blob;
    const privateRecord = await spaceCall(
      'createRecord',
      {
        ...spaceRecordInput,
        rkey: 'private-blob',
        record: { $type: 'com.example.note', image: privateBlob },
      },
      memberCredentialSession.body.accessJwt,
    );
    const privateQuery = new URLSearchParams({
      space: spaceUri,
      repo: spaceRecordInput.repo,
      cid: privateBlob.ref.$link,
    });
    const privateRead = await fetch(
      baseUrl + '/xrpc/com.atproto.space.getBlob?' + privateQuery,
      {
        headers: {
          Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
        },
      },
    );
    const privateDenied = await fetch(
      baseUrl + '/xrpc/com.atproto.space.getBlob?' + privateQuery,
      { headers: { Authorization: 'Bearer ' + adminToken } },
    );
    const invalidCidQuery = new URLSearchParams(privateQuery);
    invalidCidQuery.set('cid', 'invalid-cid');
    const invalidCid = await fetch(
      baseUrl + '/xrpc/com.atproto.space.getBlob?' + invalidCidQuery,
      {
        headers: {
          Authorization: 'Bearer ' + memberCredentialSession.body.accessJwt,
        },
      },
    );
    const blobListQuery = new URLSearchParams({
      space: spaceUri,
      repo: spaceRecordInput.repo,
      limit: '1',
    });
    const blobList = await xrpcRequest(
      '/xrpc/com.atproto.space.listBlobs?' + blobListQuery,
      {
        token: memberCredentialSession.body.accessJwt,
      },
    );
    blobListQuery.set('limit', '0');
    const invalidBlobList = await xrpcRequest(
      '/xrpc/com.atproto.space.listBlobs?' + blobListQuery,
      {
        token: memberCredentialSession.body.accessJwt,
      },
    );
    if (
      invalidCid.status !== 400 ||
      (await invalidCid.json()).error !== 'InvalidRequest' ||
      !blobList.body.cids?.includes(privateBlob.ref.$link) ||
      invalidBlobList.response.status !== 400
    )
      throw new Error('Space blob validation or listing failed');
    if (
      privateRecord.response.status !== 200 ||
      privateRead.status !== 200 ||
      !Buffer.from(await privateRead.arrayBuffer()).equals(privateImage) ||
      privateDenied.status !== 403
    )
      throw new Error(
        'Private space blob failed: ' +
          JSON.stringify([
            privateRecord.body,
            privateRead.status,
            privateDenied.status,
          ]),
      );
    await spaceCall(
      'deleteRecord',
      { ...spaceRecordInput, rkey: 'private-blob' },
      memberCredentialSession.body.accessJwt,
    );
  }
  const spaceTestCleared = await spaceCall(
    'clearRecords',
    { space: spaceUri, repo: spaceRecordInput.repo },
    memberCredentialSession.body.accessJwt,
  );
  const spaceTestAfterClear = await xrpcRequest(
    '/xrpc/com.atproto.space.listRecords?' +
      new URLSearchParams({ space: spaceUri, repo: spaceRecordInput.repo }),
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    spaceTestBatchWrites.body.results?.length !== 2 ||
    spaceTestFailedBatch.body.error !== 'RecordNotFound' ||
    spaceTestBeforeClear.body.records?.length !== 2 ||
    spaceTestCleared.response.status !== 200 ||
    spaceTestAfterClear.body.records?.length !== 0
  )
    throw new Error(
      'Space batch failed: ' +
        JSON.stringify([
          spaceTestBatchWrites.body,
          spaceTestFailedBatch.body,
          spaceTestBeforeClear.body,
          spaceTestCleared.body,
          spaceTestAfterClear.body,
        ]),
    );
  const switched = await spaceCall('updateSpace', {
    space: spaceUri,
    policy: { $type: 'com.atproto.personalspace.policy' },
  });
  const mismatch = await xrpcRequest(
    '/xrpc/com.atproto.memberspace.listMembers?' +
      new URLSearchParams({ space: spaceUri }),
    { token: adminToken },
  );
  const spaceDeleted = await spaceCall('deleteSpace', { space: spaceUri });
  if (
    !spaceUri?.startsWith('at:space/') ||
    spaceRead.body.policy?.$type !== 'com.atproto.memberspace.policy' ||
    unauthorizedSpace.response.status !== 403 ||
    memberAdded.response.status !== 200 ||
    members.body.members?.length !== 1 ||
    !memberSpaces.body.spaces?.some((s) => s.space === spaceUri) ||
    switched.response.status !== 200 ||
    mismatch.body.error !== 'PolicyMismatch' ||
    spaceDeleted.response.status !== 200
  )
    throw new Error(
      'Space policy management failed: ' +
        JSON.stringify([
          spaceCreated.body,
          spaceRead.body,
          members.body,
          memberSpaces.body,
          mismatch.body,
          spaceDeleted.body,
        ]),
    );
  const liveStats = await xrpcRequest('/xrpc/tools.ozone.report.getLiveStats', {
    token: adminToken,
  });
  const privateStats = await xrpcRequest(
    '/xrpc/tools.ozone.report.getLiveStats?' +
      new URLSearchParams({ moderatorDid: adminProtocolSession.body.did }),
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    !(liveStats.body.stats?.inboundCount > 0) ||
    !(liveStats.body.stats?.closedCount > 0) ||
    privateStats.response.status !== 403
  )
    throw new Error(
      'Ozone live stats failed: ' +
        JSON.stringify([liveStats.body, privateStats.body]),
    );
  const historyQuery = new URLSearchParams({ limit: '1' });
  const history = await xrpcRequest(
    '/xrpc/tools.ozone.report.getHistoricalStats?' + historyQuery,
    { token: adminToken },
  );
  if (
    !(history.body.stats?.[0]?.inboundCount > 0) ||
    !history.body.stats[0].date
  )
    throw new Error(
      'Ozone historical stats failed: ' + JSON.stringify(history.body),
    );
  const restrictedHistory = await xrpcRequest(
    '/xrpc/tools.ozone.report.getHistoricalStats?' +
      new URLSearchParams({ moderatorDid: adminProtocolSession.body.did }),
    { token: memberCredentialSession.body.accessJwt },
  );
  if (restrictedHistory.response.status !== 403)
    throw new Error('Ozone historical stats authorization failed');
  for (const [method, query, expected] of [
    ['getLiveStats', 'queueId=0', 400],
    ['getLiveStats', 'queueId=2147483647', 400],
    ['getHistoricalStats', 'limit=0', 400],
    ['getHistoricalStats', 'limit=101', 400],
    ['getHistoricalStats', 'cursor=invalid', 400],
    ['getHistoricalStats', 'startDate=invalid', 400],
    ['getStatGroupDetails', 'startDate=invalid', 400],
    ['getStatGroupDetails', 'startDate=1900-01-01&endDate=2026-01-01', 400],
  ]) {
    const result = await xrpcRequest(
      `/xrpc/tools.ozone.report.${method}?${query}`,
      {
        token: adminToken,
      },
    );
    if (result.response.status !== expected)
      throw new Error(
        `Unexpected ${method} response for ${query}: ${result.response.status}`,
      );
  }
  const today = new Date().toISOString().slice(0, 10);
  const statsRefresh = await xrpcRequest(
    '/xrpc/tools.ozone.report.refreshStats',
    {
      method: 'POST',
      token: adminToken,
      payload: { startDate: today, endDate: today },
    },
  );
  if (statsRefresh.response.status !== 200)
    throw new Error(
      'Stats refresh failed: ' + JSON.stringify(statsRefresh.body),
    );
  const details = await xrpcRequest(
    '/xrpc/tools.ozone.report.getStatGroupDetails',
    { token: adminToken },
  );
  const deniedDetails = await xrpcRequest(
    '/xrpc/tools.ozone.report.getStatGroupDetails?' +
      new URLSearchParams({ moderatorDid: adminProtocolSession.body.did }),
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    !(details.body.reportTypeBreakdown?.totalCount > 0) ||
    deniedDetails.response.status !== 403
  )
    throw new Error(
      'Stats breakdown failed: ' +
        JSON.stringify([details.body, deniedDetails.body]),
    );
  const moderatorQuery = new URLSearchParams({
    moderator: adminProtocolSession.body.did,
    createdAfter: '2000-01-01T00:00:00.000Z',
    createdBefore: '2100-01-01T00:00:00.000Z',
    limit: '1',
  });
  const moderatorPage = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryModeratorActivity?' + moderatorQuery,
    { token: adminToken },
  );
  if (!moderatorPage.body.rows?.length || !moderatorPage.body.cursor)
    throw new Error(
      'Moderator activity failed: ' + JSON.stringify(moderatorPage.body),
    );
  moderatorQuery.set('cursor', moderatorPage.body.cursor);
  const moderatorNext = await xrpcRequest(
    '/xrpc/tools.ozone.report.queryModeratorActivity?' + moderatorQuery,
    { token: adminToken },
  );
  if (
    !moderatorNext.body.rows?.length ||
    (moderatorNext.body.rows[0].source === moderatorPage.body.rows[0].source &&
      moderatorNext.body.rows[0].id === moderatorPage.body.rows[0].id)
  )
    throw new Error(
      'Moderator activity pagination failed: ' +
        JSON.stringify(moderatorNext.body),
    );
  const inboxCall = (method, token = integrationToken) =>
    xrpcRequest('/xrpc/tools.ozone.inbox.' + method, { token });
  const inboxLabel = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvent',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        createdBy: adminProtocolSession.body.did,
        subject: ozoneSubject,
        event: {
          $type: 'tools.ozone.moderation.defs#modEventLabel',
          createLabelVals: ['inbox-test'],
          negateLabelVals: [],
        },
      },
    },
  );
  const inboxSubjects = await inboxCall('listActionedSubjects?limit=1');
  const inboxSubject = await inboxCall(
    'getActionedSubject?' + new URLSearchParams({ subject: repoDid }),
  );
  const inboxStanding = await inboxCall('getAccountStatus');
  const inboxSubjectNotOwned = await inboxCall(
    'getActionedSubject?' + new URLSearchParams({ subject: repoDid }),
    memberCredentialSession.body.accessJwt,
  );
  if (
    inboxLabel.response.status !== 200 ||
    inboxSubjects.body.subjects?.[0]?.subject?.did !== repoDid ||
    inboxSubject.body.actions?.[0]?.type !== 'labelApplied' ||
    inboxStanding.body.standing !== 'good' ||
    inboxSubjectNotOwned.body.error !== 'NotFound'
  )
    throw new Error(
      'Ozone inbox subjects failed: ' +
        JSON.stringify([
          inboxLabel.body,
          inboxSubjects.body,
          inboxSubject.body,
          inboxStanding.body,
          inboxSubjectNotOwned.body,
        ]),
    );
  const appealInput = {
    subject: ozoneSubject,
    action: { id: inboxLabel.body.id },
    reason: 'Revisar rótulo',
  };
  const appealCall = (token, payload = appealInput) =>
    xrpcRequest('/xrpc/tools.ozone.inbox.appealActionedSubject', {
      method: 'POST',
      token,
      payload,
    });
  const appealDenied = await appealCall(memberCredentialSession.body.accessJwt);
  const appeal = await appealCall(integrationToken);
  const appealAgain = await appealCall(integrationToken);
  const appealView = await inboxCall('listActionedSubjects?filter=pending');
  if (
    appealDenied.body.error !== 'InvalidAppealSubject' ||
    appeal.response.status !== 200 ||
    appeal.body.subject?.did !== repoDid ||
    appeal.body.appeal?.state !== 'pending' ||
    !appealView.body.subjects?.some(
      (s) =>
        s.subject?.did === repoDid &&
        s.appeal?.state === 'pending' &&
        s.availableActions?.length === 0,
    ) ||
    appealAgain.body.error !== 'AlreadyAppealed'
  )
    throw new Error(
      'Ozone appeal failed: ' +
        JSON.stringify([appealDenied.body, appeal.body, appealAgain.body]),
    );
  const inboxReport = await inboxCall(
    'getReport?' + new URLSearchParams({ id: String(targetReport.body.id) }),
  );
  const inboxReports = await inboxCall('listReports?filter=resolved&limit=1');
  const inboxOtherReport = await inboxCall(
    'getReport?' + new URLSearchParams({ id: String(targetReport.body.id) }),
    memberCredentialSession.body.accessJwt,
  );
  if (
    inboxReport.body.report?.id !== targetReport.body.id ||
    inboxReport.body.report?.status !== 'resolved' ||
    inboxReports.body.reports?.length !== 1 ||
    inboxOtherReport.body.error !== 'NotFound'
  )
    throw new Error(
      'Ozone inbox reports failed: ' +
        JSON.stringify([
          inboxReport.body,
          inboxReports.body,
          inboxOtherReport.body,
        ]),
    );
  const inboxUnread = await inboxCall('getUnreadCount');
  const inboxList = await inboxCall('listNotifications?section=reports');
  const inboxPreviewDenied = await inboxCall(
    'getUnreadCount?' +
      new URLSearchParams({ did: adminProtocolSession.body.did }),
    memberCredentialSession.body.accessJwt,
  );
  const inboxPreview = await inboxCall(
    'getUnreadCount?' + new URLSearchParams({ did: repoDid }),
    adminToken,
  );
  const pushClaim = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.claimPushNotifications',
    { method: 'POST', token: adminToken, payload: { limit: 100 } },
  );
  const pushItem = pushClaim.body.notifications?.find(
    (n) => n.recipientDid === repoDid,
  );
  const pushDenied = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.claimPushNotifications',
    {
      method: 'POST',
      token: memberCredentialSession.body.accessJwt,
      payload: {},
    },
  );
  const badAck = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.ackPushNotifications',
    {
      method: 'POST',
      token: adminToken,
      payload: { items: [{ id: pushItem?.id, leaseToken: 'wrong' }] },
    },
  );
  const goodAck = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.ackPushNotifications',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        items: [{ id: pushItem?.id, leaseToken: pushItem?.leaseToken }],
      },
    },
  );
  const pushPref = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.getPushPreference?' +
      new URLSearchParams({ recipientDid: repoDid, category: 'reports' }),
    { token: adminToken },
  );
  if (
    !pushItem ||
    pushDenied.response.status !== 403 ||
    badAck.body.acknowledged?.length !== 0 ||
    goodAck.body.acknowledged?.[0] !== pushItem.id ||
    pushPref.body.enabled !== true
  )
    throw new Error(
      'Ozone inbox push failed: ' +
        JSON.stringify([
          pushClaim.body,
          pushDenied.body,
          badAck.body,
          goodAck.body,
          pushPref.body,
        ]),
    );
  const inboxPrefs = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.putNotificationPreferences',
    { method: 'POST', token: integrationToken, payload: { reports: false } },
  );
  const inboxPrefsPartial = await xrpcRequest(
    '/xrpc/tools.ozone.inbox.putNotificationPreferences',
    { method: 'POST', token: integrationToken, payload: { labels: false } },
  );
  const inboxSeen = await xrpcRequest('/xrpc/tools.ozone.inbox.updateSeen', {
    method: 'POST',
    token: integrationToken,
    payload: { sections: ['reports'] },
  });
  const inboxRead = await inboxCall(
    'listNotifications?section=reports&unreadOnly=true',
  );
  const inboxAfter = await inboxCall('getUnreadCount?section=reports');
  if (
    !inboxList.body.notifications?.some(
      (n) =>
        n.reason === 'reportResolved' &&
        n.target.reportId === targetReport.body.id,
    ) ||
    inboxUnread.body.unreadCounts?.reports < 1 ||
    inboxPreviewDenied.response.status !== 403 ||
    inboxPreview.body.unreadCounts?.total !==
      inboxUnread.body.unreadCounts?.total ||
    inboxPrefs.body.preferences?.reports !== false ||
    inboxPrefsPartial.body.preferences?.reports !== false ||
    inboxPrefsPartial.body.preferences?.labels !== false ||
    inboxSeen.response.status !== 200 ||
    inboxRead.body.notifications?.length !== 0 ||
    inboxAfter.body.unreadCounts?.total !== 0
  )
    throw new Error(
      'Ozone inbox failed: ' +
        JSON.stringify([
          inboxUnread.body,
          inboxList.body,
          inboxPreviewDenied.body,
          inboxPreview.body,
          inboxPrefs.body,
          inboxPrefsPartial.body,
          inboxSeen.body,
          inboxRead.body,
          inboxAfter.body,
        ]),
    );
  const emailEvent = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvent',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        createdBy: adminProtocolSession.body.did,
        subject: {
          $type: 'com.atproto.admin.defs#repoRef',
          did: fixtureSession.body.did,
        },
        event: {
          $type: 'tools.ozone.moderation.defs#modEventEmail',
          subjectLine: 'Teste',
          content: 'Aviso de moderação',
        },
      },
    },
  );
  const revokeDenied = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.emitEvent',
    {
      method: 'POST',
      token: memberCredentialSession.body.accessJwt,
      payload: {
        createdBy: adminProtocolSession.body.did,
        subject: ozoneSubject,
        event: {
          $type: 'tools.ozone.moderation.defs#revokeAccountCredentialsEvent',
        },
      },
    },
  );
  if (
    emailEvent.response.status !== 200 ||
    revokeDenied.response.status !== 403
  )
    throw new Error(
      'Ozone email or credential protection failed: ' +
        JSON.stringify([emailEvent.body, revokeDenied.body]),
    );
  const linkedReport = await xrpcRequest(
    '/xrpc/com.atproto.moderation.createReport',
    {
      method: 'POST',
      token: integrationToken,
      payload: reportInput,
    },
  );
  const linkedClosure = await xrpcRequest(
    '/xrpc/tools.ozone.report.closeReports',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        subject: repoDid,
        reportId: linkedReport.body.id,
        actionEventId: acknowledged.body.id,
      },
    },
  );
  const filteredEvents = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryEvents?' +
      new URLSearchParams({
        subject: repoDid,
        sortDirection: 'asc',
        addedTags: 'integration',
      }),
    { token: adminToken },
  );
  if (
    !linkedClosure.body.reportIds?.includes(linkedReport.body.id) ||
    !filteredEvents.body.events?.some((e) => e.id === emitted.body.id) ||
    filteredEvents.body.events?.some((e) =>
      e.event.$type.endsWith('Acknowledge'),
    )
  )
    throw new Error(
      'Ozone event linkage or filtering failed: ' +
        JSON.stringify([linkedClosure.body, filteredEvents.body]),
    );
  const scheduled = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.scheduleAction',
    {
      method: 'POST',
      token: adminToken,
      payload: {
        createdBy: adminProtocolSession.body.did,
        subjects: [repoDid],
        action: {
          $type: 'tools.ozone.moderation.scheduleAction#takedown',
          comment: 'Teste agendado',
        },
        scheduling: {
          executeAt: new Date(Date.now() + 86400000).toISOString(),
        },
      },
    },
  );
  const scheduledList = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.listScheduledActions',
    {
      method: 'POST',
      token: adminToken,
      payload: { statuses: ['pending'], subjects: [repoDid] },
    },
  );
  const cancelledSchedule = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.cancelScheduledActions',
    {
      method: 'POST',
      token: adminToken,
      payload: { subjects: [repoDid], comment: 'Teste concluído' },
    },
  );
  const cancelledList = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.listScheduledActions',
    {
      method: 'POST',
      token: adminToken,
      payload: { statuses: ['cancelled'], subjects: [repoDid] },
    },
  );
  if (
    !scheduled.body.succeeded?.includes(repoDid) ||
    !scheduledList.body.actions?.some((a) => a.did === repoDid) ||
    !cancelledSchedule.body.succeeded?.includes(repoDid) ||
    !cancelledList.body.actions?.some((a) => a.did === repoDid)
  )
    throw new Error(
      'Scheduled moderation failed: ' +
        JSON.stringify([
          scheduled.body,
          scheduledList.body,
          cancelledSchedule.body,
          cancelledList.body,
        ]),
    );
  const ozoneRepo = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getRepo?' +
      new URLSearchParams({ did: repoDid }),
    { token: adminToken },
  );
  const ozoneRepos = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getRepos?' +
      new URLSearchParams([
        ['dids', repoDid],
        ['dids', 'did:plc:abcdefghijklmnopqrstuvwx'],
      ]),
    { token: adminToken },
  );
  const ozoneSearch = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.searchRepos?' +
      new URLSearchParams({ q: repoDid }),
    { token: adminToken },
  );
  const ozoneStatuses = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryStatuses?' +
      new URLSearchParams({ subject: repoDid }),
    { token: adminToken },
  );
  const ozoneRecordFixture = await xrpcRequest(
    '/xrpc/com.atproto.repo.createRecord',
    {
      method: 'POST',
      token: integrationToken,
      payload: {
        repo: repoDid,
        collection: 'app.bsky.feed.post',
        record: {
          $type: 'app.bsky.feed.post',
          text: 'Ozone subject fixture',
          createdAt: new Date().toISOString(),
        },
      },
    },
  );
  const ozoneSubjects = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getSubjects?' +
      new URLSearchParams([
        ['subjects', repoDid],
        ['subjects', ozoneRecordFixture.body.uri],
      ]),
    { token: adminToken },
  );
  const ozoneTagged = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryStatuses?' +
      new URLSearchParams({
        subject: repoDid,
        tags: 'integration',
        sortField: 'priorityScore',
        sortDirection: 'asc',
      }),
    { token: adminToken },
  );
  const ozoneStatusDenied = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryStatuses',
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    ozoneRepo.body.did !== repoDid ||
    !ozoneRepo.body.moderation?.subjectStatus ||
    ozoneRepos.body.repos?.length !== 2 ||
    !ozoneSearch.body.repos?.some((r) => r.did === repoDid) ||
    !ozoneStatuses.body.subjectStatuses?.some(
      (r) => r.subject?.did === repoDid,
    ) ||
    !ozoneSubjects.body.subjects?.some(
      (s) => s.record?.uri === ozoneRecordFixture.body.uri,
    ) ||
    !ozoneTagged.body.subjectStatuses?.some((s) =>
      s.tags?.includes('integration'),
    ) ||
    ozoneStatusDenied.response.status !== 403
  )
    throw new Error(
      'Ozone subject views failed: ' +
        JSON.stringify([
          ozoneRepo.body,
          ozoneRepos.body,
          ozoneSearch.body,
          ozoneStatuses.body,
          ozoneSubjects.body,
          ozoneTagged.body,
          ozoneStatusDenied.body,
        ]),
    );
  const singleRecord = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getRecord?' +
      new URLSearchParams({
        uri: ozoneRecordFixture.body.uri,
        cid: ozoneRecordFixture.body.cid,
      }),
    { token: adminToken },
  );
  const wrongRecord = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getRecord?' +
      new URLSearchParams({
        uri: ozoneRecordFixture.body.uri,
        cid: 'invalid',
      }),
    { token: adminToken },
  );
  if (
    singleRecord.body.cid !== ozoneRecordFixture.body.cid ||
    wrongRecord.body.error !== 'RecordNotFound'
  )
    throw new Error(
      'Ozone single record failed: ' +
        JSON.stringify([singleRecord.body, wrongRecord.body]),
    );
  const ozoneRecords = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getRecords?' +
      new URLSearchParams([
        ['uris', ozoneRecordFixture.body.uri],
        ['uris', 'at://' + repoDid + '/app.bsky.feed.post/missing'],
      ]),
    { token: adminToken },
  );
  if (
    ozoneRecords.body.records?.[0]?.cid !== ozoneRecordFixture.body.cid ||
    ozoneRecords.body.records?.[1]?.$type !==
      'tools.ozone.moderation.defs#recordViewNotFound'
  )
    throw new Error(
      'Ozone records failed: ' + JSON.stringify(ozoneRecords.body),
    );
  await xrpcRequest('/xrpc/com.atproto.repo.deleteRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: 'app.bsky.feed.post',
      rkey: ozoneRecordFixture.body.uri.split('/').at(-1),
    },
  });
  const setCall = (method, payload) =>
    xrpcRequest('/xrpc/tools.ozone.set.' + method, {
      method: 'POST',
      token: adminToken,
      payload,
    });
  const createdSet = await setCall('upsertSet', {
    name: 'integration-set',
    description: 'Teste',
  });
  const addedValues = await setCall('addValues', {
    name: 'integration-set',
    values: ['one', 'two', 'one'],
  });
  const setValues = await xrpcRequest(
    '/xrpc/tools.ozone.set.getValues?' +
      new URLSearchParams({ name: 'integration-set', limit: '1' }),
    { token: adminToken },
  );
  const nextValues = await xrpcRequest(
    '/xrpc/tools.ozone.set.getValues?' +
      new URLSearchParams({
        name: 'integration-set',
        cursor: setValues.body.cursor,
      }),
    { token: adminToken },
  );
  const listedSets = await xrpcRequest(
    '/xrpc/tools.ozone.set.querySets?namePrefix=integration',
    { token: adminToken },
  );
  const removedValues = await setCall('deleteValues', {
    name: 'integration-set',
    values: ['one'],
  });
  const deletedSet = await setCall('deleteSet', { name: 'integration-set' });
  const templateCall = (method, payload, token = adminToken) =>
    xrpcRequest('/xrpc/tools.ozone.communication.' + method, {
      method: 'POST',
      token,
      payload,
    });
  const template = await templateCall('createTemplate', {
    name: 'integration-template',
    subject: 'Aviso',
    contentMarkdown: 'Olá',
  });
  const templateId = template.body.id;
  const duplicateTemplate = await templateCall('createTemplate', {
    name: 'integration-template',
    subject: 'Aviso',
    contentMarkdown: 'Olá',
  });
  const deniedTemplate = await templateCall(
    'deleteTemplate',
    { id: templateId },
    memberCredentialSession.body.accessJwt,
  );
  const updatedTemplate = await templateCall('updateTemplate', {
    id: templateId,
    disabled: true,
  });
  const templates = await xrpcRequest(
    '/xrpc/tools.ozone.communication.listTemplates',
    { token: adminToken },
  );
  const deletedTemplate = await templateCall('deleteTemplate', {
    id: templateId,
  });
  const safelinkCall = (method, payload, token = adminToken) =>
    xrpcRequest('/xrpc/tools.ozone.safelink.' + method, {
      method: 'POST',
      token,
      payload,
    });
  const ruleInput = {
    url: 'example.com',
    pattern: 'domain',
    action: 'warn',
    reason: 'spam',
  };
  const rule = await safelinkCall('addRule', ruleInput);
  const duplicateRule = await safelinkCall('addRule', ruleInput);
  const deniedRule = await safelinkCall(
    'removeRule',
    ruleInput,
    memberCredentialSession.body.accessJwt,
  );
  const updatedRule = await safelinkCall('updateRule', {
    ...ruleInput,
    action: 'block',
  });
  const rules = await safelinkCall('queryRules', { urls: ['example.com'] });
  const eventPage = await safelinkCall('queryEvents', {
    urls: ['example.com'],
    patternType: 'domain',
    sortDirection: 'asc',
    limit: 1,
  });
  const nextEventPage = await safelinkCall('queryEvents', {
    urls: ['example.com'],
    patternType: 'domain',
    sortDirection: 'asc',
    limit: 1,
    cursor: eventPage.body.cursor,
  });
  const deniedEvents = await safelinkCall(
    'queryEvents',
    {},
    memberCredentialSession.body.accessJwt,
  );
  if (
    eventPage.body.events?.[0]?.eventType !== 'addRule' ||
    !eventPage.body.cursor ||
    nextEventPage.body.events?.[0]?.eventType !== 'updateRule' ||
    deniedEvents.response.status !== 403
  )
    throw new Error(
      'SafeLink event history failed: ' +
        JSON.stringify([eventPage.body, nextEventPage.body, deniedEvents.body]),
    );
  const blockedPost = await xrpcRequest('/xrpc/com.atproto.repo.createRecord', {
    method: 'POST',
    token: integrationToken,
    payload: {
      repo: repoDid,
      collection: 'app.bsky.feed.post',
      record: {
        $type: 'app.bsky.feed.post',
        text: 'https://example.com/unsafe',
        createdAt: new Date().toISOString(),
      },
    },
  });
  const removedRule = await safelinkCall('removeRule', ruleInput);
  const sourceRule = {
    url: 'sync.example.com',
    pattern: 'domain',
    action: 'warn',
    reason: 'spam',
  };
  const syncAdd = await safelinkCall('syncSource', {
    source: 'integration/sync',
    rules: [sourceRule],
  });
  const syncUpdate = await safelinkCall('syncSource', {
    source: 'integration/sync',
    rules: [{ ...sourceRule, action: 'block' }],
  });
  const syncOther = await safelinkCall('syncSource', {
    source: 'integration/other',
    rules: [sourceRule],
  });
  const syncRemove = await safelinkCall('syncSource', {
    source: 'integration/sync',
    rules: [],
  });
  if (
    syncAdd.body.added !== 1 ||
    syncUpdate.body.updated !== 1 ||
    syncOther.body.events !== 0 ||
    syncRemove.body.removed !== 1
  )
    throw new Error(
      'SafeLink source sync failed: ' +
        JSON.stringify([
          syncAdd.body,
          syncUpdate.body,
          syncOther.body,
          syncRemove.body,
        ]),
    );

  if (
    rule.body.eventType !== 'addRule' ||
    duplicateRule.body.error !== 'RuleAlreadyExists' ||
    deniedRule.response.status !== 403 ||
    updatedRule.body.eventType !== 'updateRule' ||
    rules.body.rules?.[0]?.action !== 'block' ||
    blockedPost.body.error !== 'UnsafeLink' ||
    removedRule.body.eventType !== 'removeRule'
  )
    throw new Error(
      'Ozone safelink failed: ' +
        JSON.stringify([
          rule.body,
          duplicateRule.body,
          deniedRule.body,
          updatedRule.body,
          rules.body,
          removedRule.body,
        ]),
    );
  const verifiedProfile = await xrpcRequest(
    '/xrpc/app.bsky.actor.getProfile?' +
      new URLSearchParams({ actor: repoDid }),
  );
  const verificationInput = {
    verifications: [
      {
        subject: repoDid,
        handle: verifiedProfile.body.handle,
        displayName: verifiedProfile.body.displayName,
      },
    ],
  };
  const verificationCall = (method, payload, token = adminToken) =>
    xrpcRequest('/xrpc/tools.ozone.verification.' + method, {
      method: 'POST',
      token,
      payload,
    });
  const deniedVerification = await verificationCall(
    'grantVerifications',
    verificationInput,
    memberCredentialSession.body.accessJwt,
  );
  const grantedVerification = await verificationCall(
    'grantVerifications',
    verificationInput,
  );
  const verificationUri = grantedVerification.body.verifications?.[0]?.uri;
  const duplicateVerification = await verificationCall(
    'grantVerifications',
    verificationInput,
  );
  const badgeProfile = await xrpcRequest(
    '/xrpc/app.bsky.actor.getProfile?' +
      new URLSearchParams({ actor: repoDid }),
  );
  const revokedVerification = await verificationCall('revokeVerifications', {
    uris: [verificationUri],
    revokeReason: 'Integration test',
  });
  const revokedProfile = await xrpcRequest(
    '/xrpc/app.bsky.actor.getProfile?' +
      new URLSearchParams({ actor: repoDid }),
  );
  const verificationList = await xrpcRequest(
    '/xrpc/tools.ozone.verification.listVerifications?' +
      new URLSearchParams({ subjects: repoDid, isRevoked: 'true' }),
    { token: adminToken },
  );
  if (
    deniedVerification.response.status !== 403 ||
    !verificationUri ||
    duplicateVerification.body.failedVerifications?.length !== 1 ||
    badgeProfile.body.verification?.verifiedStatus !== 'valid' ||
    revokedVerification.body.revokedVerifications?.[0] !== verificationUri ||
    revokedProfile.body.verification?.verifiedStatus !== 'none' ||
    verificationList.body.verifications?.[0]?.uri !== verificationUri
  )
    throw new Error(
      'Ozone verification failed: ' +
        JSON.stringify([
          deniedVerification.body,
          grantedVerification.body,
          duplicateVerification.body,
          badgeProfile.body,
          revokedVerification.body,
          revokedProfile.body,
          verificationList.body,
        ]),
    );
  const teamCall = (method, payload, token = adminToken) =>
    xrpcRequest('/xrpc/tools.ozone.team.' + method, {
      method: 'POST',
      token,
      payload,
    });
  const verifierRole = 'tools.ozone.team.defs#roleVerifier';
  const teamDenied = await teamCall(
    'addMember',
    { did: memberCredentialSession.body.did, role: verifierRole },
    memberCredentialSession.body.accessJwt,
  );
  const teamAdded = await teamCall('addMember', {
    did: memberCredentialSession.body.did,
    role: verifierRole,
  });
  const teamDuplicate = await teamCall('addMember', {
    did: memberCredentialSession.body.did,
    role: verifierRole,
  });
  const verifierList = await xrpcRequest(
    '/xrpc/tools.ozone.verification.listVerifications',
    { token: memberCredentialSession.body.accessJwt },
  );
  const verifierDenied = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryStatuses',
    { token: memberCredentialSession.body.accessJwt },
  );
  const onlineTeam = await xrpcRequest(
    '/xrpc/tools.ozone.team.listOnlineMembers',
    { token: adminToken },
  );
  const disabledTeam = await teamCall('updateMember', {
    did: memberCredentialSession.body.did,
    disabled: true,
  });
  const disabledVerifier = await xrpcRequest(
    '/xrpc/tools.ozone.verification.listVerifications',
    { token: memberCredentialSession.body.accessJwt },
  );
  const updatedTeam = await teamCall('updateMember', {
    did: memberCredentialSession.body.did,
    disabled: false,
    role: 'tools.ozone.team.defs#roleModerator',
  });
  const moderatorList = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.queryStatuses',
    { token: memberCredentialSession.body.accessJwt },
  );
  const settingCall = (method, payload, token = adminToken) =>
    xrpcRequest('/xrpc/tools.ozone.setting.' + method, {
      method: 'POST',
      token,
      payload,
    });
  const setting = {
    scope: 'instance',
    key: 'com.baudeberries.test',
    value: { enabled: true },
    managerRole: 'tools.ozone.team.defs#roleModerator',
  };
  const settingCreated = await settingCall('upsertOption', setting);
  const settingUpdated = await settingCall(
    'upsertOption',
    { scope: 'instance', key: setting.key, value: false },
    memberCredentialSession.body.accessJwt,
  );
  const settingEscalation = await settingCall(
    'upsertOption',
    { ...setting, managerRole: 'tools.ozone.team.defs#roleAdmin' },
    memberCredentialSession.body.accessJwt,
  );
  const personalSetting = await settingCall(
    'upsertOption',
    { scope: 'personal', key: setting.key, value: 'private' },
    memberCredentialSession.body.accessJwt,
  );
  const personalAdmin = await xrpcRequest(
    '/xrpc/tools.ozone.setting.listOptions?scope=personal',
    { token: adminToken },
  );
  const settingsListed = await xrpcRequest(
    '/xrpc/tools.ozone.setting.listOptions?' +
      new URLSearchParams({ prefix: 'com.baudeberries.' }),
    { token: adminToken },
  );
  const settingRemoved = await settingCall(
    'removeOptions',
    { scope: 'instance', keys: [setting.key] },
    memberCredentialSession.body.accessJwt,
  );
  if (
    settingCreated.body.option?.key !== setting.key ||
    settingUpdated.body.option?.value !== false ||
    settingUpdated.body.option?.managerRole !== setting.managerRole ||
    settingEscalation.response.status !== 403 ||
    personalSetting.body.option?.value !== 'private' ||
    personalAdmin.body.options?.some((v) => v.key === setting.key) ||
    !settingsListed.body.options?.some((v) => v.key === setting.key) ||
    settingRemoved.response.status !== 200
  )
    throw new Error(
      'Ozone settings failed: ' +
        JSON.stringify([
          settingCreated.body,
          settingUpdated.body,
          settingEscalation.body,
          personalSetting.body,
          personalAdmin.body,
          settingsListed.body,
          settingRemoved.body,
        ]),
    );
  const deletedTeam = await teamCall('deleteMember', {
    did: memberCredentialSession.body.did,
  });
  const removedVerifier = await xrpcRequest(
    '/xrpc/tools.ozone.verification.listVerifications',
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    teamDenied.response.status !== 403 ||
    teamAdded.body.role !== verifierRole ||
    teamDuplicate.body.error !== 'MemberAlreadyExists' ||
    verifierList.response.status !== 200 ||
    verifierDenied.response.status !== 403 ||
    !onlineTeam.body.members?.some(
      (m) => m.did === memberCredentialSession.body.did,
    ) ||
    disabledTeam.body.disabled !== true ||
    disabledVerifier.response.status !== 403 ||
    updatedTeam.body.role !== 'tools.ozone.team.defs#roleModerator' ||
    moderatorList.response.status !== 200 ||
    deletedTeam.response.status !== 200 ||
    removedVerifier.response.status !== 403
  )
    throw new Error(
      'Ozone team failed: ' +
        JSON.stringify([
          teamDenied.body,
          teamAdded.body,
          teamDuplicate.body,
          verifierList.body,
          verifierDenied.body,
          onlineTeam.body,
          disabledTeam.body,
          disabledVerifier.body,
          updatedTeam.body,
          moderatorList.body,
          deletedTeam.body,
          removedVerifier.body,
        ]),
    );
  const ozoneCapabilities = await xrpcRequest(
    '/xrpc/tools.ozone.server.getCapabilities',
    { token: adminToken },
  );
  // Risk-signal searches must remain restricted to privileged moderation accounts.
  for (const [method, params] of [
    [
      'findCorrelation',
      new URLSearchParams([
        ['dids', repoDid],
        ['dids', memberCredentialSession.body.did],
      ]),
    ],
    ['findRelatedAccounts', new URLSearchParams({ did: repoDid })],
    [
      'searchAccounts',
      new URLSearchParams({ values: 'unknown-test-signature' }),
    ],
  ]) {
    const path = '/xrpc/tools.ozone.signature.' + method;
    const allowed = await xrpcRequest(path + '?' + params, {
      token: adminToken,
    });
    const denied = await xrpcRequest(path + '?' + params, {
      token: memberCredentialSession.body.accessJwt,
    });
    const anonymous = await xrpcRequest(path + '?' + params);
    const invalid = await xrpcRequest(path + '?limit=0', { token: adminToken });
    const expectedField = method === 'findCorrelation' ? 'details' : 'accounts';
    if (
      allowed.response.status !== 200 ||
      !Array.isArray(allowed.body[expectedField]) ||
      denied.response.status !== 403 ||
      anonymous.response.status !== 401 ||
      invalid.response.status !== 400
    ) {
      throw new Error(
        'Ozone signature search failed: ' +
          JSON.stringify({
            method,
            allowed: allowed.body,
            denied: denied.body,
            anonymous: anonymous.body,
            invalid: invalid.body,
          }),
      );
    }
  }
  const ozoneConfig = await xrpcRequest('/xrpc/tools.ozone.server.getConfig', {
    token: adminToken,
  });
  const ozoneConfigDenied = await xrpcRequest(
    '/xrpc/tools.ozone.server.getConfig',
    { token: memberCredentialSession.body.accessJwt },
  );
  const ozonePreferences = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getAccountPreferences?' +
      new URLSearchParams({ did: repoDid }),
    { token: adminToken },
  );
  const ozoneTimeline = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getAccountTimeline?' +
      new URLSearchParams({ did: repoDid }),
    { token: adminToken },
  );
  const ozoneReporterStats = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getReporterStats?' +
      new URLSearchParams({ dids: repoDid }),
    { token: adminToken },
  );
  if (
    ozoneReporterStats.body.stats?.[0]?.did !== repoDid ||
    typeof ozoneReporterStats.body.stats?.[0]?.accountReportCount !== 'number'
  )
    throw new Error(
      'Ozone reporter stats failed: ' + JSON.stringify(ozoneReporterStats.body),
    );
  const ozonePreferencesDenied = await xrpcRequest(
    '/xrpc/tools.ozone.moderation.getAccountPreferences?' +
      new URLSearchParams({ did: repoDid }),
    { token: memberCredentialSession.body.accessJwt },
  );
  if (
    !Array.isArray(ozonePreferences.body.preferences) ||
    !Array.isArray(ozoneTimeline.body.timeline) ||
    ozonePreferencesDenied.response.status !== 403
  )
    throw new Error(
      'Ozone account views failed: ' +
        JSON.stringify([
          ozonePreferences.body,
          ozoneTimeline.body,
          ozonePreferencesDenied.body,
        ]),
    );
  if (
    !ozoneCapabilities.body.notifications?.channels?.includes('inApp') ||
    ozoneConfig.body.viewer?.role !== 'tools.ozone.team.defs#roleAdmin' ||
    ozoneConfigDenied.response.status !== 403
  )
    throw new Error(
      'Ozone server discovery failed: ' +
        JSON.stringify([
          ozoneCapabilities.body,
          ozoneConfig.body,
          ozoneConfigDenied.body,
        ]),
    );
  if (
    !templateId ||
    duplicateTemplate.body.error !== 'DuplicateTemplateName' ||
    deniedTemplate.response.status !== 403 ||
    updatedTemplate.body.disabled !== true ||
    !templates.body.communicationTemplates?.some((t) => t.id === templateId) ||
    deletedTemplate.response.status !== 200
  )
    throw new Error(
      'Ozone communication templates failed: ' +
        JSON.stringify([
          template.body,
          duplicateTemplate.body,
          deniedTemplate.body,
          updatedTemplate.body,
          templates.body,
        ]),
    );
  if (
    createdSet.body.name !== 'integration-set' ||
    addedValues.response.status !== 200 ||
    setValues.body.set?.setSize !== 2 ||
    setValues.body.values?.[0] !== 'one' ||
    nextValues.body.values?.[0] !== 'two' ||
    listedSets.body.sets?.length !== 1 ||
    removedValues.response.status !== 200 ||
    deletedSet.response.status !== 200
  )
    throw new Error(
      'Ozone sets failed: ' +
        JSON.stringify([
          createdSet.body,
          addedValues.body,
          setValues.body,
          nextValues.body,
          listedSets.body,
        ]),
    );
  const reportQueue = await accountRequest('/site/admin/moderation/reports', {
    cookie: adminCookie,
  });
  const reportMember = await accountRequest('/site/admin/moderation/reports', {
    cookie: aliceCookie,
  });
  const reportAnonymous = await accountRequest(
    '/site/admin/moderation/reports',
  );
  const queued = reportQueue.body.reports?.find((r) => r.id === report.body.id);
  const noReviewCsrf = await accountRequest(
    `/site/admin/moderation/reports/${report.body.id}`,
    {
      method: 'PATCH',
      cookie: adminCookie,
      csrf: false,
      payload: { status: 'resolved' },
    },
  );
  const reviewed = await accountRequest(
    `/site/admin/moderation/reports/${report.body.id}`,
    {
      method: 'PATCH',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
      payload: { status: 'resolved' },
    },
  );
  if (
    reportQueue.response.status !== 200 ||
    !queued ||
    reportMember.response.status !== 403 ||
    reportAnonymous.response.status !== 401 ||
    noReviewCsrf.response.status !== 403 ||
    reviewed.response.status !== 200 ||
    reviewed.body.status !== 'resolved'
  )
    throw new Error('Moderation queue authorization or review failed');
  const newStoreGame = {
    title: 'Jogo de administração',
    genre: ['Aventura', 'Indie'],
    price: 19.99,
    rating: 4.75,
    description: 'Cadastro de catálogo exclusivo para administradores.',
    imageUrl: 'https://example.test/store-admin.png',
    heroImage: 'https://example.test/store-admin-hero.png',
  };
  const memberRawgSync = await storeRequest('/games/sync/rawg', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
  });
  const adminRawgSyncWithoutCsrf = await storeRequest('/games/sync/rawg', {
    method: 'POST',
    cookie: adminCookie,
  });
  const adminRawgSync = await storeRequest('/games/sync/rawg', {
    method: 'POST',
    cookie: adminCookie,
    csrfToken: adminSession.csrfToken,
  });
  const memberStoreWrite = await storeRequest('/games/add', {
    method: 'POST',
    cookie: aliceCookie,
    csrfToken: aliceSession.csrfToken,
    payload: newStoreGame,
  });
  const adminStoreWriteWithoutCsrf = await storeRequest('/games/add', {
    method: 'POST',
    cookie: adminCookie,
    payload: newStoreGame,
  });
  const adminStoreWrite = await storeRequest('/games/add', {
    method: 'POST',
    cookie: adminCookie,
    csrfToken: adminSession.csrfToken,
    payload: newStoreGame,
  });
  if (
    memberStoreWrite.response.status !== 403 ||
    memberRawgSync.response.status !== 403 ||
    adminRawgSyncWithoutCsrf.response.status !== 403 ||
    adminRawgSync.response.status !== 501 ||
    adminRawgSync.body.code !== 'RAWG_SYNC_NOT_CONFIGURED' ||
    adminStoreWriteWithoutCsrf.response.status !== 403 ||
    adminStoreWriteWithoutCsrf.body.code !== 'CSRF_INVALID' ||
    adminStoreWrite.response.status !== 201 ||
    !adminStoreWrite.body.id
  ) {
    throw new Error(
      `Store catalog write did not enforce admin role and CSRF: member=${memberStoreWrite.response.status}/${JSON.stringify(memberStoreWrite.body)}, adminWithoutCsrf=${adminStoreWriteWithoutCsrf.response.status}/${JSON.stringify(adminStoreWriteWithoutCsrf.body)}, admin=${adminStoreWrite.response.status}/${JSON.stringify(adminStoreWrite.body)}`,
    );
  }
  const editedStoreGame = await storeRequest(
    `/games/${adminStoreWrite.body.id}`,
    {
      method: 'PUT',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
      payload: { ...newStoreGame, title: 'Jogo atualizado pela administração' },
    },
  );
  const duplicateStoreGame = await storeRequest('/games/add', {
    method: 'POST',
    cookie: adminCookie,
    csrfToken: adminSession.csrfToken,
    payload: { ...newStoreGame, title: 'jogo ATUALIZADO PELA ADMINISTRAÇÃO' },
  });
  const archivedStoreGame = await storeRequest(
    `/games/${adminStoreWrite.body.id}`,
    {
      method: 'DELETE',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
    },
  );
  const archivedStoreGameDetails = await storeRequest(
    `/games/find/${adminStoreWrite.body.id}`,
  );
  if (
    editedStoreGame.response.status !== 200 ||
    editedStoreGame.body.title !== 'Jogo atualizado pela administração' ||
    duplicateStoreGame.response.status !== 409 ||
    duplicateStoreGame.body.code !== 'DUPLICATE_GAME_TITLE' ||
    archivedStoreGame.response.status !== 200 ||
    archivedStoreGameDetails.response.status !== 404
  ) {
    throw new Error(
      `Store admin edit/archive catalog operations failed: ${JSON.stringify({ edited: { status: editedStoreGame.response.status, body: editedStoreGame.body }, duplicate: { status: duplicateStoreGame.response.status, body: duplicateStoreGame.body }, archived: archivedStoreGame.response.status, details: archivedStoreGameDetails.response.status })}`,
    );
  }
  // Exercise store error contracts with the same authenticated sessions as checkout.
  const member = { cookie: aliceCookie, csrfToken: aliceSession.csrfToken };
  const admin = { cookie: adminCookie, csrfToken: adminSession.csrfToken };
  for (const [path, options, status, code] of [
    ['/wishlist/999999', { ...member, method: 'POST' }, 404, 'GAME_NOT_FOUND'],
    [
      '/wishlist/99001',
      { ...member, method: 'DELETE', csrf: false },
      403,
      'CSRF_INVALID',
    ],
    ['/wishlist/99001', { ...member, method: 'DELETE' }, 200, null],
    ['/wishlist/99001', { ...member, method: 'DELETE' }, 200, null],
    ['/wishlist/99001', { method: 'DELETE' }, 401, 'AUTH_REQUIRED'],
    ['/orders/checkout', { ...member, method: 'POST' }, 415, 'JSON_REQUIRED'],
    [
      '/orders/checkout',
      { ...member, method: 'POST', csrf: false, payload: {} },
      403,
      'CSRF_INVALID',
    ],
    [
      '/orders/checkout',
      { ...member, method: 'POST', payload: {} },
      400,
      'INVALID_CHECKOUT',
    ],
    ...[[], [0], [-1], Array(101).fill(99001), [999999]].map((gameIds) => [
      '/orders/checkout',
      {
        ...member,
        method: 'POST',
        payload: { gameIds, paymentMethod: 'CARD', redeemPoints: false },
      },
      gameIds[0] === 999999 ? 404 : 400,
      gameIds[0] === 999999 ? 'GAME_NOT_FOUND' : 'INVALID_CHECKOUT',
    ]),
    [
      '/orders/checkout',
      {
        ...member,
        method: 'POST',
        payload: {
          gameIds: [99001],
          paymentMethod: 'INVALID',
          redeemPoints: false,
        },
      },
      400,
      'INVALID_CHECKOUT',
    ],
    ['/orders/missing-order', member, 404, 'ORDER_NOT_FOUND'],
    ['/games/add', { method: 'POST', payload: {} }, 401, 'AUTH_REQUIRED'],
    ['/games/add', { ...admin, method: 'POST' }, 415, 'JSON_REQUIRED'],
    [
      '/games/add',
      { ...admin, method: 'POST', payload: {} },
      400,
      'INVALID_GAME',
    ],
    [
      '/games/add',
      { ...admin, method: 'POST', payload: { ...newStoreGame, price: -1 } },
      400,
      'INVALID_PRICE',
    ],
    [
      '/games/add',
      { ...admin, method: 'POST', payload: { ...newStoreGame, rating: 6 } },
      400,
      'INVALID_RATING',
    ],
    [
      '/games/add',
      {
        ...admin,
        method: 'POST',
        payload: { ...newStoreGame, imageUrl: 'http://unsafe.test/image' },
      },
      400,
      'INVALID_GAME',
    ],
    [
      '/games/999999',
      { ...admin, method: 'PUT', payload: newStoreGame },
      404,
      'GAME_NOT_FOUND',
    ],
    ['/games/999999', { ...admin, method: 'DELETE' }, 404, 'GAME_NOT_FOUND'],
    [
      '/games/999999',
      { ...admin, method: 'DELETE', csrf: false },
      403,
      'CSRF_INVALID',
    ],
    ['/games/999999', { ...member, method: 'DELETE' }, 403, 'FORBIDDEN'],
    ['/games/999999', { method: 'DELETE' }, 401, 'AUTH_REQUIRED'],
    ['/games/all?size=0', {}, 400, 'INVALID_PAGINATION'],
    ['/games/all?sort=unknown', {}, 400, 'INVALID_PAGINATION'],
    ['/games/all?page=invalid', {}, 400, 'INVALID_QUERY'],
  ]) {
    const result = await storeRequest(path, options);
    assert.equal(
      result.response.status,
      status,
      path + ' ' + JSON.stringify(result.body),
    );
    if (code) assert.equal(result.body.code, code, path);
  }
  for (const sort of ['title,asc', 'title,desc', 'id,asc', 'id,desc']) {
    const result = await storeRequest(
      '/games/all?' + new URLSearchParams({ sort, q: 'jogo', genre: 'Indie' }),
    );
    assert.equal(result.response.status, 200);
  }
  for (const path of ['/games/all', '/wishlist/me']) {
    const response = await fetch(baseUrl + path, {
      method: 'OPTIONS',
      headers: { Origin: 'http://localhost:5176' },
    });
    assert.equal(response.status, 204);
  }
  const forbiddenStore = await fetch(baseUrl + '/games/all', {
    headers: { Origin: 'https://untrusted.example' },
  });
  assert.equal(forbiddenStore.status, 403);
  const primaryAdminCleanup = await accountRequest(
    `/site/admin/accounts/${primaryAdminLogin.body.account.id}`,
    {
      method: 'DELETE',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
    },
  );
  if (primaryAdminCleanup.response.status !== 204) {
    throw new Error(
      `Administrator could not delete another admin account: ${primaryAdminCleanup.response.status} ${JSON.stringify(primaryAdminCleanup.body)}`,
    );
  }
  const memberAdminList = await accountRequest('/site/admin/accounts', {
    cookie: aliceCookie,
  });
  if (
    memberAdminList.response.status !== 403 ||
    memberAdminList.body.code !== 'FORBIDDEN'
  ) {
    throw new Error('A member could access the administrator account list');
  }
  const memberDeleteAccount = await accountRequest(
    `/site/admin/accounts/${adminSession.account.id}`,
    {
      method: 'DELETE',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    },
  );
  if (memberDeleteAccount.response.status !== 403) {
    throw new Error('A member could delete an account');
  }
  for (const [target, cookie, csrfToken, payload, status, code] of [
    [
      aliceSession.account.id,
      aliceCookie,
      aliceSession.csrfToken,
      { roles: ['site_admin'] },
      403,
      'FORBIDDEN',
    ],
    [
      aliceSession.account.id,
      adminCookie,
      'invalid',
      { roles: ['member'] },
      403,
      'CSRF_INVALID',
    ],
    [
      aliceSession.account.id,
      adminCookie,
      adminSession.csrfToken,
      { roles: ['unknown'] },
      400,
      'INVALID_ROLE',
    ],
    [
      aliceSession.account.id,
      adminCookie,
      adminSession.csrfToken,
      {},
      400,
      'INVALID_INPUT',
    ],
    [
      aliceSession.account.id,
      adminCookie,
      adminSession.csrfToken,
      { roles: ['x'.repeat(2100)] },
      413,
      'PAYLOAD_TOO_LARGE',
    ],
    [
      '00000000-0000-4000-8000-000000000099',
      adminCookie,
      adminSession.csrfToken,
      { roles: ['member'] },
      404,
      'ACCOUNT_NOT_FOUND',
    ],
    [
      adminSession.account.id,
      adminCookie,
      adminSession.csrfToken,
      { roles: ['member'] },
      409,
      'LAST_SITE_ADMIN',
    ],
  ]) {
    const result = await accountRequest(
      `/site/admin/accounts/${target}/roles`,
      {
        method: 'PATCH',
        cookie,
        csrfToken,
        payload,
      },
    );
    if (result.response.status !== status || result.body.code !== code)
      throw new Error(
        `Role management guard failed: ${code}: ${JSON.stringify(result.body)}`,
      );
  }
  const moderationTarget = await jsonRequest(
    '/social/posts',
    {
      title: 'Post para testar papel de moderação',
      bodyMarkdown: 'Conteúdo de teste.',
    },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  const grantModerator = await accountRequest(
    `/site/admin/accounts/${aliceSession.account.id}/roles`,
    {
      method: 'PATCH',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
      payload: { roles: ['member', 'moderator'] },
    },
  );
  if (
    grantModerator.response.status !== 200 ||
    !grantModerator.body.includes('moderator')
  ) {
    throw new Error('A site administrator could not grant the moderator role');
  }
  const moderatorCanDelete = await accountRequest(
    `/social/posts/${moderationTarget.body.id}`,
    {
      method: 'DELETE',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    },
  );
  if (moderatorCanDelete.response.status !== 204) {
    throw new Error(
      'The moderator role did not grant its configured permission',
    );
  }
  const revokeModerator = await accountRequest(
    `/site/admin/accounts/${aliceSession.account.id}/roles`,
    {
      method: 'PATCH',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
      payload: { roles: ['member'] },
    },
  );
  if (
    revokeModerator.response.status !== 200 ||
    revokeModerator.body.includes('moderator')
  ) {
    throw new Error('A site administrator could not revoke the moderator role');
  }
  const crossAccountDelete = await accountRequest(
    `/social/posts/${alicePost.body.id}`,
    { method: 'DELETE', cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (crossAccountDelete.response.status !== 403) {
    throw new Error('A member could delete another member’s post');
  }
  const ownerCannotDeleteOtherPost = await accountRequest(
    `/social/posts/${bobPost.body.id}`,
    {
      method: 'DELETE',
      cookie: aliceCookie,
      csrfToken: aliceSession.csrfToken,
    },
  );
  if (ownerCannotDeleteOtherPost.response.status !== 403) {
    throw new Error('Post ownership was not enforced for deletion');
  }
  const adminDeletePost = await accountRequest(
    `/social/posts/${bobPost.body.id}`,
    {
      method: 'DELETE',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
    },
  );
  if (adminDeletePost.response.status !== 204) {
    throw new Error(
      `Administrator could not delete another member’s post: ${adminDeletePost.response.status} ${JSON.stringify(adminDeletePost.body)}`,
    );
  }

  const bobComment = await jsonRequest(
    `/social/posts/${alicePost.body.id}/comments`,
    {
      bodyMarkdown: `Belo protótipo, @member-${aliceSession.account.id.replaceAll('-', '').slice(-12)}!`,
    },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (bobComment.response.status !== 200 || !bobComment.body.id) {
    throw new Error('Bob could not comment on Alice’s post');
  }
  const aliceThreadReply = await jsonRequest(
    `/social/posts/${alicePost.body.id}/comments`,
    {
      bodyMarkdown: 'Respondendo diretamente ao comentário do Beto.',
      parentCommentId: bobComment.body.id,
    },
    { cookie: aliceCookie, csrfToken: aliceSession.csrfToken },
  );
  const invalidThreadReply = await jsonRequest(
    `/social/posts/${alicePost.body.id}/comments`,
    {
      bodyMarkdown: 'Não deve responder a um comentário inexistente.',
      parentCommentId: '00000000-0000-4000-8000-000000000099',
    },
    { cookie: aliceCookie, csrfToken: aliceSession.csrfToken },
  );
  if (
    aliceThreadReply.response.status !== 200 ||
    !aliceThreadReply.body.id ||
    invalidThreadReply.response.status !== 404 ||
    invalidThreadReply.body.code !== 'PARENT_COMMENT_NOT_FOUND'
  ) {
    throw new Error('Thread replies did not validate and attach to a parent');
  }
  const aliceCommentsResponse = await fetch(
    `${baseUrl}/social/posts/${alicePost.body.id}/comments`,
    { headers: { Origin: 'http://localhost:5173' } },
  );
  const aliceComments = await aliceCommentsResponse.json();
  if (
    aliceCommentsResponse.status !== 200 ||
    aliceComments.length !== 2 ||
    !aliceComments.some(
      (comment) =>
        comment.id === bobComment.body.id &&
        comment.authorDisplayName === 'Beto Teste' &&
        comment.parentCommentId === null,
    ) ||
    !aliceComments.some(
      (comment) =>
        comment.id === aliceThreadReply.body.id &&
        comment.authorDisplayName === 'Alice Teste' &&
        comment.parentCommentId === bobComment.body.id,
    )
  ) {
    throw new Error(
      'Social conversation did not show the other account’s comment',
    );
  }
  const replyCountResponse = await fetch(
    `${baseUrl}/social/posts?q=${encodeURIComponent('Jogo da Alice')}`,
    { headers: { Origin: 'http://localhost:5173', Cookie: aliceCookie } },
  );
  const replyCountPage = await replyCountResponse.json();
  if (replyCountPage.nodes?.[0]?.replyCount !== 2) {
    throw new Error('Social post summaries did not update their reply count');
  }
  const aliceNotifications = await accountRequest('/social/notifications', {
    cookie: aliceCookie,
  });
  const bobNotificationsForReply = await accountRequest(
    '/social/notifications',
    {
      cookie: bobCookie,
    },
  );
  const bobCommentNotice = aliceNotifications.body.nodes?.find(
    (notice) =>
      notice.kind === 'comment' && notice.actor?.id === bobSession.account.id,
  );
  const bobMentionNotice = aliceNotifications.body.nodes?.find(
    (notice) =>
      notice.kind === 'mention' && notice.actor?.id === bobSession.account.id,
  );
  const aliceThreadReplyNotice = bobNotificationsForReply.body.nodes?.find(
    (notice) =>
      notice.kind === 'comment' &&
      notice.actor?.id === aliceSession.account.id &&
      notice.commentId === aliceThreadReply.body.id,
  );
  if (!bobCommentNotice || !bobMentionNotice || !aliceThreadReplyNotice) {
    throw new Error(
      'Comments, thread replies, and mentions did not notify participants',
    );
  }
  const commentPreflight = await fetch(
    `${baseUrl}/social/posts/${alicePost.body.id}/comments`,
    {
      method: 'OPTIONS',
      headers: {
        Origin: 'http://localhost:5173',
        'Access-Control-Request-Method': 'POST',
        'Access-Control-Request-Headers': 'content-type',
      },
    },
  );
  const reportPreflight = await fetch(
    `${baseUrl}/social/posts/${alicePost.body.id}/report`,
    {
      method: 'OPTIONS',
      headers: {
        Origin: 'http://localhost:5173',
        'Access-Control-Request-Method': 'POST',
        'Access-Control-Request-Headers': 'content-type',
      },
    },
  );
  if (
    commentPreflight.status !== 204 ||
    reportPreflight.status !== 204 ||
    commentPreflight.headers.get('Access-Control-Allow-Methods') !==
      'POST, OPTIONS' ||
    reportPreflight.headers.get('Access-Control-Allow-Methods') !==
      'POST, OPTIONS'
  ) {
    throw new Error('Social conversation CORS preflight failed');
  }

  const shortReport = await jsonRequest(
    `/social/posts/${alicePost.body.id}/report`,
    { reason: 'x' },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (
    shortReport.response.status !== 400 ||
    shortReport.body.code !== 'INVALID_CONTENT'
  ) {
    throw new Error('Social accepted an empty/too-short report');
  }
  const bobReport = await jsonRequest(
    `/social/posts/${alicePost.body.id}/report`,
    { reason: 'Link suspeito no projeto' },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (bobReport.response.status !== 200 || !bobReport.body.id) {
    throw new Error('Bob could not report a post from another account');
  }

  const logout = await fetch(`${baseUrl}/auth/logout`, {
    method: 'POST',
    headers: {
      Origin: 'http://localhost:5173',
      Cookie: bobCookie,
      'X-CSRF-Token': bobSession.csrfToken,
    },
  });
  if (
    logout.status !== 200 ||
    !logout.headers.get('set-cookie')?.includes('Domain=baudeberries.com') ||
    !logout.headers.get('set-cookie')?.includes('Max-Age=0')
  ) {
    throw new Error(
      'Bob logout did not revoke and expire the shared session cookie',
    );
  }
  const postAfterLogout = await jsonRequest(
    '/social/posts',
    { title: 'Post após logout', bodyMarkdown: 'Não deve publicar' },
    { cookie: bobCookie, csrfToken: bobSession.csrfToken },
  );
  if (postAfterLogout.response.status !== 401) {
    throw new Error('A revoked social session was still authorized');
  }
  const ownerDelete = await accountRequest(
    `/social/posts/${emailPost.body.id}`,
    {
      method: 'DELETE',
      cookie: emailCookie,
      csrfToken: emailLogin.body.csrfToken,
    },
  );
  if (ownerDelete.response.status !== 204) {
    throw new Error('An author could not delete their own post');
  }
  const adminDeleteAccount = await accountRequest(
    `/site/admin/accounts/${bobSession.account.id}`,
    {
      method: 'DELETE',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
    },
  );
  if (adminDeleteAccount.response.status !== 204) {
    throw new Error('Administrator could not delete a member account');
  }
  const quoteAfterSourceRemovalResponse = await fetch(
    `${baseUrl}/social/posts?q=${encodeURIComponent('Uma citação da comunidade')}`,
    { headers: { Origin: 'http://localhost:5173', Cookie: aliceCookie } },
  );
  const quoteAfterSourceRemoval = await quoteAfterSourceRemovalResponse.json();
  if (
    quoteAfterSourceRemoval.nodes?.[0]?.quotePostId !== null ||
    quoteAfterSourceRemoval.nodes[0].quotePostTitle !== null
  ) {
    throw new Error('Removing a source post did not clear its public quotes');
  }
  const lastAdminDelete = await accountRequest(
    `/site/admin/accounts/${adminSession.account.id}`,
    {
      method: 'DELETE',
      cookie: adminCookie,
      csrfToken: adminSession.csrfToken,
    },
  );
  if (
    lastAdminDelete.response.status !== 409 ||
    lastAdminDelete.body.code !== 'LAST_ADMIN'
  ) {
    throw new Error('Social allowed deletion of its last administrator');
  }

  const publishedPostsResponse = await fetch(
    `${baseUrl}/social/posts?first=10`,
  );
  const publishedPosts = await publishedPostsResponse.json();
  const publishedNames = publishedPosts.nodes.map((post) => post.title);
  if (
    !publishedNames.includes('Jogo da Alice atualizado') ||
    publishedNames.includes('Ferramenta do Beto') ||
    publishedNames.includes('Rascunho privado') ||
    publishedNames.includes('Publicação oculta')
  ) {
    throw new Error(
      'Social publication visibility or cross-account regression failed',
    );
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

  if (process.env.BACKEND_CONTRACT_PROBE) {
    const results = await probeBlueskyContracts(
      baseUrl,
      process.env.BACKEND_CONTRACT_PROBE,
    );
    const counts = Object.groupBy(results, (r) => r.outcome);
    process.stdout.write(
      'Contract probe: ' +
        JSON.stringify(
          Object.fromEntries(
            Object.entries(counts).map(([key, values]) => [key, values.length]),
          ),
        ) +
        '\n',
    );
  }
  // Space service endpoints reject malformed requests before resolving remote identities.
  for (const endpoint of ['notifyRepoUpdate', 'notifyCredentialsRevoked']) {
    const path = `/xrpc/com.atproto.space.${endpoint}`;
    const wrongMethod = await xrpcRequest(path);
    const noAuth = await xrpcRequest(path, { method: 'POST', payload: {} });
    const badToken = await xrpcRequest(path, {
      method: 'POST',
      token: 'invalid',
      payload: {},
    });
    if (
      wrongMethod.response.status !== 405 ||
      noAuth.body.error !== 'AuthenticationRequired' ||
      badToken.body.error !== 'InvalidToken'
    )
      throw new Error(`Space service guard failed: ${endpoint}`);
  }
  for (const [payload, code] of [
    [{}, 'InvalidSpaceUri'],
    [{ space: 'invalid' }, 'InvalidSpaceUri'],
    [{ space: spaceUri }, 'InvalidRequest'],
    [{ space: spaceUri, credentialKey: 'did:key:invalid' }, 'InvalidRequest'],
  ]) {
    const result = await xrpcRequest(
      '/xrpc/com.atproto.space.authorizeSpaceSync',
      { method: 'POST', payload },
    );
    if (result.response.status !== 400 || result.body.error !== code)
      throw new Error(
        `Space authorization guard failed: ${JSON.stringify(result.body)}`,
      );
  }
  // Account settings are protected by the shared session and CSRF policy.
  const profilePatch = (payload, csrfToken = aliceSession.csrfToken) =>
    accountRequest('/auth/account', {
      method: 'PATCH',
      cookie: aliceCookie,
      csrfToken,
      payload,
    });
  const anonymousProfile = await accountRequest('/auth/account', {
    method: 'PATCH',
    payload: { displayName: 'Alice' },
  });
  if (anonymousProfile.response.status !== 401)
    throw new Error('Anonymous profile update accepted');
  for (const [payload, csrf, status, code] of [
    [{ displayName: 'Alice' }, 'wrong-token', 403, 'CSRF_INVALID'],
    [{ displayName: '' }, undefined, 400, 'INVALID_DISPLAY_NAME'],
    [{ displayName: 'a'.repeat(81) }, undefined, 400, 'INVALID_DISPLAY_NAME'],
    [
      { displayName: 'Alice', handle: '../bad' },
      undefined,
      400,
      'INVALID_HANDLE',
    ],
    [
      { displayName: 'Alice', bio: 'a'.repeat(501) },
      undefined,
      400,
      'PROFILE_FIELD_TOO_LONG',
    ],
    [
      { displayName: 'Alice', websiteUrl: 'http://example.com' },
      undefined,
      400,
      'INVALID_WEBSITE_URL',
    ],
  ]) {
    const result = await profilePatch(payload, csrf);
    if (result.response.status !== status || result.body.code !== code)
      throw new Error(
        `Profile validation failed: ${code}: ${JSON.stringify(result.body)}`,
      );
  }
  const updatedProfile = await profilePatch({
    displayName: 'Alice Teste',
    bio: 'Perfil de teste',
    location: 'Brasil',
    websiteUrl: 'https://example.com/',
  });
  if (
    updatedProfile.response.status !== 200 ||
    updatedProfile.body.account?.displayName !== 'Alice Teste'
  )
    throw new Error(
      'Valid profile update failed: ' + JSON.stringify(updatedProfile.body),
    );
  for (const query of ['', 'a', 'a'.repeat(101)]) {
    const result = await accountRequest(
      '/social/search?' + new URLSearchParams({ q: query }),
    );
    if (result.response.status !== 400 || result.body.code !== 'INVALID_QUERY')
      throw new Error('Invalid social search accepted');
  }
  const searchProfile = await accountRequest(
    '/social/search?' + new URLSearchParams({ q: 'Alice Teste' }),
  );
  if (
    searchProfile.response.status !== 200 ||
    !searchProfile.body.people?.some((p) => p.id === aliceSession.account.id)
  )
    throw new Error(
      'Public account search failed: ' + JSON.stringify(searchProfile.body),
    );
  // Crawl hints must validate hosts and deduplicate without trusting remote data.
  for (const endpoint of ['requestCrawl', 'notifyOfUpdate']) {
    for (const hostname of [
      '127.0.0.1',
      'localhost',
      'https://example.com',
      'UPPER.example.com',
    ]) {
      const result = await xrpcRequest(`/xrpc/com.atproto.sync.${endpoint}`, {
        method: 'POST',
        payload: { hostname },
      });
      if (
        result.response.status !== 400 ||
        result.body.error !== 'InvalidRequest'
      )
        throw new Error(`Crawl accepted invalid hostname: ${hostname}`);
    }
    const result = await xrpcRequest(`/xrpc/com.atproto.sync.${endpoint}`, {
      method: 'POST',
      payload: { hostname: 'crawl-test.example.com' },
    });
    if (result.response.status !== 200)
      throw new Error(`Crawl hint failed: ${endpoint}`);
  }
  const crawlCleanup = spawnSync(
    command,
    [
      'exec',
      'wrangler',
      'd1',
      'execute',
      'DB',
      '--local',
      '--env',
      'local',
      '--persist-to',
      persistDirectory,
      '--json',
      '--command',
      "DELETE FROM atproto_crawl_hosts WHERE hostname='crawl-test.example.com' RETURNING hostname",
    ],
    { encoding: 'utf8' },
  );
  if (
    crawlCleanup.status !== 0 ||
    JSON.parse(crawlCleanup.stdout)[0]?.results?.length !== 1
  )
    throw new Error('Crawl hints were not deduplicated');
  for (const nsid of ['', 'invalid', '../bad']) {
    const result = await xrpcRequest(
      '/xrpc/com.atproto.lexicon.resolveLexicon?' +
        new URLSearchParams({ nsid }),
    );
    if (
      result.response.status !== 400 ||
      result.body.error !== 'InvalidRequest'
    )
      throw new Error(`Invalid lexicon accepted: ${nsid}`);
  }
  // Due jobs must recheck authorization at execution time.
  const runLocalSql = (sql) => {
    const result = spawnSync(
      command,
      [
        'exec',
        'wrangler',
        'd1',
        'execute',
        'DB',
        '--local',
        '--env',
        'local',
        '--persist-to',
        persistDirectory,
        '--json',
        '--command',
        sql,
      ],
      { encoding: 'utf8' },
    );
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout)[0].results;
  };
  const quoteSql = (value) => "'" + String(value).replaceAll("'", "''") + "'";
  const actorIdSql = quoteSql(adminSession.account.id);
  const target = runLocalSql(
    "SELECT atproto_did FROM forum_accounts WHERE status='active' AND atproto_did IS NOT NULL AND id<>" +
      actorIdSql +
      ' LIMIT 1',
  )[0];
  assert(target?.atproto_did);
  const targetDidSql = quoteSql(target.atproto_did);
  runLocalSql(`INSERT INTO ozone_scheduled_moderation(id,did,actor_id,actor_did,action_json,due_at)
    SELECT 'test-due-authorized', ${targetDidSql}, id, atproto_did,
      '{"$type":"tools.ozone.moderation.scheduleAction#takedown","comment":"Teste de execução"}',
      datetime('now','-1 minute') FROM forum_accounts WHERE id=${actorIdSql};
    INSERT INTO ozone_scheduled_moderation(id,did,actor_id,actor_did,action_json,due_at)
    VALUES ('test-due-forbidden',${targetDidSql},'missing','did:plc:missing',
      '{"$type":"tools.ozone.moderation.scheduleAction#takedown"}',datetime('now','-1 minute'));`);
  // Exercise the real cron entry point against local D1 and R2.
  const scheduledResponse = await fetch(
    `${baseUrl}/__scheduled?cron=*+*+*+*+*`,
  );
  if (!scheduledResponse.ok)
    throw new Error(`Scheduled event failed: ${scheduledResponse.status}`);
  const dueJobs = runLocalSql(
    "SELECT id,status,failure FROM ozone_scheduled_moderation WHERE id IN ('test-due-authorized','test-due-forbidden') ORDER BY id",
  );
  assert.equal(dueJobs.length, 2);
  assert.equal(dueJobs[0].status, 'executed', JSON.stringify(dueJobs));
  assert.equal(dueJobs[1].status, 'failed');
  assert.equal(dueJobs[1].failure, 'Forbidden');
  const garbage = spawnSync(
    command,
    [
      'exec',
      'wrangler',
      'd1',
      'execute',
      'DB',
      '--local',
      '--env',
      'local',
      '--persist-to',
      persistDirectory,
      '--json',
      '--command',
      "SELECT object_key FROM atproto_video_garbage WHERE object_key IN ('test-expired-object','test-future-object') ORDER BY object_key",
    ],
    { encoding: 'utf8' },
  );
  if (garbage.status !== 0)
    throw new Error(`Scheduled cleanup query failed: ${garbage.stderr}`);
  const remainingGarbage = JSON.parse(garbage.stdout)[0]?.results;
  if (
    remainingGarbage?.length !== 1 ||
    remainingGarbage[0].object_key !== 'test-future-object'
  ) {
    throw new Error(
      'Scheduled cleanup did not preserve only the unexpired object',
    );
  }
  process.stdout.write(
    'Local Worker, store catalog/checkout/RBAC, GraphQL guards, D1 migration/batch/idempotency, and R2 checks passed.\n',
  );
}

try {
  await main();
  await testWorkerPlc({
    coverage: coverageEnabled,
    saveProfile: saveWorkerProfile,
  });
  await testWorkerSpaceSync({
    coverage: coverageEnabled,
    saveProfile: saveWorkerProfile,
  });
  await testWorkerOAuth({
    coverage: coverageEnabled,
    saveProfile: saveWorkerProfile,
  });
  await testWorkerDelivery({
    coverage: coverageEnabled,
    saveProfile: saveWorkerProfile,
  });
  await testWorkerOutbound({
    coverage: coverageEnabled,
    saveProfile: saveWorkerProfile,
  });
  if (coverageEnabled) {
    await captureWorkerProfile();
    await mkdir('backend/target/coverage', { recursive: true });
    const merged = spawnSync(
      'llvm-profdata',
      [
        'merge',
        '-sparse',
        ...profiles,
        '-o',
        'backend/target/coverage/worker.profdata',
      ],
      { stdio: 'inherit' },
    );
    if (merged.error) throw merged.error;
    if (merged.status !== 0) throw new Error('Worker profile merge failed');
    process.stdout.write(
      `Worker coverage: ${profiles.length} snapshots merged.\n`,
    );
  }
} catch (error) {
  process.stderr.write(workerOutput + '\n');
  throw error;
} finally {
  stopWorker();
  if (worker.exitCode === null && worker.signalCode === null) {
    await new Promise((resolve) => {
      const timeout = setTimeout(resolve, 5_000);
      worker.once('close', () => {
        clearTimeout(timeout);
        resolve();
      });
    });
  }
  await rm(persistDirectory, { recursive: true, force: true });
  if (coverageDirectory)
    await rm(coverageDirectory, { recursive: true, force: true });
}

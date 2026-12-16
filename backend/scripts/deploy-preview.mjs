import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import process from 'node:process';
import { spawnSync } from 'node:child_process';
import { previewResourcesFor } from './preview-resources.mjs';

const accountId = process.env.CLOUDFLARE_ACCOUNT_ID;
const apiToken = process.env.CLOUDFLARE_API_TOKEN;
const pullRequestId = process.env.GITHUB_PR_NUMBER;
const wranglerCommand = process.env.WRANGLER_COMMAND;
if (!accountId || !apiToken || !/^\d+$/.test(pullRequestId ?? '')) {
  throw new Error(
    'Cloudflare credentials and a numeric GITHUB_PR_NUMBER are required.',
  );
}
if (!process.env.RESEND_API_KEY) {
  throw new Error(
    'RESEND_API_KEY is required to deploy the email-enabled API preview.',
  );
}
if (!process.env.SITE_ADMIN_EMAIL) {
  throw new Error(
    'SITE_ADMIN_EMAIL is required for the global site administrator role.',
  );
}

const {
  previewPrefix,
  databaseName,
  bucketName,
  workerName,
  rateLimitNamespaceId,
} = previewResourcesFor(pullRequestId);
const zoneName = 'baudeberries.com';
const routePattern = `api-preview.${zoneName}${previewPrefix}/*`;
const apiBaseUrl = `https://api-preview.${zoneName}${previewPrefix}`;
const tokenHeader = { Authorization: `Bearer ${apiToken}` };

async function cloudflare(path, init = {}) {
  const response = await fetch(`https://api.cloudflare.com/client/v4${path}`, {
    ...init,
    headers: {
      ...tokenHeader,
      'Content-Type': 'application/json',
      ...init.headers,
    },
  });
  const result = await response.json();
  if (!response.ok || !result.success) {
    throw new Error(
      `Cloudflare API failed (${response.status}): ${JSON.stringify(result.errors ?? [])}`,
    );
  }
  return result.result;
}

const zones = await cloudflare(`/zones?name=${zoneName}&status=active`);
const zone = zones.find((item) => item.name === zoneName);
if (!zone)
  throw new Error(`Cloudflare zone ${zoneName} is unavailable to this token.`);
const previewDnsName = `api-preview.${zoneName}`;
const records = await cloudflare(
  `/zones/${zone.id}/dns_records?name=${previewDnsName}`,
);
if (records.length === 0) {
  await cloudflare(`/zones/${zone.id}/dns_records`, {
    method: 'POST',
    body: JSON.stringify({
      type: 'CNAME',
      name: previewDnsName,
      content: zoneName,
      proxied: true,
      ttl: 1,
    }),
  });
} else if (records.some((record) => record.proxied !== true)) {
  throw new Error(
    `${previewDnsName} exists but is not proxied through Cloudflare.`,
  );
}

const databases = await cloudflare(`/accounts/${accountId}/d1/database`);
let database = databases.find((item) => item.name === databaseName);
if (!database) {
  const created = await cloudflare(`/accounts/${accountId}/d1/database`, {
    method: 'POST',
    body: JSON.stringify({ name: databaseName }),
  });
  database = created;
}

const bucketResponse = await cloudflare(`/accounts/${accountId}/r2/buckets`);
let bucket = bucketResponse.buckets?.find((item) => item.name === bucketName);
if (!bucket) {
  await cloudflare(`/accounts/${accountId}/r2/buckets`, {
    method: 'POST',
    body: JSON.stringify({ name: bucketName }),
  });
  bucket = { name: bucketName };
}

const tempDirectory = await mkdtemp(join(tmpdir(), 'bau-api-preview-'));
const configPath = join(tempDirectory, 'wrangler.jsonc');
const config = {
  name: workerName,
  main: resolve('backend/crates/api/build/index.js'),
  compatibility_date: '2026-12-07',
  workers_dev: false,
  upload_source_maps: true,
  routes: [{ pattern: routePattern, zone_name: zoneName }],
  vars: {
    APP_ENV: 'preview',
    PREVIEW_PATH_PREFIX: previewPrefix,
    ALLOWED_ORIGINS:
      'https://www.baudeberries.com,https://bau-de-berries-*-brunos-projects-3974b54d.vercel.app,https://bau-de-berries-social-*-brunos-projects-3974b54d.vercel.app,capacitor://localhost,https://localhost',
    AUTH_COOKIE_DOMAIN: 'baudeberries.com',
    PUBLIC_API_URL: apiBaseUrl,
    PUBLIC_SITE_URL: 'https://www.baudeberries.com',
    EMAIL_FROM: 'Baú de Berries <contato@baudeberries.com>',
  },
  d1_databases: [
    {
      binding: 'DB',
      database_name: database.name,
      database_id: database.uuid,
      migrations_dir: resolve('backend/migrations'),
    },
  ],
  r2_buckets: [{ binding: 'OBJECTS', bucket_name: bucket.name }],
  durable_objects: {
    bindings: [
      { name: 'ATPROTO_FIREHOSE', class_name: 'AtprotoFirehose' },
      { name: 'ATPROTO_RELAY', class_name: 'AtprotoRelayConsumer' },
    ],
  },
  migrations: [
    { tag: 'atproto-firehose-v1', new_sqlite_classes: ['AtprotoFirehose'] },
    { tag: 'atproto-relay-v1', new_sqlite_classes: ['AtprotoRelayConsumer'] },
  ],
  ratelimits: [
    {
      name: 'GRAPHQL_RATE_LIMITER',
      namespace_id: rateLimitNamespaceId,
      simple: { limit: 60, period: 60 },
    },
  ],
  observability: { enabled: true, head_sampling_rate: 0.1 },
};
await writeFile(configPath, JSON.stringify(config, null, 2));

function runWrangler(args, { input, config = configPath } = {}) {
  const executable = wranglerCommand ?? 'pnpm';
  const commandArgs = wranglerCommand ? [] : ['exec', 'wrangler'];
  const result = spawnSync(
    executable,
    [...commandArgs, ...args, '--config', config],
    {
      stdio: input === undefined ? 'inherit' : ['pipe', 'inherit', 'inherit'],
      input,
      env: process.env,
    },
  );
  if (result.error)
    throw new Error(
      `Could not start Wrangler command: ${result.error.message}`,
    );
  if (result.status !== 0)
    throw new Error(`wrangler ${args[0]} failed with status ${result.status}`);
}

try {
  runWrangler(['d1', 'migrations', 'apply', 'DB', '--remote']);
  const adminBootstrap = spawnSync(
    process.execPath,
    ['backend/scripts/bootstrap-site-admin.mjs'],
    {
      stdio: 'inherit',
      env: {
        ...process.env,
        CLOUDFLARE_D1_DATABASE_NAME: database.name,
      },
    },
  );
  if (adminBootstrap.error) throw adminBootstrap.error;
  if (adminBootstrap.status !== 0) {
    throw new Error(
      `Site administrator bootstrap failed with status ${adminBootstrap.status}.`,
    );
  }
  runWrangler(['deploy']);
  const fallbackEntryPath = join(tempDirectory, 'preview-not-found.mjs');
  await writeFile(
    fallbackEntryPath,
    `export default { async fetch() { return Response.json({ error: 'Preview API not found' }, { status: 404 }); } };`,
  );
  const fallbackConfigPath = join(tempDirectory, 'fallback.jsonc');
  await writeFile(
    fallbackConfigPath,
    JSON.stringify({
      name: 'bau-de-berries-api-preview-fallback',
      main: './preview-not-found.mjs',
      compatibility_date: '2026-12-07',
      workers_dev: false,
      routes: [{ pattern: `api-preview.${zoneName}/*`, zone_name: zoneName }],
    }),
  );
  runWrangler(['deploy'], { config: fallbackConfigPath });
  const runtimeSecrets = Object.fromEntries(
    [
      'GOOGLE_OAUTH_CLIENT_ID',
      'GOOGLE_OAUTH_CLIENT_SECRET',
      'GITHUB_OAUTH_CLIENT_ID',
      'GITHUB_OAUTH_CLIENT_SECRET',
      'RESEND_API_KEY',
      'SITE_ADMIN_EMAIL',
    ]
      .map((name) => [name, process.env[name]])
      .filter((entry) => Boolean(entry[1])),
  );
  if (Object.keys(runtimeSecrets).length > 0) {
    runWrangler(['secret', 'bulk'], { input: JSON.stringify(runtimeSecrets) });
  }
  console.log(`Preview API deployed for PR #${pullRequestId} at ${apiBaseUrl}`);
} finally {
  await rm(tempDirectory, { recursive: true, force: true });
}

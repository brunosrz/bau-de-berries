import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { resolveSocialApiUrl } from '@baudeberries/api-client/deployment';

const require = createRequire(import.meta.url);
const graphql = resolveSocialApiUrl({
  vercelEnvironment: process.env.VERCEL_ENV,
  pullRequestId: process.env.VERCEL_GIT_PULL_REQUEST_ID,
  configuredApiUrl: process.env.EXPO_PUBLIC_API_URL
    ? process.env.EXPO_PUBLIC_API_URL.replace(/\/graphql$/, '') + '/graphql'
    : undefined,
});
const env = {
  ...process.env,
  EXPO_PUBLIC_API_URL: graphql.replace(/\/graphql$/, ''),
};
const result = spawnSync(
  process.execPath,
  [
    require.resolve('expo/bin/cli'),
    'export',
    '--platform',
    'web',
    '--output-dir',
    'dist',
    '--max-workers',
    '4',
  ],
  { stdio: 'inherit', env },
);
if (result.status !== 0) process.exit(result.status ?? 1);
const seo = spawnSync(process.execPath, ['scripts/build-seo.mjs'], {
  stdio: 'inherit',
  env,
});
process.exit(seo.status ?? 1);

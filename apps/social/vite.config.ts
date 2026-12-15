import { defineConfig, loadEnv } from 'vite';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { tanstackStart } from '@tanstack/react-start/plugin/vite';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { nitro } from 'nitro/vite';
import process from 'node:process';
import { resolveSocialApiUrl } from '@baudeberries/api-client/deployment';

export default defineConfig(({ mode }) => {
  const envDirectory = resolve(
    fileURLToPath(new URL('../../', import.meta.url)),
  );
  const env = loadEnv(mode, envDirectory, '');
  const vercelEnvironment =
    process.env.VERCEL_ENV ??
    process.env.VITE_VERCEL_ENV ??
    env.VERCEL_ENV ??
    env.VITE_VERCEL_ENV;
  const previewId =
    process.env.VERCEL_GIT_PULL_REQUEST_ID ??
    process.env.VITE_VERCEL_GIT_PULL_REQUEST_ID ??
    env.VERCEL_GIT_PULL_REQUEST_ID ??
    env.VITE_VERCEL_GIT_PULL_REQUEST_ID;
  const apiUrl = resolveSocialApiUrl({
    vercelEnvironment,
    pullRequestId: previewId,
    configuredApiUrl: env.VITE_API_URL,
  });
  const branchHost = getVercelBranchHost(
    process.env.VERCEL_BRANCH_URL ?? env.VERCEL_BRANCH_URL,
  );
  const accountPreviewOrigin = branchHost
    ? pairPreviewHost(branchHost, 'site')
    : undefined;

  return {
    envDir: envDirectory,
    define: {
      'import.meta.env.VITE_API_URL': JSON.stringify(apiUrl),
      'import.meta.env.VITE_ACCOUNT_APP_ORIGIN':
        JSON.stringify(accountPreviewOrigin),
    },
    plugins: [
      paraglideVitePlugin({
        project: fileURLToPath(
          new URL('../../packages/i18n/project.inlang', import.meta.url),
        ),
        outdir: './src/paraglide',
        strategy: ['url', 'cookie', 'baseLocale'],
      }),
      tanstackStart({
        srcDirectory: 'src',
        router: { generatedRouteTree: 'routeTree.gen.ts' },
      }),
      nitro({ preset: 'vercel' }),
      tailwindcss(),
      react(),
    ],
  };
});

function getVercelBranchHost(value: string | undefined): string | null {
  if (!value) return null;
  try {
    return new URL(value.startsWith('http') ? value : `https://${value}`)
      .hostname;
  } catch {
    return null;
  }
}

function pairPreviewHost(
  host: string,
  target: 'site' | 'social',
): string | undefined {
  const suffix = '-brunos-projects-3974b54d.vercel.app';
  if (!host.endsWith(suffix)) return undefined;
  const sourcePrefix =
    target === 'social' ? 'bau-de-berries-git-' : 'bau-de-berries-social-git-';
  const targetPrefix =
    target === 'social' ? 'bau-de-berries-social-git-' : 'bau-de-berries-git-';
  if (host.startsWith(targetPrefix)) return `https://${host}`;
  if (!host.startsWith(sourcePrefix)) return undefined;
  return `https://${host.replace(sourcePrefix, targetPrefix)}`;
}

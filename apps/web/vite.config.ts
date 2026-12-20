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
  const capacitorBuild = mode === 'capacitor';
  const releaseBuild = mode === 'release';
  const appDirectory = fileURLToPath(new URL('.', import.meta.url));
  const capacitorOutput = resolve(appDirectory, '.output-capacitor');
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

  return {
    envDir: envDirectory,
    define: {
      'import.meta.env.VITE_API_URL': JSON.stringify(apiUrl),
      'import.meta.env.VITE_CAPACITOR_APP': JSON.stringify(
        capacitorBuild ? 'site' : '',
      ),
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
        ...(capacitorBuild
          ? {
              spa: {
                enabled: true,
                prerender: { outputPath: '/index.html', crawlLinks: false },
              },
            }
          : {}),
      }),
      nitro({
        preset: capacitorBuild
          ? 'static'
          : releaseBuild
            ? 'node-server'
            : 'vercel',
        ...(releaseBuild
          ? { output: { dir: resolve(appDirectory, '.output-release') } }
          : {}),
        ...(capacitorBuild
          ? { prerender: { routes: ['/'], crawlLinks: false } }
          : {}),
        ...(capacitorBuild
          ? {
              buildDir: resolve(appDirectory, 'node_modules/.nitro-capacitor'),
              output: {
                dir: capacitorOutput,
                serverDir: resolve(capacitorOutput, 'server'),
                publicDir: resolve(capacitorOutput, 'public'),
              },
            }
          : {}),
      }),
      tailwindcss(),
      react(),
    ],
  };
});

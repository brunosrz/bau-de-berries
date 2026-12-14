import { defineConfig, loadEnv } from 'vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import process from 'node:process';
import { resolveSocialApiUrl } from '@baudeberries/api-client/deployment';

export default defineConfig(({ mode }) => {
  const envDirectory = resolve(
    fileURLToPath(new URL('../../', import.meta.url)),
  );
  const env = loadEnv(mode, envDirectory, '');
  const vercelEnvironment = process.env.VERCEL_ENV ?? env.VERCEL_ENV;
  const previewId =
    process.env.VERCEL_GIT_PULL_REQUEST_ID ?? env.VERCEL_GIT_PULL_REQUEST_ID;
  const apiUrl = resolveSocialApiUrl({
    vercelEnvironment,
    pullRequestId: previewId,
    configuredApiUrl: env.VITE_API_URL,
  });
  return {
    envDir: envDirectory,
    define: { 'import.meta.env.VITE_API_URL': JSON.stringify(apiUrl) },
    plugins: [
      tailwindcss(),
      paraglideVitePlugin({
        project: fileURLToPath(
          new URL('../../packages/i18n/project.inlang', import.meta.url),
        ),
        outdir: './src/paraglide',
        strategy: ['cookie', 'baseLocale'],
      }),
      react(),
    ],
  };
});

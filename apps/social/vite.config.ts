import { defineConfig, loadEnv } from 'vite';
import react from '@vitejs/plugin-react';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { fileURLToPath } from 'node:url';
import { resolveSocialApiUrl } from '@baudeberries/api-client/deployment';

export default defineConfig(({ mode }) => {
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const env = loadEnv(mode, root, '');
  const deployment = process.env.VERCEL_ENV ?? env.VERCEL_ENV;
  const api = resolveSocialApiUrl({
    vercelEnvironment: deployment,
    pullRequestId:
      process.env.VERCEL_GIT_PULL_REQUEST_ID ?? env.VERCEL_GIT_PULL_REQUEST_ID,
    configuredApiUrl: env.VITE_API_URL,
  });
  return {
    envDir: root,
    define: { 'import.meta.env.VITE_SOCIAL_API_URL': JSON.stringify(api) },
    plugins: [
      paraglideVitePlugin({
        project: fileURLToPath(
          new URL('../../packages/i18n/project.inlang', import.meta.url),
        ),
        outdir: './src/paraglide',
        outputStructure: 'message-modules',
        strategy: ['cookie', 'baseLocale'],
      }),
      react(),
    ],
  };
});

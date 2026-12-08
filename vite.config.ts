import { defineConfig, loadEnv } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { tanstackStart } from '@tanstack/react-start/plugin/vite';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { nitro } from 'nitro/vite';
import process from 'node:process';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '');
  const vercelEnvironment = process.env.VERCEL_ENV ?? env.VERCEL_ENV;
  const previewId =
    process.env.VERCEL_GIT_PULL_REQUEST_ID ?? env.VERCEL_GIT_PULL_REQUEST_ID;
  const apiUrl =
    vercelEnvironment === 'preview' && previewId
      ? `https://api-preview.baudeberries.com/pr-${previewId}/graphql`
      : vercelEnvironment === 'production'
        ? 'https://api.baudeberries.com/graphql'
        : (env.VITE_API_URL ?? 'http://localhost:8787/graphql');

  return {
    define: { 'import.meta.env.VITE_API_URL': JSON.stringify(apiUrl) },
    plugins: [
      paraglideVitePlugin({
        project: './project.inlang',
        outdir: './src/paraglide',
        strategy: ['url', 'cookie', 'baseLocale'],
      }),
      tanstackStart({ srcDirectory: 'src' }),
      nitro({ preset: 'vercel' }),
      tailwindcss(),
      react(),
    ],
  };
});

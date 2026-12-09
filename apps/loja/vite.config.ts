import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { fileURLToPath } from 'node:url';

export default defineConfig({
  plugins: [
    paraglideVitePlugin({
      project: fileURLToPath(
        new URL('../../packages/i18n/project.inlang', import.meta.url),
      ),
      outdir: './src/paraglide',
      strategy: ['url', 'cookie', 'baseLocale'],
    }),
    tailwindcss(),
    react(),
  ],
});

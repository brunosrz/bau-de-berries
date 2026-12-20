import { readFileSync } from 'node:fs';
import { defineConfig } from '@lingui/cli';

export default defineConfig({
  sourceLocale: 'en',
  locales: JSON.parse(
    readFileSync(
      new URL('../../packages/i18n/lingui/locales.json', import.meta.url),
      'utf8',
    ),
  ) as string[],
  catalogs: [
    {
      path: '<rootDir>/../../packages/i18n/lingui/locales/{locale}/messages',
      include: ['src'],
    },
  ],
  compileNamespace: 'ts',
});

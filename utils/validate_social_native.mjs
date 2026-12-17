// Valida a configuração que Expo e Metro realmente carregam.
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const app = fileURLToPath(new URL('../apps/social/', import.meta.url));
const require = createRequire(
  new URL('../apps/social/package.json', import.meta.url),
);
const result = spawnSync(
  process.execPath,
  [require.resolve('expo/bin/cli'), 'config', '--type', 'public', '--json'],
  {
    cwd: app,
    encoding: 'utf8',
  },
);
if (result.status !== 0)
  throw new Error(result.stderr || 'Falha ao carregar Expo');
const expo = JSON.parse(result.stdout);
assert.equal(expo.scheme, 'baudeberries-social');
assert.equal(expo.ios.bundleIdentifier, 'com.baudeberries.social');
assert.equal(expo.android.package, 'com.baudeberries.social');
const metro = require('./metro.config.cjs');
assert.ok(
  metro.resolver && metro.transformer && metro.projectRoot,
  'Configuração Metro inválida',
);
const manifest = require('./package.json');
assert.equal(manifest.main, 'index.ts');
assert.equal(
  manifest.dependencies.react,
  manifest.dependencies['react-dom'],
  'React e React DOM devem ter a mesma versão',
);
assert.equal(
  require('react/package.json').version,
  require('react-dom/package.json').version,
  'Instale versões compatíveis de React e React DOM',
);
console.log('Expo, Metro e entradas nativas validados.');

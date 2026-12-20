import test from 'node:test';
import assert from 'node:assert/strict';
import { socialBrandHead } from '../scripts/seo-brand.mjs';

test('publica os ícones e as cores do Baú para os dois modos', () => {
  assert.match(socialBrandHead, /rel="icon".*favicon-32x32\.png/);
  assert.match(socialBrandHead, /apple-touch-icon/);
  assert.match(socialBrandHead, /prefers-color-scheme: dark/);
  assert.match(socialBrandHead, /prefers-color-scheme: light/);
  assert.doesNotMatch(socialBrandHead, /bluesky/i);
});

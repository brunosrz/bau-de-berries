import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile, access } from 'node:fs/promises';
import { resolveMessageLocale } from './src/index.ts';

const root = new URL('./lingui/', import.meta.url);
test('todos os catálogos compartilhados têm fontes e mensagens compiladas', async () => {
  const locales = JSON.parse(
    await readFile(new URL('locales.json', root), 'utf8'),
  );
  assert.equal(new Set(locales).size, locales.length);
  for (const locale of locales) {
    await access(new URL('locales/' + locale + '/messages.po', root));
    await access(new URL('locales/' + locale + '/messages.ts', root));
  }
  for (const locale of ['pt-BR', 'pt-PT', 'en', 'es'])
    assert.ok(locales.includes(locale));
});

test('variantes regionais usam o catálogo compartilhado correspondente', () => {
  for (const [input, expected] of [
    ['pt-BR', 'pt'],
    ['pt-PT', 'pt'],
    ['es_MX', 'es'],
    ['EN-us', 'en'],
    ['fr-CA', 'en'],
    [null, 'en'],
    ['', 'en'],
  ]) {
    assert.equal(resolveMessageLocale(input), expected);
  }
});

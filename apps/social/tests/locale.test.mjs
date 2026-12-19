import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { languageNames, localizedPath, withoutLocale } from '../web/locale.ts';

test('navegação preserva a página ao trocar de idioma', () => {
  assert.equal(localizedPath('/en/profile/abc', 'es'), '/es/profile/abc');
  assert.equal(localizedPath('/es/search?q=jogos', 'pt'), '/search?q=jogos');
  assert.equal(localizedPath('/', 'en'), '/en');
  assert.equal(withoutLocale('/es'), '/');
  assert.equal(withoutLocale('/settings'), '/settings');
  assert.equal(withoutLocale('/escola'), '/escola');
});

test('todos os idiomas têm as mesmas mensagens e nomes no seletor', async () => {
  const read = async (locale) =>
    JSON.parse(
      await readFile(
        new URL(
          '../../../packages/i18n/messages/' + locale + '.json',
          import.meta.url,
        ),
        'utf8',
      ),
    );
  const pt = await read('pt');
  for (const locale of ['pt', 'en', 'es']) {
    const messages = await read(locale);
    assert.ok(languageNames[locale]);
    assert.deepEqual(Object.keys(messages).sort(), Object.keys(pt).sort());
    for (const key of Object.keys(pt)) {
      assert.equal(typeof messages[key], 'string', key);
      assert.deepEqual(
        (messages[key].match(/\{[^{}]+\}/g) ?? []).sort(),
        (pt[key].match(/\{[^{}]+\}/g) ?? []).sort(),
        key,
      );
    }
  }
});

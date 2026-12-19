import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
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

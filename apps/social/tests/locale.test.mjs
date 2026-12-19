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

test('todos os idiomas do seletor possuem ativação web e nativa', async () => {
  const readSource = (path) => readFile(new URL(path, import.meta.url), 'utf8');
  const languages = await readSource('../src/locale/languages.ts');
  const enumeration = languages.match(
    /export enum AppLanguage \{([\s\S]*?)\n\}/,
  )?.[1];
  assert.ok(enumeration);
  const entries = [...enumeration.matchAll(/(\w+)\s*=\s*'([^']+)'/g)];
  const catalogs = JSON.parse(
    await readSource('../../../packages/i18n/lingui/locales.json'),
  );
  const web = await readSource('../src/locale/i18n.web.ts');
  const native = await readSource('../src/locale/i18n.ts');
  for (const [, member, locale] of entries) {
    assert.ok(languages.includes('code2: AppLanguage.' + member + ','), member);
    if (member === 'en') {
      assert.match(web, /default:[\s\S]*?@baudeberries\/i18n\/lingui\/en`/);
      assert.match(
        native,
        /messages as messagesEn\} from '@baudeberries\/i18n\/lingui\/en'/,
      );
      continue;
    }
    assert.ok(
      web.includes('case AppLanguage.' + member + ':'),
      'web: ' + member,
    );
    assert.ok(
      native.includes('case AppLanguage.' + member + ':'),
      'nativo: ' + member,
    );
    const catalog =
      {
        'zh-Hans-CN': 'zh-CN',
        'zh-Hant-HK': 'zh-HK',
        'zh-Hant-TW': 'zh-TW',
      }[locale] ?? locale;
    assert.ok(catalogs.includes(catalog), 'catálogo: ' + locale);
    assert.ok(
      web.includes('@baudeberries/i18n/lingui/' + catalog),
      'web: ' + catalog,
    );
    assert.ok(
      native.includes('@baudeberries/i18n/lingui/' + catalog),
      'nativo: ' + catalog,
    );
  }
});

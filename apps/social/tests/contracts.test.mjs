import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';

const require = createRequire(
  new URL('../../../packages/types/package.json', import.meta.url),
);
const { buildSchema, parse, validate, getOperationAST } = require('graphql');
const read = (path) => readFile(new URL(path, import.meta.url), 'utf8');

test('operações sociais correspondem ao schema Rust', async () => {
  const schema = buildSchema(await read('../../../backend/schema.graphql'));
  const document = parse(
    (await read(
      '../../../packages/api-client/src/graphql/social/feed.graphql',
    )) +
      '\n' +
      (await read(
        '../../../packages/api-client/src/graphql/social/community.graphql',
      )),
  );
  assert.deepEqual(
    validate(schema, document).map((error) => error.message),
    [],
  );
  for (const name of [
    'SocialFeed',
    'SocialSession',
    'SocialChat',
    'SocialGraph',
    'SocialRepository',
    'SocialNotificationPreferences',
    'SocialPreferences',
    'SocialProfile',
    'SocialSearch',
    'SocialPost',
    'SocialComments',
    'SocialNotifications',
    'SocialCreatePost',
    'SocialDeletePost',
    'SocialCreateComment',
    'SocialInteraction',
    'SocialRelationship',
  ]) {
    assert.ok(getOperationAST(document, name), name);
  }
});

test('traduções sociais estão presentes nos dois idiomas', async () => {
  const pt = JSON.parse(await read('../../../packages/i18n/messages/pt.json'));
  const en = JSON.parse(await read('../../../packages/i18n/messages/en.json'));
  for (const key of Object.keys(pt).filter((key) =>
    key.startsWith('social_'),
  )) {
    assert.equal(typeof en[key], 'string', key);
    assert.ok(pt[key].length && en[key].length, key);
  }
});

test('banners e imagens sociais existem para cada página e idioma', async () => {
  for (const page of ['home', 'profile', 'search', 'notifications']) {
    for (const locale of ['pt', 'en']) {
      const png = await readFile(
        new URL(
          '../public/banners/' + page + '-' + locale + '.png',
          import.meta.url,
        ),
      );
      assert.equal(png.subarray(1, 4).toString(), 'PNG');
    }
  }
});

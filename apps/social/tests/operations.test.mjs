import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { selectGraphqlOperation } from '../../../packages/api-client/src/graphql/select-operation.ts';

const require = createRequire(
  new URL('../../../packages/types/package.json', import.meta.url),
);
const { parse, buildSchema, validate } = require('graphql');
const read = (path) => readFile(new URL(path, import.meta.url), 'utf8');

test('cada operação enviada contém somente seus próprios fragmentos e respeita o schema', async () => {
  const documents =
    (await read(
      '../../../packages/api-client/src/graphql/social/feed.graphql',
    )) +
    '\n' +
    (await read(
      '../../../packages/api-client/src/graphql/social/community.graphql',
    ));
  const schema = buildSchema(await read('../../../backend/schema.graphql'));
  const names = parse(documents)
    .definitions.filter(
      (definition) => definition.kind === 'OperationDefinition',
    )
    .map((definition) => definition.name.value);
  for (const name of names) {
    const document = parse(selectGraphqlOperation(documents, name));
    assert.equal(
      document.definitions.filter((d) => d.kind === 'OperationDefinition')
        .length,
      1,
    );
    assert.deepEqual(
      validate(schema, document).map((error) => error.message),
      [],
      name,
    );
  }
  assert.throws(() => selectGraphqlOperation(documents, 'Missing'));
});

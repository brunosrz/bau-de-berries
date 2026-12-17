// Gera documentos Metro a partir dos mesmos contratos GraphQL usados na web.
import { readFile, writeFile } from 'node:fs/promises';
import { selectGraphqlOperation } from '../packages/api-client/src/graphql/select-operation.ts';

const root = new URL('../', import.meta.url);
const files = ['feed.graphql', 'community.graphql'];
const documents = (
  await Promise.all(
    files.map((file) =>
      readFile(
        new URL('packages/api-client/src/graphql/social/' + file, root),
        'utf8',
      ),
    ),
  )
).join('\n');
const names = [...documents.matchAll(/^(?:query|mutation)\s+(\w+)/gm)].map(
  (match) => match[1],
);
const operations = Object.fromEntries(
  names.map((name) => [name, selectGraphqlOperation(documents, name)]),
);
const output =
  '// Gerado por utils/generate_social_native_operations.mjs.\nexport const operations = ' +
  JSON.stringify(operations, null, 2) +
  ' as const;\n';
const destination = new URL('apps/social/native/operations.generated.ts', root);
if (process.argv.includes('--check')) {
  if ((await readFile(destination, 'utf8')) !== output) {
    console.error('Operações nativas desatualizadas. Execute o gerador.');
    process.exitCode = 1;
  }
} else await writeFile(destination, output);

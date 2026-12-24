import {
  readFile,
  readdir,
  writeFile,
  mkdir,
  copyFile,
} from 'node:fs/promises';
import { join } from 'node:path';
import { releaseAssets, sha256 } from './release-contract.mjs';

const [input, output, expectedTree, runId, head] = process.argv.slice(2);
if (
  !input ||
  !output ||
  !/^[0-9a-f]{40}$/.test(expectedTree) ||
  !/^\d+$/.test(runId) ||
  !/^[0-9a-f]{40}$/.test(head)
) {
  throw new Error('Parâmetros de promoção inválidos');
}
const sums = [];
await mkdir(output, { recursive: true });
for (const [target, names] of Object.entries(releaseAssets)) {
  const dir = join(input, 'release-' + target);
  const manifest = JSON.parse(
    await readFile(join(dir, 'release-manifest.json'), 'utf8'),
  );
  if (
    manifest.target !== target ||
    manifest.tree !== expectedTree ||
    String(manifest.runId) !== runId ||
    manifest.head !== head ||
    JSON.stringify(manifest.assets?.map((a) => a.name)) !==
      JSON.stringify(names)
  ) {
    throw new Error('Proveniência inválida para ' + target);
  }
  const entries = await readdir(dir);
  if (
    entries.some(
      (name) => name !== 'release-manifest.json' && !names.includes(name),
    )
  ) {
    throw new Error('Arquivos inesperados em ' + target);
  }
  for (const asset of manifest.assets) {
    const path = join(dir, asset.name);
    if ((await sha256(path)) !== asset.sha256)
      throw new Error('Checksum inválido: ' + asset.name);
    await copyFile(path, join(output, asset.name));
    sums.push(asset.sha256 + '  ' + asset.name);
  }
}
await writeFile(join(output, 'SHA256SUMS.txt'), sums.join('\n') + '\n');
await writeFile(
  join(output, 'provenance.json'),
  JSON.stringify(
    {
      tree: expectedTree,
      runId,
      head,
      verifiedAt: new Date().toISOString(),
    },
    null,
    2,
  ),
);

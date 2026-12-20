import { execFileSync } from 'node:child_process';
import { copyFile, mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { releaseAssets, sha256 } from './release-contract.mjs';

const [target, ...files] = process.argv.slice(2);
const names = releaseAssets[target];
if (!names || files.length !== names.length)
  throw new Error('Alvo ou quantidade de arquivos inválida');
const out = 'release-out';
await mkdir(out, { recursive: true });
const assets = [];
for (const [index, source] of files.entries()) {
  const name = names[index];
  const destination = join(out, name);
  await copyFile(source, destination);
  assets.push({ name, sha256: await sha256(destination) });
}
const tree = execFileSync('git', ['rev-parse', 'HEAD^{tree}'], {
  encoding: 'utf8',
}).trim();
await writeFile(
  join(out, 'release-manifest.json'),
  JSON.stringify(
    {
      target,
      tree,
      runId: process.env.GITHUB_RUN_ID,
      head: process.env.PR_HEAD_SHA,
      assets,
    },
    null,
    2,
  ),
);

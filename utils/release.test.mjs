import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, rm, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { releaseAssets, sha256 } from './release-contract.mjs';

test('promoção exige todos os alvos, a árvore correta e checksums válidos', async () => {
  const root = await mkdtemp(join(tmpdir(), 'bau-release-test-'));
  const input = join(root, 'input');
  const output = join(root, 'output');
  const tree = 'a'.repeat(40);
  const head = 'b'.repeat(40);
  const verify = () =>
    spawnSync(
      process.execPath,
      ['utils/verify-release.mjs', input, output, tree, '123', head],
      { encoding: 'utf8' },
    );
  try {
    for (const [target, names] of Object.entries(releaseAssets)) {
      const dir = join(input, 'release-' + target);
      await mkdir(dir, { recursive: true });
      const assets = [];
      for (const name of names) {
        await writeFile(join(dir, name), target);
        assets.push({ name, sha256: await sha256(join(dir, name)) });
      }
      await writeFile(
        join(dir, 'release-manifest.json'),
        JSON.stringify({ target, tree, head, runId: '123', assets }),
      );
    }
    assert.equal(verify().status, 0);
    assert.match(
      await readFile(join(output, 'SHA256SUMS.txt'), 'utf8'),
      /baudeberries-desktop-linux/,
    );
    const first = join(input, 'release-web', releaseAssets.web[0]);
    await writeFile(first, 'alterado');
    assert.notEqual(verify().status, 0);
    await writeFile(first, 'web');
    const manifest = join(input, 'release-web', 'release-manifest.json');
    const data = JSON.parse(await readFile(manifest, 'utf8'));
    data.tree = 'c'.repeat(40);
    await writeFile(manifest, JSON.stringify(data));
    assert.notEqual(verify().status, 0);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

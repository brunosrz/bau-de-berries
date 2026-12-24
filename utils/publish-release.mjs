import { execFileSync, spawnSync } from 'node:child_process';
import { readdir } from 'node:fs/promises';
import { join } from 'node:path';

const {
  PR_NUMBER: pr,
  MERGE_SHA: merge,
  HEAD_SHA: head,
  RELEASE_DIR: dir,
  GITHUB_REPOSITORY: repo,
} = process.env;
if (
  !/^\d+$/.test(pr ?? '') ||
  !/^[0-9a-f]{40}$/.test(merge ?? '') ||
  !/^[0-9a-f]{40}$/.test(head ?? '') ||
  !dir ||
  !repo
)
  throw new Error('Parâmetros inválidos');
function gh(args) {
  return execFileSync('gh', args, {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  }).trim();
}
const tag = 'pr-' + pr;
const ref = spawnSync('gh', ['api', 'repos/' + repo + '/git/ref/tags/' + tag], {
  encoding: 'utf8',
});
if (ref.status !== 0) {
  gh([
    'api',
    '--method',
    'POST',
    'repos/' + repo + '/git/refs',
    '-f',
    'ref=refs/tags/' + tag,
    '-f',
    'sha=' + merge,
  ]);
}
const tagged = gh(['api', 'repos/' + repo + '/commits/' + tag, '--jq', '.sha']);
if (tagged !== merge) throw new Error('Tag existente aponta para outro commit');
const existing = spawnSync(
  'gh',
  ['release', 'view', tag, '--json', 'isDraft,tagName'],
  { encoding: 'utf8' },
);
if (existing.status === 0) {
  const release = JSON.parse(existing.stdout);
  if (!release.isDraft) {
    console.log('Release já publicada: ' + tag);
    process.exit(0);
  }
} else {
  const notes =
    'Distribuições do PR #' +
    pr +
    '.\n\nCommit integrado: ' +
    merge +
    '\nCommit do PR: ' +
    head +
    '\n\nOs pacotes Android e iOS estão sem assinatura de distribuição. Consulte SHA256SUMS.txt e provenance.json.';
  gh([
    'release',
    'create',
    tag,
    '--draft',
    '--target',
    merge,
    '--title',
    'Baú de Berries · PR #' + pr,
    '--notes',
    notes,
  ]);
}
const files = (await readdir(dir)).map((name) => join(dir, name));
gh(['release', 'upload', tag, ...files, '--clobber']);
gh(['release', 'edit', tag, '--draft=false']);
console.log('Release publicada: ' + tag);

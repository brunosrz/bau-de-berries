import { appendFile } from 'node:fs/promises';
import { setTimeout as sleep } from 'node:timers/promises';

const repo = process.env.GITHUB_REPOSITORY;
const number = process.env.PR_NUMBER;
const token = process.env.GH_TOKEN;
if (!repo || !token || !/^\d+$/.test(number ?? ''))
  throw new Error('Parâmetros inválidos');

async function api(path) {
  const response = await fetch('https://api.github.com/repos/' + repo + path, {
    headers: {
      Authorization: 'Bearer ' + token,
      Accept: 'application/vnd.github+json',
      'X-GitHub-Api-Version': '2022-11-28',
    },
  });
  if (!response.ok)
    throw new Error('GitHub API: ' + response.status + ' ' + path);
  return response.json();
}

const pr = await api('/pulls/' + number);
if (
  !pr.merged_at ||
  !['main', 'master'].includes(pr.base.ref) ||
  !pr.merge_commit_sha
) {
  throw new Error('O PR precisa estar integrado em main ou master');
}
const head = pr.head.sha;
const merge = pr.merge_commit_sha;
const commit = await api('/git/commits/' + merge);
const deadline = Date.now() + 90 * 60 * 1000;
async function successfulRun(workflow) {
  while (Date.now() < deadline) {
    const data = await api(
      '/actions/workflows/' +
        workflow +
        '/runs?event=pull_request&head_sha=' +
        head +
        '&per_page=100',
    );
    const runs = data.workflow_runs
      .filter(
        (run) =>
          run.head_sha === head &&
          run.event === 'pull_request' &&
          run.head_branch === pr.head.ref &&
          run.head_repository?.full_name === pr.head.repo?.full_name &&
          (!run.pull_requests?.length ||
            run.pull_requests.some((p) => p.number === Number(number))),
      )
      .sort(
        (a, b) => b.run_number - a.run_number || b.run_attempt - a.run_attempt,
      );
    const run = runs[0];
    if (run?.status === 'completed') {
      if (run.conclusion !== 'success')
        throw new Error(workflow + ' terminou com ' + run.conclusion);
      return run.id;
    }
    console.log('Aguardando ' + workflow);
    await sleep(30000);
  }
  throw new Error('Tempo esgotado aguardando ' + workflow);
}
await successfulRun('ci.yml');
const run = await successfulRun('release-build.yml');
const outputs = { pr: number, head, merge, tree: commit.tree.sha, run };
for (const value of Object.values(outputs)) {
  if (!/^[0-9a-f]+$/.test(String(value))) throw new Error('Saída inválida');
}
await appendFile(
  process.env.GITHUB_OUTPUT,
  Object.entries(outputs)
    .map(([k, v]) => k + '=' + v)
    .join('\n') + '\n',
);

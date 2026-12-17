// Teste de ponta a ponta com Firefox instalado e recursos locais isolados.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdtemp, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { createServer } from 'node:net';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const temp = await mkdtemp(resolve(tmpdir(), 'bau-social-e2e-'));
const processes = [];
let socket;
let logs = '';
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
async function port() {
  const server = createServer();
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const address = server.address();
  await new Promise((done) => server.close(done));
  return address.port;
}
function start(command, args, options = {}) {
  const proc = spawn(command, args, { cwd: root, detached: true, ...options });
  processes.push(proc);
  for (const stream of [proc.stdout, proc.stderr])
    stream?.on('data', (chunk) => {
      logs = (logs + chunk).slice(-16000);
    });
  proc.on('error', (error) => {
    logs += String(error);
  });
  return proc;
}
async function ready(url) {
  for (let i = 0; i < 120; i++) {
    try {
      await fetch(url);
      return;
    } catch {
      await sleep(250);
    }
  }
  throw new Error('Serviço indisponível: ' + url + '\n' + logs);
}
function connect(url) {
  return new Promise((done, reject) => {
    socket = new WebSocket(url);
    const pending = new Map();
    let sequence = 0;
    socket.onopen = () =>
      done(
        (method, params = {}) =>
          new Promise((resolve, reject) => {
            const id = ++sequence;
            const timeout = setTimeout(() => {
              pending.delete(id);
              reject(new Error('Tempo esgotado: ' + method));
            }, 15000);
            pending.set(id, { resolve, reject, timeout });
            socket.send(JSON.stringify({ id, method, params }));
          }),
      );
    socket.onerror = reject;
    socket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      const item = pending.get(message.id);
      if (!item) return;
      clearTimeout(item.timeout);
      pending.delete(message.id);
      if (message.type === 'error')
        item.reject(new Error(JSON.stringify(message)));
      else item.resolve(message.result);
    };
  });
}

try {
  if (process.env.BAU_E2E_SKIP_BUILD !== '1') {
    const build = spawnSync(
      'worker-build',
      ['--dev', '--no-opt', 'backend/crates/api'],
      {
        cwd: root,
        stdio: 'inherit',
      },
    );
    if (build.status !== 0)
      throw new Error(
        'Falha ao compilar o Worker: ' + (build.error || build.status),
      );
  }
  const webPort = await port(),
    apiPort = await port(),
    firefoxPort = await port();
  const site = 'http://localhost:' + webPort;
  const api = 'http://localhost:' + apiPort;
  const config = resolve(temp, 'wrangler.toml');
  await writeFile(
    config,
    `name = "bau-social-e2e"
main = "${root}/backend/crates/api/build/index.js"
compatibility_date = "2026-12-07"
[vars]
APP_ENV = "local"
ALLOWED_ORIGINS = "${site}"
AUTH_COOKIE_DOMAIN = ""
PUBLIC_API_URL = "${api}"
PUBLIC_SITE_URL = "${site}"
[[d1_databases]]
binding = "DB"
database_name = "bau-de-berries-local"
database_id = "00000000-0000-0000-0000-000000000000"
migrations_dir = "${root}/backend/migrations"
[[r2_buckets]]
binding = "OBJECTS"
bucket_name = "bau-de-berries-local"
`,
  );
  const wrangler = resolve(root, 'node_modules/wrangler/bin/wrangler.js');
  const migration = spawnSync(
    process.execPath,
    [
      wrangler,
      'd1',
      'migrations',
      'apply',
      'DB',
      '--local',
      '--config',
      config,
    ],
    {
      cwd: temp,
      stdio: 'ignore',
      env: { ...process.env, CI: 'true', WRANGLER_HIDE_BANNER: 'true' },
    },
  );
  if (migration.status !== 0)
    throw new Error(
      'Falha nas migrações locais: ' + (migration.error || migration.status),
    );
  start(
    process.execPath,
    [
      wrangler,
      'dev',
      '--no-bundle',
      '--port',
      String(apiPort),
      '--config',
      config,
    ],
    { cwd: temp },
  );
  await ready(api);
  start(
    process.execPath,
    [
      resolve(root, 'apps/social/node_modules/vite/bin/vite.js'),
      '--host',
      'localhost',
      '--port',
      String(webPort),
      '--strictPort',
      '--force',
    ],
    {
      cwd: resolve(root, 'apps/social'),
      env: { ...process.env, VITE_API_URL: api + '/graphql' },
    },
  );
  await ready(site);
  const profile = resolve(temp, 'firefox');
  await import('node:fs/promises').then(({ mkdir }) => mkdir(profile));
  start(process.env.FIREFOX_BIN || 'firefox', [
    '--headless',
    '--no-remote',
    '--profile',
    profile,
    '--remote-debugging-port',
    String(firefoxPort),
    'about:blank',
  ]);
  await ready('http://127.0.0.1:' + firefoxPort);
  const send = await connect('ws://127.0.0.1:' + firefoxPort + '/session');
  await send('session.new', { capabilities: {} });
  const tree = await send('browsingContext.getTree');
  const context = tree.contexts[0].context;
  const navigate = (url) =>
    send('browsingContext.navigate', { context, url, wait: 'complete' });
  async function evaluate(expression) {
    const result = await send('script.evaluate', {
      expression,
      target: { context },
      awaitPromise: true,
    });
    if (result.type === 'exception')
      throw new Error(JSON.stringify(result.exceptionDetails));
    return result.result.value;
  }
  async function until(expression) {
    for (let i = 0; i < 80; i++) {
      if (await evaluate(expression)) return;
      await sleep(150);
    }
    throw new Error(
      'Condição não satisfeita: ' +
        expression +
        '\n' +
        (await evaluate('document.body.innerText')),
    );
  }
  const click = (selector) =>
    evaluate(
      'document.querySelector(' + JSON.stringify(selector) + ').click()',
    );
  const fill = (selector, value) =>
    evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)});
    const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto, 'value').set.call(el, ${JSON.stringify(value)});
    el.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  const login = (account) =>
    evaluate(`fetch(${JSON.stringify(api + '/__local/test-session')}, {
    method: 'POST', credentials: 'include', headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({account: ${JSON.stringify(account)}})
  }).then(r => r.ok)`);

  await navigate(site);
  await until("!!document.querySelector('.tabs')");
  await until("!!document.querySelector('.notice')");
  assert.equal(await login('alice'), true);
  await send('browsingContext.reload', { context, wait: 'complete' });
  await until("!!document.querySelector('.composer')");
  await fill('.composer input:not([type=file])', 'Projeto de teste E2E');
  await fill(
    '.composer textarea',
    'Conteúdo de teste https://www.youtube.com/live/MB6wjOV0EDI',
  );
  const fileInput = await send('script.evaluate', {
    expression: "document.querySelector('.composer input[type=file]')",
    target: { context },
    awaitPromise: true,
  });
  await send('input.setFiles', {
    context,
    element: { sharedId: fileInput.result.sharedId },
    files: [resolve(root, 'apps/social/public/favicon-32x32.png')],
  });
  await until(
    "document.querySelector('.composer textarea').value.includes('![')",
  );
  await click('.composer button.primary');
  await until("document.body.innerText.includes('Projeto de teste E2E')");
  assert.equal(
    await evaluate("document.querySelector('.composer textarea').value"),
    '',
  );
  await until("document.querySelector('.markdown img')?.naturalWidth > 0");
  await until("!!document.querySelector('.video button')");
  await click('.video button');
  await until("!!document.querySelector('.video iframe')");
  await evaluate("document.querySelectorAll('.post button.action')[0].click()");
  await until(
    "document.querySelectorAll('.post button.action')[0]?.getAttribute('aria-pressed') === 'true'",
  );
  await evaluate("document.querySelectorAll('.post button.action')[0].click()");
  await until(
    "document.querySelectorAll('.post button.action')[0]?.getAttribute('aria-pressed') === 'false'",
  );
  await evaluate("document.querySelectorAll('.post button.action')[1].click()");
  await until(
    "document.querySelectorAll('.post button.action')[1]?.getAttribute('aria-pressed') === 'true'",
  );
  await evaluate("document.querySelectorAll('.post button.action')[2].click()");
  await until(
    "document.querySelectorAll('.post button.action')[2]?.getAttribute('aria-pressed') === 'true'",
  );
  await click('a[href="/saved"]');
  await until("document.body.innerText.includes('Projeto de teste E2E')");
  await click('a[href="/"]');
  await until("!!document.querySelector('.post .post-title')");
  await click('.post .post-title');
  await until("!!document.querySelector('.reply-form')");
  await fill('.reply-form textarea', 'Comentário E2E');
  await click('.reply-form button');
  await until("document.body.innerText.includes('Comentário E2E')");
  await navigate(site + '/search');
  await until("!!document.querySelector('.search input')");
  await fill('.search input', 'Projeto de teste E2E');
  await evaluate("document.querySelector('.search').requestSubmit()");
  await until("document.body.innerText.includes('Projeto de teste E2E')");
  assert.equal(await login('bob'), true);
  // As mutações usam a mesma sessão e a mesma autorização dos outros apps.
  const graphql = (document, variables = {}) =>
    evaluate(`(async () => {
    const send = async (query, variables, csrf) => (await fetch(${JSON.stringify(api + '/graphql')}, {
      method: 'POST', credentials: 'include',
      headers: { 'Content-Type': 'application/json', ...(csrf ? { 'X-CSRF-Token': csrf } : {}) },
      body: JSON.stringify({ query, variables })
    })).json();
    const session = await send('query { accountSession { csrfToken } }');
    const result = await send(${JSON.stringify(document)}, ${JSON.stringify(variables)}, session.data.accountSession.csrfToken);
    return JSON.stringify(result);
  })()`);
  const update = JSON.parse(
    await graphql(
      'mutation($input: UpdateSocialProfileInput!) { updateSocialProfile(input: $input) }',
      { input: { displayName: 'Beto Teste', bio: 'Biografia de teste' } },
    ),
  );
  assert.ok(update.data?.updateSocialProfile, JSON.stringify(update));
  const postId = await evaluate("location.pathname.split('/').pop()");
  // A busca está aberta; o identificador é obtido pelo link da publicação.
  const href = await evaluate(
    "document.querySelector('.post .post-title')?.getAttribute('href') || ''",
  );
  const reportId = href.split('/').pop() || postId;
  const report = JSON.parse(
    await graphql(
      'mutation($id: String!, $reason: String!) { reportSocialPost(id: $id, reason: $reason) }',
      { id: reportId, reason: 'Denúncia de teste E2E' },
    ),
  );
  assert.ok(report.data?.reportSocialPost, JSON.stringify(report));
  await send('browsingContext.reload', { context, wait: 'complete' });
  await until("!!document.querySelector('.post .post-title')");
  assert.equal(
    await evaluate("!!document.querySelector('.post .delete')"),
    false,
  );
  await click('.post .author a');
  await until("!!document.querySelector('.profile .primary')");
  await click('.profile .primary');
  await until(
    "document.querySelector('.profile .primary')?.textContent.includes('Seguindo')",
  );
  await navigate(site);
  await until("!!document.querySelector('.tabs')");
  await click('.tabs button:nth-child(2)');
  await until("document.body.innerText.includes('Projeto de teste E2E')");
  assert.equal(await login('alice'), true);
  await navigate(site);
  await until("!!document.querySelector('.composer')");
  await click('a[href="/notifications"]');
  await until("document.body.innerText.includes('Beto Teste')");
  await click('main button.primary');
  await until("!document.querySelector('main button.primary')");
  await navigate(site);
  await until("!!document.querySelector('.post .delete')");
  await evaluate('window.confirm = () => true');
  await click('.post .delete');
  await until("!document.body.innerText.includes('Projeto de teste E2E')");
  console.log(
    'Firefox: leitura pública, sessão, imagem, vídeo, publicação, reação, favoritos, comentário, busca, perfil, seguidores, notificações e exclusão passaram.',
  );
} catch (error) {
  console.error(error, logs);
  process.exitCode = 1;
} finally {
  socket?.close();
  for (const proc of processes.reverse()) {
    try {
      process.kill(-proc.pid, 'SIGTERM');
    } catch {}
  }
  await sleep(700);
  for (const proc of processes) {
    try {
      process.kill(-proc.pid, 'SIGKILL');
    } catch {}
  }
  await rm(temp, {
    recursive: true,
    force: true,
    maxRetries: 5,
    retryDelay: 200,
  });
}

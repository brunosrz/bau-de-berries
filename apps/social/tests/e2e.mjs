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
  const webBuild = spawnSync(
    'pnpm',
    ['--filter', '@baudeberries/social', 'build'],
    {
      cwd: root,
      stdio: 'inherit',
      env: { ...process.env, EXPO_PUBLIC_API_URL: api },
    },
  );
  if (webBuild.status !== 0) throw new Error('Falha no build web do Social');
  start(
    process.execPath,
    [resolve(root, 'apps/social/scripts/serve-social-web.mjs')],
    {
      cwd: root,
      env: { ...process.env, PORT: String(webPort) },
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
        (await evaluate('document.body.innerText')) +
        '\n' +
        (await evaluate('JSON.stringify(window.__socialRequests)')),
    );
  }
  const login = (account) =>
    evaluate(`fetch(${JSON.stringify(api + '/__local/test-session')}, {
    method: 'POST', credentials: 'include', headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({account: ${JSON.stringify(account)}})
  }).then(r => r.ok)`);

  await navigate(site);
  await until("!!document.querySelector('main')");
  await until(
    "document.body.innerText.includes('Descobrir') || document.body.innerText.includes('Discover')",
  );
  assert.equal(await login('alice'), true);
  await send('browsingContext.reload', { context, wait: 'complete' });
  await until("!!document.querySelector('main')");
  const graphql = (document, variables = {}, csrf = '') =>
    evaluate(`fetch(${JSON.stringify(api + '/graphql')}, {
      method: 'POST', credentials: 'include',
      headers: {'Content-Type': 'application/json', ...(${JSON.stringify(csrf)} ? {'X-CSRF-Token': ${JSON.stringify(csrf)}} : {})},
      body: JSON.stringify({query: ${JSON.stringify(document)}, variables: ${JSON.stringify(variables)}})
    }).then(r => r.text())`).then(JSON.parse);
  const session = await graphql(
    'query { accountSession { csrfToken account { id displayName } } }',
  );
  assert.ok(session.data?.accountSession.account?.id, JSON.stringify(session));
  const csrf = session.data.accountSession.csrfToken;
  const profileUpdate = await graphql(
    'mutation($input: UpdateSocialProfileInput!) { updateSocialProfile(input: $input) }',
    {
      input: {
        displayName: session.data.accountSession.account.displayName,
        pronouns: 'ela/dela',
        links: [{ url: 'https://example.com/', title: 'Site' }],
      },
    },
    csrf,
  );
  assert.ok(
    profileUpdate.data?.updateSocialProfile,
    JSON.stringify(profileUpdate),
  );
  const updatedProfile = await graphql(
    'query($handle: String!) { socialProfile(handle: $handle) { profile { pronouns links { url title } } } }',
    { handle: session.data.accountSession.account.id },
  );
  assert.equal(
    updatedProfile.data?.socialProfile.profile.pronouns,
    'ela/dela',
    JSON.stringify(profile),
  );
  assert.equal(
    updatedProfile.data?.socialProfile.profile.links[0]?.url,
    'https://example.com/',
  );
  const invalidProfile = await graphql(
    'mutation($input: UpdateSocialProfileInput!) { updateSocialProfile(input: $input) }',
    {
      input: { displayName: 'Alice', links: [{ url: 'javascript:alert(1)' }] },
    },
    csrf,
  );
  assert.ok(invalidProfile.errors?.length, JSON.stringify(invalidProfile));
  const denied = await graphql('mutation { deleteSocialPost(id: "missing") }');
  assert.ok(denied.errors?.length, JSON.stringify(denied));
  const created = await graphql(
    'mutation($input: CreateSocialPostInput!) { createSocialPost(input: $input) }',
    {
      input: {
        title: 'Projeto de teste E2E',
        bodyMarkdown: 'Conteúdo de teste '.repeat(30),
      },
    },
    csrf,
  );
  assert.ok(created.data?.createSocialPost?.id, JSON.stringify(created));
  const id = created.data.createSocialPost.id;
  const feed = await graphql(
    'query { socialPosts(first: 10) { nodes { id title } } }',
  );
  assert.ok(
    feed.data?.socialPosts.nodes.some((post) => post.id === id),
    JSON.stringify(feed),
  );
  // A publicação também precisa chegar aos componentes reais da interface.
  await send('browsingContext.reload', { context, wait: 'complete' });
  await until("document.body.innerText.includes('Projeto de teste E2E')");
  assert.equal(await login('bob'), true);
  const bob = await graphql(
    'query { accountSession { csrfToken account { id } } }',
  );
  const bobCsrf = bob.data.accountSession.csrfToken;
  const actorPreferences =
    'mutation($input: JSON) { socialPreferences(input: $input) }';
  const actorPrefs = [
    { $type: 'app.bsky.actor.defs#adultContentPref', enabled: false },
  ];
  assert.ok(
    (await graphql(actorPreferences, { input: actorPrefs })).errors?.length,
  );
  const savedActorPrefs = await graphql(
    actorPreferences,
    { input: actorPrefs },
    bobCsrf,
  );
  assert.deepEqual(savedActorPrefs.data?.socialPreferences, actorPrefs);
  assert.deepEqual(
    (await graphql(actorPreferences, {}, bobCsrf)).data?.socialPreferences,
    actorPrefs,
  );
  assert.ok(
    (
      await graphql(
        actorPreferences,
        { input: [{ $type: 'invalid' }] },
        bobCsrf,
      )
    ).errors?.length,
  );
  const preferenceMutation =
    'mutation($scope: String!, $input: JSON) { socialNotificationPreferences(scope: $scope, input: $input) }';
  const deniedPreferences = await graphql(preferenceMutation, { scope: 'app' });
  assert.ok(deniedPreferences.errors?.length);
  const initialPreferences = await graphql(
    preferenceMutation,
    { scope: 'app' },
    bobCsrf,
  );
  assert.ok(initialPreferences.data?.socialNotificationPreferences?.follow);
  const savedPreferences = await graphql(
    preferenceMutation,
    { scope: 'app', input: { follow: { list: false, push: false } } },
    bobCsrf,
  );
  assert.equal(
    savedPreferences.data?.socialNotificationPreferences?.follow?.list,
    false,
  );
  const chatPreferences = await graphql(
    preferenceMutation,
    { scope: 'chat', input: { chat: { include: 'follows', push: true } } },
    bobCsrf,
  );
  assert.equal(
    chatPreferences.data?.socialNotificationPreferences?.chat?.include,
    'follows',
  );
  const invalidPreferences = await graphql(
    preferenceMutation,
    { scope: 'chat', input: { chat: { include: 'invalid', push: true } } },
    bobCsrf,
  );
  assert.ok(invalidPreferences.errors?.length);
  const chatMutation =
    'mutation($method: String!, $input: JSON!) { socialChat(method: $method, input: $input) }';
  const members = [
    bob.data.accountSession.account.id,
    session.data.accountSession.account.id,
  ].map((id) => 'did:web:social.baudeberries.com:accounts:' + id);
  const chatDenied = await graphql(chatMutation, {
    method: 'getConvoForMembers',
    input: { members },
  });
  assert.ok(chatDenied.errors?.length, JSON.stringify(chatDenied));
  const conversation = await graphql(
    chatMutation,
    { method: 'getConvoForMembers', input: { members } },
    bobCsrf,
  );
  const convoId = conversation.data?.socialChat?.convo?.id;
  assert.ok(convoId, JSON.stringify(conversation));
  const message = await graphql(
    chatMutation,
    {
      method: 'sendMessage',
      input: { convoId, message: { text: 'Mensagem E2E' } },
    },
    bobCsrf,
  );
  assert.equal(
    message.data?.socialChat?.text,
    'Mensagem E2E',
    JSON.stringify(message),
  );
  const messages = await graphql(
    chatMutation,
    { method: 'getMessages', input: { convoId } },
    bobCsrf,
  );
  assert.equal(
    messages.data?.socialChat?.messages[0]?.text,
    'Mensagem E2E',
    JSON.stringify(messages),
  );
  const follow = await graphql(
    'mutation($id: String!) { setSocialRelationship(accountId: $id, kind: "follow", enabled: true) }',
    { id: session.data.accountSession.account.id },
    bobCsrf,
  );
  assert.ok(follow.data?.setSocialRelationship, JSON.stringify(follow));
  const followers = await graphql(
    'query($actor: String!) { socialPeople(actor: $actor, kind: "followers", first: 10) { nodes { handle } pageInfo { hasNextPage } } }',
    { actor: session.data.accountSession.account.id },
    bobCsrf,
  );
  assert.ok(
    followers.data?.socialPeople.nodes.length,
    JSON.stringify(followers),
  );
  const comment = await graphql(
    'mutation($id: String!) { createSocialComment(postId: $id, bodyMarkdown: "Comentário E2E") }',
    { id },
    bobCsrf,
  );
  assert.ok(comment.data?.createSocialComment, JSON.stringify(comment));
  const reaction = await graphql(
    'mutation($id: String!) { setSocialInteraction(postId: $id, kind: "reaction", enabled: true) }',
    { id },
    bobCsrf,
  );
  assert.ok(reaction.data?.setSocialInteraction, JSON.stringify(reaction));
  const repost = await graphql(
    'mutation($id: String!) { setSocialInteraction(postId: $id, kind: "repost", enabled: true) }',
    { id },
    bobCsrf,
  );
  assert.ok(repost.data?.setSocialInteraction, JSON.stringify(repost));
  for (const kind of ['likes', 'reposts']) {
    const actors = await graphql(
      'query($id: String!, $kind: String!) { socialPeople(actor: $id, kind: $kind, first: 10) { nodes { id } pageInfo { hasNextPage } } }',
      { id, kind },
      bobCsrf,
    );
    assert.equal(
      actors.data?.socialPeople.nodes.length,
      1,
      JSON.stringify(actors),
    );
  }
  const relationship = (kind, enabled) =>
    graphql(
      'mutation($id: String!, $kind: String!, $enabled: Boolean!) { setSocialRelationship(accountId: $id, kind: $kind, enabled: $enabled) }',
      { id: session.data.accountSession.account.id, kind, enabled },
      bobCsrf,
    );
  assert.ok((await relationship('mute', true)).data?.setSocialRelationship);
  const muted = await graphql(
    'query($id: String!) { socialProfile(handle: $id) { profile { mutedByViewer } } }',
    { id: session.data.accountSession.account.id },
    bobCsrf,
  );
  assert.equal(
    muted.data?.socialProfile.profile.mutedByViewer,
    true,
    JSON.stringify(muted),
  );
  assert.ok((await relationship('mute', false)).data?.setSocialRelationship);
  assert.ok((await relationship('block', true)).data?.setSocialRelationship);
  const blocked = await graphql(
    'query($id: String!) { socialProfile(handle: $id) { profile { blockedByViewer } posts { nodes { id } } } }',
    { id: session.data.accountSession.account.id },
    bobCsrf,
  );
  assert.equal(
    blocked.data?.socialProfile.profile.blockedByViewer,
    true,
    JSON.stringify(blocked),
  );
  assert.equal(blocked.data?.socialProfile.posts.nodes.length, 0);
  assert.ok((await relationship('block', false)).data?.setSocialRelationship);
  const forbidden = await graphql(
    'mutation($id: String!) { deleteSocialPost(id: $id) }',
    { id },
    bobCsrf,
  );
  assert.ok(forbidden.errors?.length, JSON.stringify(forbidden));
  assert.equal(await login('alice'), true);
  const alice = await graphql('query { accountSession { csrfToken } }');
  const deleted = await graphql(
    'mutation($id: String!) { deleteSocialPost(id: $id) }',
    { id },
    alice.data.accountSession.csrfToken,
  );
  assert.ok(deleted.data?.deleteSocialPost, JSON.stringify(deleted));
  console.log(
    'Social web e API: sessão, leitura pública, publicação, comentário, reação, autorização e exclusão validados.',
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

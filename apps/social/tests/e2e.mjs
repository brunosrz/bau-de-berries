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
      if (message.method === 'log.entryAdded') {
        const entry = message.params;
        if (entry.level === 'error')
          logs = (logs + '\nBrowser: ' + JSON.stringify(entry)).slice(-30000);
      }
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
  await send('session.subscribe', { events: ['log.entryAdded'] });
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
        (await evaluate(
          `JSON.stringify(Array.from(document.querySelectorAll('[contenteditable], [data-testid*=composer]')).map(e => e.outerHTML.slice(0, 900)))`,
        )),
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
  const graphql = (document, variables = {}, csrf = '', anonymous = false) =>
    evaluate(`fetch(${JSON.stringify(api + '/graphql')}, {
      method: 'POST', credentials: ${JSON.stringify(anonymous ? 'omit' : 'include')},
      headers: {'Content-Type': 'application/json', ...(${JSON.stringify(csrf)} ? {'X-CSRF-Token': ${JSON.stringify(csrf)}} : {})},
      body: JSON.stringify({query: ${JSON.stringify(document)}, variables: ${JSON.stringify(variables)}})
    }).then(r => r.text())`).then(JSON.parse);
  const session = await graphql(
    'query { accountSession { csrfToken account { id displayName } } }',
  );
  assert.ok(session.data?.accountSession.account?.id, JSON.stringify(session));
  const csrf = session.data.accountSession.csrfToken;
  // Exercita o editor real antes dos testes diretos dos contratos GraphQL.
  const composeButton = `Array.from(document.querySelectorAll('[aria-label]')).find(el => /^(Compose new post|Criar nova publicação|Escrever nova publicação)$/i.test(el.getAttribute('aria-label') || ''))`;
  await until(
    `(() => { const button = ${composeButton}; if (!button) return false; button.click(); return true; })()`,
  );
  await until("!!document.querySelector('[contenteditable=true]')");
  const browserPostText = 'Publicação criada pelo editor no navegador';
  await evaluate("document.querySelector('[contenteditable=true]').focus()");
  await until(
    "document.activeElement === document.querySelector('[contenteditable=true]')",
  );
  await sleep(500);
  await evaluate(
    `document.execCommand('insertText', false, ${JSON.stringify(browserPostText)})`,
  );
  await until(
    `document.querySelector('[contenteditable=true]')?.textContent === ${JSON.stringify(browserPostText)}`,
  );
  await sleep(300);
  await until(
    "!!document.querySelector('[data-testid=composerPublishBtn]:not([aria-disabled=true]):not([disabled])')",
  );
  await evaluate(
    "document.querySelector('[data-testid=composerPublishBtn]').click()",
  );
  await until("!document.querySelector('[data-testid=composerPublishBtn]')");
  let browserPost;
  for (let i = 0; i < 40; i++) {
    browserPost = await graphql(
      'query($search: String!) { socialPosts(first: 10, search: $search) { nodes { id bodyMarkdown } } }',
      { search: browserPostText },
    );
    if (
      browserPost.data?.socialPosts?.nodes?.some((post) =>
        post.bodyMarkdown.includes(browserPostText),
      )
    )
      break;
    await sleep(150);
  }
  assert.ok(
    browserPost.data?.socialPosts?.nodes?.some((post) =>
      post.bodyMarkdown.includes(browserPostText),
    ),
    JSON.stringify(browserPost) +
      ' ' +
      (await evaluate('document.body.innerText')),
  );
  const ageAttestation = await graphql(
    'mutation($method: String!, $input: JSON!) { socialGraph(method: $method, input: $input) }',
    { method: 'getAccountAgeAttestation', input: {} },
    csrf,
  );
  assert.equal(
    ageAttestation.data?.socialGraph?.isOverAge16,
    true,
    JSON.stringify(ageAttestation),
  );
  const socialConfig = await fetch(api + '/social/config').then((r) =>
    r.json(),
  );
  assert.ok(Array.isArray(socialConfig.liveNow?.allow));
  const events = await fetch(api + '/social/live-events/config').then((r) =>
    r.json(),
  );
  assert.ok(Array.isArray(events.feeds));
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
  const quote = await graphql(
    'mutation($input: CreateSocialPostInput!) { createSocialPost(input: $input) }',
    { input: { title: 'Citação E2E', bodyMarkdown: '', quotePostId: id } },
    csrf,
  );
  assert.ok(quote.data?.createSocialPost?.id, JSON.stringify(quote));
  const quoted = await graphql(
    'query($id: String!) { socialPost(id: $id) { quotePostId quotePostTitle } }',
    { id: quote.data.createSocialPost.id },
  );
  assert.equal(
    quoted.data?.socialPost?.quotePostId,
    id,
    JSON.stringify(quoted),
  );
  await graphql(
    'mutation($id: String!) { deleteSocialPost(id: $id) }',
    { id: quote.data.createSocialPost.id },
    csrf,
  );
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
  const repository =
    'mutation($method: String!, $input: JSON!) { socialRepository(method: $method, input: $input) }';
  const graph =
    'mutation($method: String!, $input: JSON!) { socialGraph(method: $method, input: $input) }';
  const discovery = await graphql(
    graph,
    {
      method: 'app.bsky.unspecced.getAtmosphereExploreTab',
      input: { langs: ['es'] },
    },
    '',
    true,
  );
  assert.equal(
    discovery.data?.socialGraph?.apps?.length,
    3,
    JSON.stringify(discovery),
  );
  assert.ok(
    discovery.data.socialGraph.apps.some(
      (app) => app.url === 'https://loja.baudeberries.com/',
    ),
  );
  const gamesCatalog = await graphql(
    graph,
    {
      method: 'app.bsky.unspecced.getAtmosphereApps',
      input: { category: 'games' },
    },
    '',
    true,
  );
  assert.equal(
    gamesCatalog.data?.socialGraph?.apps?.length,
    1,
    JSON.stringify(gamesCatalog),
  );
  const mediaLimits = await graphql(
    graph,
    { method: 'social.mediaLimits', input: {} },
    csrf,
  );
  assert.equal(mediaLimits.data?.socialGraph?.videoMaxBytes, 50 * 1024 * 1024);
  assert.deepEqual(mediaLimits.data.socialGraph.videoMimeTypes, [
    'video/mp4',
    'video/webm',
  ]);
  assert.ok(
    (
      await graphql(
        graph,
        { method: 'social.mediaLimits', input: {} },
        '',
        true,
      )
    ).errors?.length,
  );
  const availability = await graphql(
    graph,
    {
      method: 'social.handleAvailability',
      input: { handle: 'available-e2e.social.baudeberries.com' },
    },
    '',
    true,
  );
  assert.ok(
    availability.data?.socialGraph?.result?.$type.endsWith('#resultAvailable'),
    JSON.stringify(availability),
  );
  const invalidHandle = await graphql(
    graph,
    {
      method: 'social.handleAvailability',
      input: { handle: 'someone.example.org' },
    },
    '',
    true,
  );
  assert.ok(invalidHandle.errors?.length, JSON.stringify(invalidHandle));
  for (const method of [
    'app.bsky.unspecced.getSuggestedStarterPacks',
    'app.bsky.unspecced.getOnboardingSuggestedStarterPacks',
  ]) {
    const suggested = await graphql(
      graph,
      { method, input: { limit: 5 } },
      csrf,
    );
    assert.ok(
      Array.isArray(suggested.data?.socialGraph?.starterPacks),
      JSON.stringify(suggested),
    );
  }
  const owner =
    'did:web:social.baudeberries.com:accounts:' +
    session.data.accountSession.account.id;
  const activityMethod = 'app.bsky.unspecced.getAtmosphereTimelineV2';
  assert.ok(
    (await graphql(graph, { method: activityMethod, input: {} }, '', true))
      .errors?.length,
  );
  const document = await graphql(
    repository,
    {
      method: 'createRecord',
      input: {
        repo: owner,
        collection: 'site.standard.document',
        record: {
          $type: 'site.standard.document',
          title: 'Artigo de teste',
          description: 'Descrição de teste',
          site: 'https://example.com',
          path: '/artigo',
          createdAt: new Date().toISOString(),
        },
      },
    },
    csrf,
  );
  const documentUri = document.data?.socialRepository?.uri;
  assert.ok(documentUri, JSON.stringify(document));
  const atmosphereDiscovery = await graphql(
    graph,
    {
      method: 'app.bsky.unspecced.getAtmosphereExploreTab',
      input: { langs: ['pt'] },
    },
    '',
    true,
  );
  assert.ok(
    atmosphereDiscovery.data?.socialGraph?.articles?.items?.some(
      (item) => item.view?.uri === 'https://example.com/artigo',
    ),
    JSON.stringify(atmosphereDiscovery),
  );
  assert.ok(
    atmosphereDiscovery.data.socialGraph.apps.some((app) => app.id === 'store'),
  );
  const activity = await graphql(
    graph,
    { method: activityMethod, input: {} },
    csrf,
  );
  assert.ok(
    activity.data?.socialGraph?.feed?.some(
      (item) =>
        item.subject?.ref?.uri === documentUri &&
        item.subject?.view?.title === 'Artigo de teste',
    ),
    JSON.stringify(activity),
  );
  const documentDid = documentUri.slice('at://'.length).split('/')[0];
  assert.ok(
    activity.data.socialGraph.relatedViews.some(
      (profile) => profile.did === documentDid,
    ),
  );
  assert.ok(
    (
      await graphql(
        graph,
        { method: activityMethod, input: { cursor: 'inválido' } },
        csrf,
      )
    ).errors?.length,
  );
  const listInput = {
    repo: owner,
    collection: 'app.bsky.graph.list',
    record: {
      $type: 'app.bsky.graph.list',
      purpose: 'app.bsky.graph.defs#curatelist',
      name: 'Lista E2E',
      createdAt: new Date().toISOString(),
    },
  };
  assert.ok(
    (await graphql(repository, { method: 'createRecord', input: listInput }))
      .errors?.length,
  );
  const createdList = await graphql(
    repository,
    { method: 'createRecord', input: listInput },
    csrf,
  );
  const listUri = createdList.data?.socialRepository?.uri;
  assert.ok(listUri, JSON.stringify(createdList));
  const recordViews = await graphql(
    graph,
    {
      method: 'app.bsky.unspecced.getAtmosphereRecordViews',
      input: { records: [{ uri: listUri }] },
    },
    csrf,
  );
  assert.equal(
    recordViews.data?.socialGraph?.views?.length,
    1,
    JSON.stringify(recordViews),
  );
  assert.ok(
    (
      await graphql(
        graph,
        {
          method: 'app.bsky.unspecced.getAtmosphereRecordViews',
          input: { records: [{ uri: 'invalid' }] },
        },
        csrf,
      )
    ).errors?.length,
  );
  const list = await graphql(graph, {
    method: 'getList',
    input: { list: listUri, limit: 10 },
  });
  assert.equal(
    list.data?.socialGraph?.list?.name,
    'Lista E2E',
    JSON.stringify(list),
  );
  const lists = await graphql(graph, {
    method: 'getLists',
    input: { actor: owner },
  });
  assert.ok(
    lists.data?.socialGraph?.lists?.some((item) => item.uri === listUri),
    JSON.stringify(lists),
  );
  const batch = await graphql(
    repository,
    {
      method: 'applyWrites',
      input: {
        repo: owner,
        writes: ['Lista A', 'Lista B'].map((name) => ({
          $type: 'com.atproto.repo.applyWrites#create',
          collection: 'app.bsky.graph.list',
          value: { ...listInput.record, name },
        })),
      },
    },
    csrf,
  );
  assert.equal(
    batch.data?.socialRepository?.results?.length,
    2,
    JSON.stringify(batch),
  );
  const rejectedBatch = await graphql(
    repository,
    {
      method: 'applyWrites',
      input: {
        repo: owner,
        writes: [
          {
            $type: 'com.atproto.repo.applyWrites#create',
            collection: 'com.atproto.server.secret',
            value: {},
          },
        ],
      },
    },
    csrf,
  );
  assert.ok(rejectedBatch.errors?.length);
  const invalidGraph = await graphql(
    graph,
    { method: 'unknown', input: {} },
    csrf,
  );
  assert.ok(invalidGraph.errors?.length);
  const blobUpload = (token, bytes) =>
    evaluate(`fetch(${JSON.stringify(api + '/social/blob')}, {
    method: 'POST', credentials: 'include',
    headers: {'Content-Type': 'image/png', 'X-CSRF-Token': ${JSON.stringify(token)}},
    body: Uint8Array.from(atob(${JSON.stringify(bytes)}), c => c.charCodeAt(0))
  }).then(async r => JSON.stringify({status: r.status, body: await r.json()}))`).then(
      JSON.parse,
    );
  const png =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/aX8AAAAASUVORK5CYII=';
  const deniedBlob = await blobUpload('', png);
  assert.equal(deniedBlob.status, 403);
  const uploadedBlob = await blobUpload(csrf, png);
  assert.equal(uploadedBlob.status, 200, JSON.stringify(uploadedBlob));
  assert.equal(uploadedBlob.body?.blob?.mimeType, 'image/png');
  const invalidBlob = await blobUpload(csrf, 'aW52YWxpZA==');
  assert.equal(invalidBlob.status, 400);
  // Vídeos permanecem privados até a publicação e aceitam leituras por intervalo.
  const videoUpload =
    await evaluate(`fetch(${JSON.stringify(api + '/social/media')}, {
    method: 'POST', credentials: 'include',
    headers: {'X-CSRF-Token': ${JSON.stringify(csrf)}},
    body: (() => {
      const form = new FormData()
      form.append('file', new Blob([new Uint8Array([0,0,0,24,102,116,121,112,109,112,52,50,1,2,3,4])], {type: 'video/mp4'}), 'video.mp4')
      return form
    })()
  }).then(async r => JSON.stringify({status: r.status, body: await r.json()}))`).then(
      JSON.parse,
    );
  assert.equal(videoUpload.status, 200, JSON.stringify(videoUpload));
  const videoUrl = videoUpload.body.url;
  assert.equal((await fetch(videoUrl)).status, 404);
  const captionUpload =
    await evaluate(`fetch(${JSON.stringify(api + '/social/media')}, {
    method: 'POST', credentials: 'include',
    headers: {'X-CSRF-Token': ${JSON.stringify(csrf)}},
    body: (() => {
      const form = new FormData()
      form.append('file', new Blob([${JSON.stringify('WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nOlá')}], {type: 'text/vtt'}), 'caption.vtt')
      return form
    })()
  }).then(async r => JSON.stringify({status: r.status, body: await r.json()}))`).then(
      JSON.parse,
    );
  assert.equal(captionUpload.status, 200, JSON.stringify(captionUpload));
  const captionUrl = captionUpload.body.url;
  assert.equal((await fetch(captionUrl)).status, 404);
  const videoPost = await graphql(
    'mutation($input: CreateSocialPostInput!) { createSocialPost(input: $input) }',
    {
      input: {
        title: 'Vídeo E2E',
        bodyMarkdown: `[video:Teste](${videoUrl})\n\n[caption:pt](${captionUrl})`,
      },
    },
    csrf,
  );
  assert.ok(videoPost.data?.createSocialPost?.id, JSON.stringify(videoPost));
  const partialVideo = await fetch(videoUrl, {
    headers: { Range: 'bytes=4-7' },
  });
  assert.equal((await fetch(captionUrl)).status, 200);
  assert.equal(partialVideo.status, 206);
  assert.equal(await partialVideo.text(), 'ftyp');
  assert.equal(
    (await fetch(videoUrl, { headers: { Range: 'bytes=99-' } })).status,
    416,
  );
  await graphql(
    'mutation($id: String!) { deleteSocialPost(id: $id) }',
    { id: videoPost.data.createSocialPost.id },
    csrf,
  );
  assert.equal((await fetch(videoUrl)).status, 404);
  assert.equal((await fetch(captionUrl)).status, 404);
  const missingRecord = await graphql(repository, {
    method: 'getRecord',
    input: {
      repo: owner,
      collection: 'app.bsky.notification.declaration',
      rkey: 'self',
    },
  });
  assert.equal(missingRecord.errors?.[0]?.extensions?.code, 'NOT_FOUND');
  const chatDeclaration = {
    repo: owner,
    collection: 'chat.bsky.actor.declaration',
    rkey: 'self',
    record: {
      $type: 'chat.bsky.actor.declaration',
      allowIncoming: 'all',
      allowGroupInvites: 'all',
    },
  };
  const savedDeclaration = await graphql(
    repository,
    { method: 'putRecord', input: chatDeclaration },
    csrf,
  );
  assert.ok(
    savedDeclaration.data?.socialRepository?.uri,
    JSON.stringify(savedDeclaration),
  );
  const declarations = await graphql(graph, {
    method: 'getActorDeclarations',
    input: { actor: owner },
  });
  assert.equal(declarations.data?.socialGraph?.chat?.allowIncoming, 'all');
  const invalidDeclaration = await graphql(
    repository,
    {
      method: 'putRecord',
      input: { ...chatDeclaration, rkey: 'other' },
    },
    csrf,
  );
  assert.ok(invalidDeclaration.errors?.length);
  const feedback = await graphql(
    graph,
    {
      method: 'app.bsky.feed.sendInteractions',
      input: { interactions: [] },
    },
    csrf,
  );
  assert.ok(!feedback.errors?.length, JSON.stringify(feedback));
  const invalidFeedback = await graphql(
    graph,
    {
      method: 'app.bsky.feed.sendInteractions',
      input: { interactions: [{ item: 'invalid', event: 'invalid' }] },
    },
    csrf,
  );
  assert.ok(invalidFeedback.errors?.length);
  assert.equal(await login('bob'), true);
  const bob = await graphql(
    'query { accountSession { csrfToken account { id } } }',
  );
  let bobCsrf = bob.data.accountSession.csrfToken;
  const listKey = listUri.split('/').at(-1);
  const unauthorizedListDelete = await graphql(
    repository,
    {
      method: 'deleteRecord',
      input: { repo: owner, collection: 'app.bsky.graph.list', rkey: listKey },
    },
    bobCsrf,
  );
  assert.ok(
    unauthorizedListDelete.errors?.length,
    JSON.stringify(unauthorizedListDelete),
  );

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
  const deniedMutes = await graphql(
    graph,
    { method: 'getMutes', input: {} },
    '',
    true,
  );
  assert.ok(deniedMutes.errors?.length);
  const mutes = await graphql(
    graph,
    { method: 'getMutes', input: { limit: 10 } },
    bobCsrf,
  );
  assert.ok(
    Array.isArray(mutes.data?.socialGraph?.mutes),
    JSON.stringify(mutes),
  );
  const suggestions = await graphql(
    graph,
    {
      method: 'app.bsky.unspecced.getSuggestedUsersForDiscover',
      input: { limit: 10 },
    },
    bobCsrf,
  );
  assert.ok(
    Array.isArray(suggestions.data?.socialGraph?.actors),
    JSON.stringify(suggestions),
  );
  const draftMethod = (method, input, token = bobCsrf) =>
    graphql(graph, { method, input }, token);
  const draft = await draftMethod('app.bsky.draft.createDraft', {
    draft: { posts: [{ text: 'Rascunho E2E' }] },
  });
  const draftId = draft.data?.socialGraph?.id;
  assert.ok(draftId, JSON.stringify(draft));
  const drafts = await draftMethod('app.bsky.draft.getDrafts', {});
  assert.ok(
    drafts.data?.socialGraph?.drafts?.some((item) => item.id === draftId),
    JSON.stringify(drafts),
  );
  assert.ok(
    (
      await graphql(
        graph,
        { method: 'app.bsky.draft.getDrafts', input: {} },
        '',
        true,
      )
    ).errors?.length,
  );
  assert.ok(
    !(await draftMethod('app.bsky.draft.deleteDraft', { id: draftId })).errors,
  );
  const rootUri = 'at://' + owner + '/app.bsky.feed.post/' + id;
  assert.ok(
    (
      await graphql(graph, {
        method: 'app.bsky.graph.muteThread',
        input: { root: rootUri },
      })
    ).errors?.length,
  );
  assert.ok(
    !(await draftMethod('app.bsky.graph.muteThread', { root: rootUri })).errors,
  );
  assert.ok(
    !(await draftMethod('app.bsky.graph.unmuteThread', { root: rootUri }))
      .errors,
  );
  const reportMutation =
    'mutation($method: String!, $input: JSON!) { socialGraph(method: $method, input: $input) }';
  const reportInput = {
    method: 'com.atproto.moderation.createReport',
    input: {
      reasonType: 'com.atproto.moderation.defs#reasonOther',
      reason: 'Denúncia de teste',
      subject: {
        $type: 'com.atproto.repo.strongRef',
        uri:
          'at://did:web:social.baudeberries.com:accounts:' +
          session.data.accountSession.account.id +
          '/app.bsky.feed.post/' +
          id,
        cid: id,
      },
    },
  };
  assert.ok((await graphql(reportMutation, reportInput)).errors?.length);
  const reported = await graphql(reportMutation, reportInput, bobCsrf);
  assert.ok(reported.data?.socialGraph?.id, JSON.stringify(reported));
  const badReport = await graphql(
    reportMutation,
    {
      ...reportInput,
      input: {
        ...reportInput.input,
        subject: { uri: 'at://invalid/app.bsky.feed.post/not-a-uuid' },
      },
    },
    bobCsrf,
  );
  assert.ok(badReport.errors?.length, JSON.stringify(badReport));
  const appPassword = await graphql(
    graph,
    {
      method: 'com.atproto.server.createAppPassword',
      input: { name: 'Teste E2E', privileged: false },
    },
    bobCsrf,
  );
  assert.ok(
    appPassword.data?.socialGraph?.password,
    'Falha ao criar senha de aplicativo',
  );
  const passwords = await graphql(
    graph,
    {
      method: 'com.atproto.server.listAppPasswords',
      input: {},
    },
    bobCsrf,
  );
  assert.ok(
    passwords.data?.socialGraph?.passwords?.some((p) => p.name === 'Teste E2E'),
  );
  const revoked = await graphql(
    graph,
    {
      method: 'com.atproto.server.revokeAppPassword',
      input: { name: 'Teste E2E' },
    },
    bobCsrf,
  );
  assert.ok(!revoked.errors?.length, JSON.stringify(revoked));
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
  const group = await graphql(
    chatMutation,
    {
      method: 'createGroup',
      input: { name: 'Grupo E2E', members: [members[1]] },
    },
    bobCsrf,
  );
  const groupId = group.data?.socialChat?.convo?.id;
  assert.ok(groupId, JSON.stringify(group));
  const joinLink = await graphql(
    chatMutation,
    {
      method: 'createJoinLink',
      input: { convoId: groupId, joinRule: 'anyone', requireApproval: true },
    },
    bobCsrf,
  );
  assert.ok(
    joinLink.data?.socialChat?.joinLink?.code,
    JSON.stringify(joinLink),
  );
  const groupDenied = await graphql(
    chatMutation,
    {
      method: 'editGroup',
      input: { convoId: groupId, name: 'Alteração indevida' },
    },
    csrf,
  );
  assert.ok(groupDenied.errors?.length, JSON.stringify(groupDenied));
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
  const exportChat = (stage, cursor, token) =>
    graphql(
      'mutation($input: JSON!) { socialGraph(method: "account.exportChatPage", input: $input) }',
      { input: { stage, cursor } },
      token,
    );
  assert.ok((await exportChat(0, '0', '')).errors?.length);
  assert.ok((await exportChat(99, '0', bobCsrf)).errors?.length);
  const exportedMessages = await exportChat(1, '0', bobCsrf);
  assert.ok(
    exportedMessages.data?.socialGraph?.lines?.some(
      (line) => JSON.parse(line).input?.text === 'Mensagem E2E',
    ),
    JSON.stringify(exportedMessages),
  );
  const follow = await graphql(
    'mutation($id: String!) { setSocialRelationship(accountId: $id, kind: "follow", enabled: true) }',
    { id: session.data.accountSession.account.id },
    bobCsrf,
  );
  assert.ok(follow.data?.setSocialRelationship, JSON.stringify(follow));
  const subscribed = await graphql(
    graph,
    {
      method: 'app.bsky.notification.putActivitySubscription',
      input: {
        subject: owner,
        activitySubscription: { post: true, reply: true },
      },
    },
    bobCsrf,
  );
  assert.ok(
    subscribed.data?.socialGraph?.activitySubscription?.post,
    JSON.stringify(subscribed),
  );
  const subscriptions = await graphql(
    graph,
    {
      method: 'app.bsky.notification.listActivitySubscriptions',
      input: {},
    },
    bobCsrf,
  );
  assert.equal(
    subscriptions.data?.socialGraph?.subscriptions?.length,
    1,
    JSON.stringify(subscriptions),
  );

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
  const quotedComment = await graphql(
    'mutation($id: String!, $quote: String!) { createSocialComment(postId: $id, bodyMarkdown: "", quotePostId: $quote) }',
    { id, quote: id },
    bobCsrf,
  );
  assert.ok(
    quotedComment.data?.createSocialComment,
    JSON.stringify(quotedComment),
  );
  const commentQuotes = await graphql(
    'query($id: String!) { socialComments(postId: $id) { id quotePostId quotePostTitle } }',
    { id },
    bobCsrf,
  );
  assert.ok(
    commentQuotes.data?.socialComments.some(
      (c) => c.quotePostId === id && c.quotePostTitle,
    ),
    JSON.stringify(commentQuotes),
  );
  const invalidQuote = await graphql(
    'mutation($id: String!) { createSocialComment(postId: $id, bodyMarkdown: "teste", quotePostId: "invalido") }',
    { id },
    bobCsrf,
  );
  assert.ok(invalidQuote.errors?.length, JSON.stringify(invalidQuote));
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
  assert.equal(await login('alice'), true);
  const notificationFeed = (feed) =>
    graphql(
      'query($feed: String!) { socialNotifications(feed: $feed) { nodes { kind } pageInfo { hasNextPage } } }',
      { feed },
      csrf,
    );
  const conversations = await notificationFeed('conversations');
  assert.ok(
    conversations.data?.socialNotifications.nodes.some(
      (node) => node.kind === 'comment' || node.kind === 'mention',
    ),
    JSON.stringify(conversations),
  );
  const followerNotifications = await notificationFeed('followers');
  assert.ok(
    followerNotifications.data?.socialNotifications.nodes.every(
      (node) => node.kind === 'follow',
    ),
    JSON.stringify(followerNotifications),
  );
  assert.ok((await notificationFeed('invalid')).errors?.length);
  assert.equal(await login('bob'), true);
  const refreshedBob = await graphql('query { accountSession { csrfToken } }');
  bobCsrf = refreshedBob.data.accountSession.csrfToken;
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
  const email = 'password-change@example.com';
  const oldPassword = 'senha antiga segura 123';
  const newPassword = 'senha nova segura 456';
  const registration = await fetch(api + '/auth/email/register', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Origin: site },
    body: JSON.stringify({
      email,
      password: oldPassword,
      displayName: 'Conta Senha',
      ageConfirmed: true,
      termsAccepted: true,
      termsVersion: '2026-12-08',
      confirmationSubject: 'Confirmação',
      confirmationBody: '{verificationUrl}',
    }),
  }).then((r) => r.json());
  assert.ok(registration.localVerifyUrl, JSON.stringify(registration));
  await fetch(registration.localVerifyUrl, { redirect: 'manual' });
  const emailLogin = (password) =>
    evaluate(`fetch(${JSON.stringify(api + '/auth/email/login')}, {
    method: 'POST', credentials: 'include', headers: {'Content-Type': 'application/json'},
    body: JSON.stringify(${JSON.stringify({ email, password })})
  }).then(r => r.ok)`);
  assert.equal(await emailLogin(oldPassword), true);
  const passwordSession = await graphql(
    'query { accountSession { csrfToken } }',
  );
  const changePassword = (currentPassword, csrf) =>
    graphql(
      'mutation($input: JSON!) { socialGraph(method: "account.changePassword", input: $input) }',
      { input: { currentPassword, password: newPassword } },
      csrf,
    );
  assert.ok((await changePassword(oldPassword, '')).errors?.length);
  assert.ok(
    (
      await changePassword(
        'incorreta',
        passwordSession.data.accountSession.csrfToken,
      )
    ).errors?.length,
  );
  assert.ok(
    (
      await changePassword(
        oldPassword,
        passwordSession.data.accountSession.csrfToken,
      )
    ).data?.socialGraph,
  );
  assert.equal(
    (await graphql('query { accountSession { account { id } } }')).data
      .accountSession.account,
    null,
  );
  assert.equal(await emailLogin(oldPassword), false);
  assert.equal(await emailLogin(newPassword), true);
  const handleSession = await graphql(
    'query { accountSession { csrfToken account { id } } }',
  );
  const changeHandle = (handle, csrf) =>
    graphql(
      'mutation($input: JSON!) { socialGraph(method: "account.updateHandle", input: $input) }',
      { input: { handle } },
      csrf,
    );
  const newHandle = 'conta-e2e.social.baudeberries.com';
  assert.ok((await changeHandle(newHandle, '')).errors?.length);
  assert.ok(
    (
      await changeHandle(
        'admin.social.baudeberries.com',
        handleSession.data.accountSession.csrfToken,
      )
    ).errors?.length,
  );
  assert.ok(
    (await changeHandle(newHandle, handleSession.data.accountSession.csrfToken))
      .data?.socialGraph,
  );
  const renamed = await graphql(
    'query($id: String!) { socialProfile(handle: $id) { profile { handle } } }',
    { id: handleSession.data.accountSession.account.id },
  );
  assert.equal(
    renamed.data.socialProfile.profile.handle,
    newHandle.split('.')[0],
  );
  const emailSession = await graphql(
    'query { accountSession { csrfToken email emailVerified } }',
  );
  assert.equal(emailSession.data.accountSession.email, email);
  assert.equal(emailSession.data.accountSession.emailVerified, true);
  const emailCsrf = emailSession.data.accountSession.csrfToken;
  const emailAction = (method, input, csrf = emailCsrf) =>
    graphql(
      'mutation($method: String!, $input: JSON!) { socialGraph(method: $method, input: $input) }',
      { method, input },
      csrf,
    );
  assert.ok((await emailAction('requestEmailUpdate', {}, '')).errors?.length);
  const oldChallenge = await emailAction('requestEmailUpdate', {});
  assert.ok(
    oldChallenge.data?.socialGraph?.localToken,
    JSON.stringify(oldChallenge),
  );
  const newEmail = 'email-change@example.com';
  assert.ok(
    (await emailAction('updateEmail', { email: newEmail, token: 'invalid' }))
      .errors?.length,
  );
  const newChallenge = await emailAction('updateEmail', {
    email: newEmail,
    token: oldChallenge.data.socialGraph.localToken,
  });
  assert.ok(
    newChallenge.data?.socialGraph?.localToken,
    JSON.stringify(newChallenge),
  );
  assert.ok(
    (await emailAction('confirmEmail', { email: newEmail, token: 'invalid' }))
      .errors?.length,
  );
  assert.ok(
    (
      await emailAction('confirmEmail', {
        email: newEmail,
        token: newChallenge.data.socialGraph.localToken,
      })
    ).data?.socialGraph,
  );
  assert.equal(
    (await graphql('query { accountSession { account { id } email } }')).data
      .accountSession.account,
    null,
  );
  assert.ok(
    (
      await emailAction('confirmEmail', {
        email: newEmail,
        token: newChallenge.data.socialGraph.localToken,
      })
    ).errors?.length,
  );

  const loginChanged = (password) =>
    evaluate(`fetch(${JSON.stringify(api + '/auth/email/login')}, {
    method:'POST', credentials:'include', headers:{'Content-Type':'application/json'},
    body:JSON.stringify(${JSON.stringify({ email: newEmail, password })})
  }).then(r => r.ok)`);
  assert.equal(await loginChanged(newPassword), true);
  const lifecycleSession = await graphql(
    'query { accountSession { csrfToken } }',
  );
  const lifecycle = (method, input, csrf) =>
    graphql(
      'mutation($method:String!, $input:JSON!) { socialGraph(method:$method,input:$input) }',
      { method, input },
      csrf,
    );
  const lifeCsrf = lifecycleSession.data.accountSession.csrfToken;
  assert.ok((await lifecycle('account.deactivate', {}, '')).errors?.length);
  assert.ok(
    (await lifecycle('account.deactivate', {}, lifeCsrf)).data?.socialGraph,
  );
  assert.equal(await loginChanged(oldPassword), false);
  assert.equal(await loginChanged(newPassword), true);
  const restored = await graphql('query { accountSession { csrfToken } }');
  const restoredCsrf = restored.data.accountSession.csrfToken;
  const deletion = await lifecycle('account.requestDeletion', {}, restoredCsrf);
  assert.ok(deletion.data?.socialGraph?.localToken, JSON.stringify(deletion));
  const deleteToken = deletion.data.socialGraph.localToken;
  assert.ok(
    (
      await lifecycle(
        'account.delete',
        { token: deleteToken, password: oldPassword },
        restoredCsrf,
      )
    ).errors?.length,
  );
  assert.ok(
    (
      await lifecycle(
        'account.delete',
        { token: deleteToken, password: newPassword },
        restoredCsrf,
      )
    ).data?.socialGraph,
  );
  assert.equal(await loginChanged(newPassword), false);
  assert.equal(await login('alice'), true);
  const initialSession = await graphql(
    'query { accountSession { csrfToken email } }',
  );
  assert.equal(initialSession.data.accountSession.email, null);
  const initialCsrf = initialSession.data.accountSession.csrfToken;
  const initialEmail = 'alice-verified@example.com';
  assert.ok(
    (await lifecycle('requestInitialEmail', { email: initialEmail }, '')).errors
      ?.length,
  );
  const initialChallenge = await lifecycle(
    'requestInitialEmail',
    { email: initialEmail },
    initialCsrf,
  );
  assert.ok(
    initialChallenge.data?.socialGraph?.localToken,
    JSON.stringify(initialChallenge),
  );
  assert.ok(
    (
      await lifecycle(
        'confirmEmail',
        {
          email: initialEmail,
          token: initialChallenge.data.socialGraph.localToken,
        },
        initialCsrf,
      )
    ).data?.socialGraph,
  );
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

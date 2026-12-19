// Exercise outbound Worker integrations with deterministic responses. No external
// network is reachable from this instance.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

export async function testWorkerOutbound({ coverage, saveProfile }) {
  const fixture = JSON.parse(
    await readFile(
      'backend/crates/api/tests/fixtures/federation-repository.json',
      'utf8',
    ),
  );
  const did = 'did:plc:abcdefghijklmnopqrstuvwx';
  const schema = {
    $type: 'com.atproto.lexicon.schema',
    id: 'com.example.test',
    lexicon: 1,
    defs: { main: { type: 'string' } },
  };
  // CIDv1, DAG-CBOR, SHA-256 of the canonical fixture above.
  const cid = 'bafyreidfcokuqravgpjgxsociupkaaekfexo3ic3trt5jumwbetvbwvrte';
  const document = {
    id: did,
    alsoKnownAs: ['at://alice.example.com'],
    verificationMethod: [
      {
        id: '#atproto',
        controller: did,
        type: 'Multikey',
        publicKeyMultibase: fixture.publicKeyMultibase,
      },
    ],
    service: [
      {
        id: '#atproto_pds',
        type: 'AtprotoPersonalDataServer',
        serviceEndpoint: 'https://pds.example.com',
      },
    ],
  };
  let scenario = 'valid';
  const requests = [];
  const json = (value, status = 200) => Response.json(value, { status });
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: { APP_ENV: 'local' },
    d1Databases: { DB: 'outbound-test' },
    outboundService: async (request) => {
      const url = new URL(request.url);
      requests.push(url.hostname);
      if (
        url.hostname === 'cloudflare-dns.com' &&
        url.searchParams.get('name') === 'preview.example.com'
      ) {
        return json({
          Status: 0,
          Answer:
            url.searchParams.get('type') === 'A'
              ? [
                  {
                    type: 1,
                    data:
                      scenario === 'private-preview' ? '127.0.0.1' : '8.8.8.8',
                  },
                ]
              : [],
        });
      }
      if (url.hostname === 'preview.example.com') {
        if (url.pathname === '/redirect') {
          return new Response(null, {
            status: 302,
            headers: { Location: 'http://127.0.0.1/private' },
          });
        }
        if (url.pathname === '/cover.png' || url.pathname === '/icon.png') {
          return new Response(new Uint8Array([137, 80, 78, 71]), {
            headers: { 'Content-Type': 'image/png' },
          });
        }
        return new Response(
          '<title>Fallback</title><meta property="og:title" content="A &amp; B"><meta property="og:image" content="/cover.png"><link rel="icon" href="/icon.png">',
          { headers: { 'Content-Type': 'text/html' } },
        );
      }
      if (url.hostname === 'cloudflare-dns.com') {
        if (url.searchParams.get('name') === '_atproto.alice.example.com') {
          if (scenario === 'fallback') return json({ Status: 3 });
          return json({
            Status: 0,
            Answer: [
              {
                type: 16,
                data:
                  'did=' +
                  (scenario === 'wrong-handle' ? 'did:plc:other' : did),
              },
            ],
          });
        }
        if (scenario === 'redirect')
          return new Response(null, {
            status: 302,
            headers: { Location: 'https://untrusted.example/redirect' },
          });
        if (scenario === 'dns-error') return json({}, 503);
        if (scenario === 'bad-dns') return json({ Status: 3 });
        return json({
          Status: 0,
          Answer: [
            { name: '_lexicon.example.com.', type: 16, data: `did=${did}` },
          ],
        });
      }
      if (
        url.hostname === 'pds.example.com' &&
        url.pathname === '/xrpc/com.atproto.sync.getRepo'
      ) {
        if (scenario === 'repo-offline' || scenario === 'repo-inactive')
          return json({}, 503);
        if (scenario === 'repo-invalid') return new Response('invalid car');
        return new Response(Buffer.from(fixture.carBase64, 'base64'));
      }
      if (
        url.hostname === 'pds.example.com' &&
        url.pathname === '/xrpc/com.atproto.sync.getRepoStatus'
      )
        return json({ did, active: scenario !== 'repo-inactive' });
      if (
        url.hostname === 'alice.example.com' &&
        url.pathname === '/.well-known/atproto-did'
      ) {
        return new Response(did + '\n');
      }
      if (url.hostname === 'plc.directory')
        return json(
          scenario === 'bad-did'
            ? { id: 'wrong' }
            : scenario === 'bad-alias'
              ? { ...document, alsoKnownAs: ['at://other.example.com'] }
              : scenario === 'bad-key'
                ? { ...document, verificationMethod: [] }
                : document,
        );
      if (
        url.hostname === 'pds.example.com' &&
        url.pathname === '/xrpc/com.atproto.repo.getRecord'
      ) {
        assert.equal(url.searchParams.get('repo'), did);
        assert.equal(url.searchParams.get('rkey'), schema.id);
        return json({
          cid: scenario === 'bad-cid' ? 'invalid' : cid,
          value: schema,
        });
      }
      throw new Error(`Unexpected outbound request: ${url}`);
    },
  });
  options.workers[0].config.manifest = {
    mainModule: 'index.js',
    modules: {
      'index.js': {
        type: 'esm',
        contents: await readFile('backend/crates/api/build/index.js', 'utf8'),
      },
      'index_bg.wasm': {
        type: 'wasm',
        contents: new Uint8Array(
          await readFile('backend/crates/api/build/index_bg.wasm'),
        ),
      },
    },
  };
  const mf = new Miniflare(options);
  try {
    const preview = (mode, target) =>
      mf.dispatchFetch(
        'http://localhost/social/link-preview?' +
          new URLSearchParams({ mode, url: target }),
      );
    let card = await preview('meta', 'https://preview.example.com/page');
    assert.equal(card.status, 200, await card.clone().text());
    const metadata = await card.json();
    assert.equal(metadata.title, 'A & B');
    assert.equal(new URL(metadata.image).searchParams.get('mode'), 'asset');
    card = await mf.dispatchFetch(metadata.image);
    assert.equal(card.status, 200);
    assert.equal(card.headers.get('content-type'), 'image/png');
    card = await preview('icon', 'https://preview.example.com/page');
    assert.equal(card.status, 200);
    assert.equal(card.headers.get('content-type'), 'image/png');
    requests.length = 0;
    card = await preview('meta', 'https://preview.example.com/redirect');
    assert.equal(card.status, 400);
    assert.ok(!requests.includes('127.0.0.1'));
    scenario = 'private-preview';
    requests.length = 0;
    card = await preview('meta', 'https://preview.example.com/page');
    assert.equal(card.status, 400);
    assert.ok(!requests.includes('preview.example.com'));
    scenario = 'valid';
    requests.length = 0;
    const db = await mf.getD1Database('DB');
    await db.exec(
      'CREATE TABLE atproto_label_events(seq INTEGER,uri TEXT,val TEXT,label_json TEXT); CREATE TABLE atproto_native_posts(account_id TEXT,post_id TEXT,rkey TEXT); CREATE TABLE atproto_native_comments(comment_id TEXT,account_id TEXT,rkey TEXT); CREATE TABLE forum_comments(id TEXT,post_id TEXT,parent_comment_id TEXT,created_at TEXT,status TEXT); CREATE TABLE atproto_public_engagements(subject_uri TEXT,collection TEXT); CREATE TABLE atproto_public_post_edges(subject_uri TEXT,kind TEXT); CREATE TABLE atproto_effective_blocks(actor_account_id TEXT,target_account_id TEXT);',
    );
    await db.exec(
      'CREATE TABLE ozone_verifications(uri TEXT,issuer TEXT,handle TEXT,display_name TEXT,created_at TEXT,subject TEXT,revoked_at TEXT); CREATE TABLE ozone_effective_team(account_id TEXT,role TEXT,disabled INTEGER,deleted INTEGER,did TEXT); CREATE TABLE atproto_visible_repo_records(account_id TEXT,collection TEXT,rkey TEXT,value_json TEXT,cid TEXT);',
    );
    await db.exec(
      'CREATE TABLE forum_posts(id TEXT,author_account_id TEXT,status TEXT,published_at TEXT); CREATE TABLE forum_follows(follower_account_id TEXT,followed_account_id TEXT);',
    );
    await db.exec(
      'CREATE TABLE forum_accounts(id TEXT,status TEXT,atproto_did TEXT,handle TEXT,display_name TEXT,avatar_url TEXT,bio TEXT,website_url TEXT,created_at TEXT); CREATE TABLE atproto_repo_records(account_id TEXT,cid TEXT,value_json TEXT,rkey TEXT,collection TEXT);',
    );
    await db.exec(
      'CREATE TABLE forum_sessions(token_hash TEXT,csrf_token TEXT,account_id TEXT,expires_at TEXT); CREATE TABLE site_account_roles(account_id TEXT,role_key TEXT,expires_at TEXT); CREATE TABLE site_role_inheritance(role_key TEXT,inherited_role_key TEXT); CREATE TABLE site_role_permissions(role_key TEXT,permission_key TEXT); CREATE TABLE site_permissions(permission_key TEXT); CREATE TABLE atproto_federated_repos(did TEXT PRIMARY KEY,pds TEXT,rev TEXT,commit_cid TEXT,indexed_at TEXT,verified_handle TEXT,last_attempt_at TEXT); CREATE TABLE atproto_federated_records(did TEXT,collection TEXT,rkey TEXT,cid TEXT,value_json TEXT,PRIMARY KEY(did,collection,rkey));',
    );
    const resolve = () =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.lexicon.resolveLexicon?nsid=com.example.test',
      );
    let response = await resolve();
    const body = await response.json();
    assert.equal(response.status, 200, JSON.stringify({ body, requests }));
    assert.equal(body.cid, cid);
    assert.equal(body.schema.id, schema.id);
    assert.equal(body.schema.$type, undefined);
    assert.deepEqual(requests, [
      'cloudflare-dns.com',
      'plc.directory',
      'pds.example.com',
    ]);
    for (scenario of ['dns-error', 'bad-dns', 'bad-did', 'bad-cid']) {
      response = await resolve();
      assert.equal(response.status, 400, scenario);
      assert.equal((await response.json()).error, 'LexiconNotFound');
    }
    scenario = 'redirect';
    requests.length = 0;
    response = await resolve();
    assert.equal(response.status, 400);
    assert.deepEqual(requests, ['cloudflare-dns.com']);
    const identity = (identifier) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.identity.resolveIdentity?identifier=' +
          encodeURIComponent(identifier),
      );
    for (scenario of ['valid', 'fallback']) {
      requests.length = 0;
      response = await identity('alice.example.com');
      const resolved = await response.json();
      assert.equal(
        response.status,
        200,
        JSON.stringify({ resolved, requests }),
      );
      assert.equal(resolved.did, did);
      assert.equal(resolved.handle, 'alice.example.com');
      assert.deepEqual(
        requests,
        scenario === 'fallback'
          ? ['cloudflare-dns.com', 'alice.example.com', 'plc.directory']
          : ['cloudflare-dns.com', 'plc.directory'],
      );
    }
    scenario = 'wrong-handle';
    response = await identity(did);
    const unverified = await response.json();
    assert.equal(response.status, 200, JSON.stringify(unverified));
    assert.equal(unverified.handle, 'handle.invalid');
    for (scenario of ['wrong-handle', 'bad-alias', 'bad-key']) {
      response = await identity('alice.example.com');
      assert.equal(response.status, 400, scenario);
      assert.equal((await response.json()).code, 'HandleNotFound');
    }
    for (const identifier of [
      'localhost',
      '127.0.0.1',
      'did:unknown:abc',
      'bad/path',
    ]) {
      response = await identity(identifier);
      assert.equal(response.status, 400, identifier);
    }
    scenario = 'valid';
    response = await identity('alice.example.com');
    assert.equal(response.status, 200);
    await db
      .prepare(
        'INSERT INTO forum_accounts(id,status,display_name) VALUES (?1,?2,?3)',
      )
      .bind('admin', 'active', 'Admin')
      .run();
    await db
      .prepare('INSERT INTO forum_sessions VALUES (?1,?2,?3,?4)')
      .bind(
        createHash('sha256').update('test-session').digest('hex'),
        'test-csrf',
        'admin',
        '2099-01-01',
      )
      .run();
    await db
      .prepare('INSERT INTO site_account_roles VALUES (?1,?2,NULL)')
      .bind('admin', 'site_admin')
      .run();
    await db
      .prepare('INSERT INTO site_permissions VALUES (?1)')
      .bind('forum.reports.manage')
      .run();
    await db
      .prepare('INSERT INTO site_role_permissions VALUES (?1,?2)')
      .bind('site_admin', 'forum.reports.manage')
      .run();
    const sync = () =>
      mf.dispatchFetch('http://localhost/site/admin/federation/sync', {
        method: 'POST',
        headers: {
          Cookie: 'forum_session=test-session',
          'X-CSRF-Token': 'test-csrf',
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ did }),
      });
    for (const [options, status] of [
      [{ method: 'GET' }, 405],
      [{ method: 'POST', body: '{}' }, 401],
      [
        {
          method: 'POST',
          headers: { Cookie: 'forum_session=test-session' },
          body: '{}',
        },
        403,
      ],
      [
        {
          method: 'POST',
          headers: {
            Cookie: 'forum_session=test-session',
            'X-CSRF-Token': 'test-csrf',
          },
          body: '{',
        },
        400,
      ],
      [
        {
          method: 'POST',
          headers: { Origin: 'https://untrusted.example' },
          body: '{}',
        },
        403,
      ],
    ]) {
      const guard = await mf.dispatchFetch(
        'http://localhost/site/admin/federation/sync',
        options,
      );
      assert.equal(guard.status, status);
    }
    for (const [mode, status, error] of [
      ['bad-did', 400, 'InvalidDidDocument'],
      ['repo-offline', 502, 'RepositoryFetchFailed'],
      ['repo-inactive', 410, 'RepositoryInactive'],
      ['repo-invalid', 400, 'InvalidRepository'],
    ]) {
      scenario = mode;
      response = await sync();
      const result = await response.json();
      assert.equal(response.status, status, JSON.stringify({ mode, result }));
      assert.equal(result.error, error);
    }
    scenario = 'valid';
    response = await sync();
    const synced = await response.json();
    assert.equal(response.status, 200, JSON.stringify(synced));
    assert.equal(synced.records, 2);
    response = await sync();
    assert.equal((await response.json()).unchanged, true);
    const records = await db
      .prepare(
        'SELECT collection FROM atproto_federated_records WHERE did=?1 ORDER BY collection',
      )
      .bind(did)
      .all();
    assert.deepEqual(
      records.results.map((r) => r.collection),
      ['app.bsky.actor.profile', 'app.bsky.feed.post'],
    );
    const profile = await mf.dispatchFetch(
      'http://localhost/xrpc/app.bsky.actor.getProfile?actor=' + did,
    );
    const profileBody = await profile.json();
    assert.equal(profile.status, 200, JSON.stringify(profileBody));
    assert.equal(profileBody.displayName, 'Alice');
    assert.equal(profileBody.postsCount, 1);
    assert.equal(profileBody.handle, 'alice.example.com');
    await db
      .prepare(
        "UPDATE atproto_federated_records SET value_json=?1 WHERE did=?2 AND collection='app.bsky.actor.profile'",
      )
      .bind(
        JSON.stringify({
          displayName: 'Alice',
          avatar: { ref: { $link: 'bafy-test' } },
        }),
        did,
      )
      .run();
    const avatarProfile = await mf.dispatchFetch(
      'http://localhost/xrpc/app.bsky.actor.getProfile?actor=' + did,
    );
    const avatarBody = await avatarProfile.json();
    assert.equal(
      avatarBody.avatar,
      'https://pds.example.com/xrpc/com.atproto.sync.getBlob?did=' +
        encodeURIComponent(did) +
        '&cid=bafy-test',
    );
    const posts = await mf.dispatchFetch(
      'http://localhost/xrpc/app.bsky.feed.getPosts?uris=' +
        encodeURIComponent('at://' + did + '/app.bsky.feed.post/3jzfcijpj2z2a'),
    );
    const postsBody = await posts.json();
    assert.equal(posts.status, 200, JSON.stringify(postsBody));
    assert.equal(postsBody.posts[0].record.text, 'Olá');
    await db
      .prepare(
        "UPDATE atproto_federated_repos SET rev='zzzzzzzzzzzzz' WHERE did=?1",
      )
      .bind(did)
      .run();
    response = await sync();
    assert.equal(response.status, 409);
    assert.equal((await response.json()).error, 'RevisionConflict');
    scenario = 'repo-inactive';
    response = await sync();
    assert.equal(response.status, 410);
    const removed = await db
      .prepare(
        'SELECT COUNT(*) AS count FROM atproto_federated_records WHERE did=?1',
      )
      .bind(did)
      .first();
    assert.equal(removed.count, 0);
    scenario = 'valid';
    response = await sync();
    assert.equal(response.status, 200);
    scenario = 'valid';
    await db
      .prepare(
        'INSERT INTO forum_accounts(id,status,atproto_did) VALUES (?1,?2,?3)',
      )
      .bind('local', 'active', did)
      .run();
    await db
      .prepare('INSERT INTO atproto_repo_records VALUES (?1,?2,?3,?4,?5)')
      .bind(
        'local',
        cid,
        JSON.stringify(schema),
        schema.id,
        'com.atproto.lexicon.schema',
      )
      .run();
    requests.length = 0;
    response = await resolve();
    assert.equal(response.status, 200, await response.clone().text());
    assert.deepEqual(requests, ['cloudflare-dns.com']);
    if (coverage) {
      const profile = await mf.dispatchFetch(
        'http://localhost/__local/coverage',
      );
      assert.equal(profile.status, 200);
      await saveProfile(Buffer.from(await profile.arrayBuffer()));
    }
  } finally {
    await mf.dispose();
  }
}

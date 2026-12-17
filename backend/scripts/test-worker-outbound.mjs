// Exercise outbound Worker integrations with deterministic responses. No external
// network is reachable from this instance.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

export async function testWorkerOutbound({ coverage, saveProfile }) {
  const did = 'did:plc:abcdefghijklmnopqrstuvwx';
  const schema = {
    $type: 'com.atproto.lexicon.schema',
    id: 'com.example.test',
    lexicon: 1,
    defs: { main: { type: 'string' } },
  };
  // CIDv1, DAG-CBOR, SHA-256 of the canonical fixture above.
  const cid = 'bafyreidfcokuqravgpjgxsociupkaaekfexo3ic3trt5jumwbetvbwvrte';
  const alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
  let number = BigInt(
    '0x' + Buffer.from([0xe7, 0x01, ...Array(33).fill(7)]).toString('hex'),
  );
  let key = '';
  while (number) {
    key = alphabet[Number(number % 58n)] + key;
    number /= 58n;
  }
  const document = {
    id: did,
    verificationMethod: [
      {
        id: '#atproto',
        controller: did,
        type: 'Multikey',
        publicKeyMultibase: 'z' + key,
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
      if (url.hostname === 'cloudflare-dns.com') {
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
      if (url.hostname === 'plc.directory')
        return json(scenario === 'bad-did' ? { id: 'wrong' } : document);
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
    const db = await mf.getD1Database('DB');
    await db.exec(
      'CREATE TABLE forum_accounts(id TEXT,status TEXT,atproto_did TEXT); CREATE TABLE atproto_repo_records(account_id TEXT,cid TEXT,value_json TEXT,rkey TEXT,collection TEXT);',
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
    scenario = 'valid';
    await db
      .prepare('INSERT INTO forum_accounts VALUES (?1,?2,?3)')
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

import assert from 'node:assert/strict';
import { generateKeyPairSync, sign } from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

function base58(bytes) {
  const alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
  let n = BigInt('0x' + Buffer.from(bytes).toString('hex'));
  let result = '';
  while (n) {
    result = alphabet[Number(n % 58n)] + result;
    n /= 58n;
  }
  return 'z' + result;
}

// Exercise signed remote space notifications against the real Worker and D1.
export async function testWorkerSpaceSync({ coverage, saveProfile }) {
  const { privateKey, publicKey } = generateKeyPairSync('ec', {
    namedCurve: 'P-256',
  });
  const jwk = publicKey.export({ format: 'jwk' });
  const x = Buffer.from(jwk.x, 'base64url');
  const y = Buffer.from(jwk.y, 'base64url');
  const multikey = base58(
    Buffer.concat([Buffer.from([0x80, 0x24, 2 + (y[31] & 1)]), x]),
  );
  const remote = 'did:web:remote.example.com';
  const local = 'did:plc:abcdefghijklmnopqrstuvwx';
  const space = 'at:space/' + local + '/com.example.space/test';
  const remoteSpace = 'at:space/' + remote + '/com.example.space/test';
  let badDocument = false;
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: { APP_ENV: 'local', PUBLIC_API_URL: 'http://localhost:8787' },
    d1Databases: { DB: 'space-sync-test' },
    outboundService: async (request) => {
      assert.equal(
        request.url,
        'https://remote.example.com/.well-known/did.json',
      );
      if (badDocument) return Response.json({}, { status: 503 });
      return Response.json({
        id: remote,
        verificationMethod: [
          {
            id: '#atproto',
            controller: remote,
            type: 'Multikey',
            publicKeyMultibase: multikey,
          },
        ],
        service: [
          {
            id: '#atproto_pds',
            type: 'AtprotoPersonalDataServer',
            serviceEndpoint: 'https://pds.example.com',
          },
        ],
      });
    },
  });
  options.workers[0].config.manifest = {
    mainModule: 'test.js',
    modules: {
      'test.js': {
        type: 'esm',
        contents: `import Worker from './index.js';
export default { fetch(request, env, ctx) { return new Worker(ctx, env).fetch(request); } }`,
      },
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
    const schema = new DatabaseSync(':memory:');
    try {
      for (const name of (await readdir('backend/migrations'))
        .filter((n) => n.endsWith('.sql'))
        .sort())
        schema.exec(await readFile('backend/migrations/' + name, 'utf8'));
      for (const name of [
        'forum_accounts',
        'atproto_spaces',
        'atproto_space_members',
        'atproto_space_writers',
        'atproto_revoked_space_credentials',
      ]) {
        const row = schema
          .prepare(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name=?",
          )
          .get(name);
        assert(row, name);
        await db.prepare(row.sql).run();
      }
    } finally {
      schema.close();
    }
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,display_name,age_attested_at,atproto_did) VALUES ('local','local','local','Local',CURRENT_TIMESTAMP,?1)",
      )
      .bind(local)
      .run();
    await db
      .prepare(
        "INSERT INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision) VALUES (?1,'local','com.example.space','test','{\"publicWrite\":true}','members','2222222222222')",
      )
      .bind(space)
      .run();
    const jwt = (aud, lxm, overrides = {}) => {
      const now = Math.floor(Date.now() / 1000);
      const header = Buffer.from(
        JSON.stringify({ alg: 'ES256', typ: 'JWT', kid: '#atproto' }),
      ).toString('base64url');
      const payload = Buffer.from(
        JSON.stringify({
          iss: remote,
          aud,
          lxm,
          iat: now,
          exp: now + 300,
          jti: 'test',
          ...overrides,
        }),
      ).toString('base64url');
      const input = header + '.' + payload;
      return (
        input +
        '.' +
        sign('sha256', Buffer.from(input), {
          key: privateKey,
          dsaEncoding: 'ieee-p1363',
        }).toString('base64url')
      );
    };
    const notify = 'com.atproto.space.notifyRepoUpdate';
    const revoke = 'com.atproto.space.notifyCredentialsRevoked';
    const post = (method, body, token, verb = 'POST') =>
      mf.dispatchFetch('http://localhost/xrpc/' + method, {
        method: verb,
        headers: {
          'Content-Type': 'application/json',
          ...(token ? { Authorization: 'Bearer ' + token } : {}),
        },
        ...(verb === 'POST' ? { body: JSON.stringify(body) } : {}),
      });
    const update = {
      space,
      repo: remote,
      repoRev: '3jzfcijpj2z2a',
      data: { $bytes: Buffer.alloc(32).toString('base64') },
    };
    const token = jwt(local, notify);
    assert.equal((await post(notify, update, token, 'GET')).status, 405);
    assert.equal((await post(notify, update)).status, 401);
    assert.equal((await post(notify, update, 'bad')).status, 401);
    assert.equal(
      (await post(notify, { ...update, space: 'bad' }, token)).status,
      400,
    );
    assert.equal(
      (await post(notify, { ...update, repo: local }, token)).status,
      403,
    );
    assert.equal((await post(notify, update, jwt(remote, notify))).status, 401);
    badDocument = true;
    assert.equal((await post(notify, update, token)).status, 401);
    badDocument = false;
    assert.equal(
      (await post(notify, { ...update, repoRev: 'bad' }, token)).status,
      400,
    );
    assert.equal(
      (await post(notify, { ...update, data: { $bytes: 'AA==' } }, token))
        .status,
      400,
    );
    assert.equal(
      (await post(notify, { ...update, space: space + 'missing' }, token))
        .status,
      400,
    );
    assert.equal((await post(notify, update, token)).status, 200);
    const writer = await db
      .prepare('SELECT * FROM atproto_space_writers WHERE space_uri=?1')
      .bind(space)
      .first();
    assert.equal(writer.repo_did, remote);
    assert.equal(writer.remote_data, update.data.$bytes);
    assert.equal((await post(notify, update, token)).status, 200);
    await db
      .prepare(
        'UPDATE atproto_spaces SET policy_json=\'{"publicWrite":false}\' WHERE uri=?1',
      )
      .bind(space)
      .run();
    assert.equal((await post(notify, update, token)).status, 403);
    const revocation = {
      space: remoteSpace,
      credentials: ['credential-one', 'credential-two'],
    };
    const revokeToken = jwt(local, revoke);
    assert.equal(
      (await post(revoke, revocation, revokeToken, 'GET')).status,
      405,
    );
    assert.equal((await post(revoke, revocation)).status, 401);
    assert.equal(
      (await post(revoke, { ...revocation, space }, revokeToken)).status,
      403,
    );
    assert.equal(
      (await post(revoke, { ...revocation, credentials: [] }, revokeToken))
        .status,
      400,
    );
    assert.equal(
      (
        await post(
          revoke,
          revocation,
          jwt('did:plc:bbbbbbbbbbbbbbbbbbbbbbbb', revoke),
        )
      ).status,
      403,
    );
    assert.equal(
      (await post(revoke, revocation, jwt(local, notify))).status,
      401,
    );
    assert.equal((await post(revoke, revocation, revokeToken)).status, 200);
    assert.equal((await post(revoke, revocation, revokeToken)).status, 200);
    assert.equal(
      (
        await db
          .prepare('SELECT count(*) n FROM atproto_revoked_space_credentials')
          .first()
      ).n,
      2,
    );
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

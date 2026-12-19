import { testScheduledModeration } from './test-worker-ozone-maintenance.mjs';
import assert from 'node:assert/strict';
import {
  createHash,
  createHmac,
  generateKeyPairSync,
  pbkdf2Sync,
  randomUUID,
  sign,
} from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import {
  Miniflare,
  Response,
  WebSocketPair,
  convertV4MiniflareOptions,
} from 'miniflare';

// Verify the durable PLC job transitions without contacting the public directory.
export async function testWorkerPlc({ coverage, saveProfile }) {
  const did = 'did:plc:abcdefghijklmnopqrstuvwx';
  let fail = true;
  let posts = [];
  let mailFails = false;
  let confirmation;
  let directoryFails = true;
  let replayLog;
  let crawlPage;
  let relayConnections = 0;
  let managedAccess = { read: true, write: true };
  let managedChecks = 0;
  let notifyFails = false;
  const notifications = [];
  const oauthKeys = generateKeyPairSync('ec', { namedCurve: 'P-256' });
  const oauthJwk = oauthKeys.publicKey.export({ format: 'jwk' });
  const clientId = 'https://client.example.com/oauth.json';
  const clientJwks = {
    keys: [{ ...oauthJwk, kid: 'client-key', alg: 'ES256' }],
  };
  const audit = JSON.parse(
    await readFile(
      'backend/crates/api/tests/fixtures/atproto-public-plc-audit.json',
      'utf8',
    ),
  );
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: {
      APP_ENV: 'production',
      ALLOWED_ORIGINS: 'http://localhost,https://www.baudeberries.com',
      PUBLIC_SITE_URL: 'https://www.baudeberries.com',
      PUBLIC_API_URL: 'https://api.baudeberries.com',
      ATPROTO_JWT_SECRET: 'test-plc-session-signing-secret-1234567890',
      EMAIL_FROM: 'Baú <contato@example.com>',
      RESEND_API_KEY: 'test-resend-key',
      ATPROTO_PLC_ROTATION_SECRET: 'rotation-secret-for-local-test-1234567890',
      ATPROTO_REPO_SIGNING_SECRET:
        'repository-secret-for-local-test-1234567890',
    },
    d1Databases: { DB: 'plc-test', EMPTY_DB: 'plc-empty' },
    r2Buckets: { OBJECTS: 'plc-test-objects' },
    durableObjects: {
      ATPROTO_RELAY: { className: 'RelayTestWrapper', useSQLite: true },
    },
    ratelimits: {
      GRAPHQL_RATE_LIMITER: {
        namespace_id: '1001',
        simple: { limit: 1000, period: 60 },
      },
    },
    outboundService: async (request) => {
      const url = new URL(request.url);
      if (url.hostname === 'client.example.com') {
        if (url.pathname === '/keys.json') return Response.json(clientJwks);
        assert.equal(url.pathname, '/oauth.json');
        return Response.json({
          client_id: clientId,
          redirect_uris: ['https://client.example.com/callback'],
          scope: 'atproto transition:generic',
          response_types: ['code'],
          grant_types: ['authorization_code', 'refresh_token'],
          token_endpoint_auth_method: 'private_key_jwt',
          token_endpoint_auth_signing_alg: 'ES256',
          dpop_bound_access_tokens: true,
          jwks_uri: 'https://client.example.com/keys.json',
        });
      }
      if (url.hostname === 'notify.example.com') {
        const body = await request.json();
        if (url.pathname === '/xrpc/com.atproto.space.confirmRegistration')
          return Response.json({ challenge: body.challenge });
        assert.equal(url.pathname, '/xrpc/com.atproto.space.notifySpaceUpdate');
        notifications.push(body);
        return Response.json({}, { status: notifyFails ? 503 : 200 });
      }
      if (url.hostname === 'manager.example.com') {
        if (url.pathname === '/.well-known/did.json') {
          return Response.json({
            id: 'did:web:manager.example.com',
            service: [
              { id: '#svc', serviceEndpoint: 'https://manager.example.com' },
            ],
          });
        }
        assert.equal(
          url.pathname,
          '/xrpc/com.atproto.managedspace.checkAccess',
        );
        assert.match(
          request.headers.get('authorization'),
          /^Bearer [\w-]+\.[\w-]+\.[\w-]+$/,
        );
        assert.ok(url.searchParams.get('space')?.startsWith('at:space/'));
        assert.ok(
          url.searchParams.has('repo') || !url.searchParams.has('clientId'),
        );
        managedChecks++;
        return Response.json(managedAccess ?? {}, {
          status: managedAccess ? 200 : 503,
        });
      }
      if (url.hostname === 'relay.example.com') {
        relayConnections++;
        assert.equal(request.headers.get('upgrade'), 'websocket');
        assert.equal(url.pathname, '/xrpc/com.atproto.sync.subscribeRepos');
        if (relayConnections > 1)
          assert.equal(url.searchParams.get('cursor'), '42');
        const pair = new WebSocketPair();
        pair[1].accept();
        const cborText = (value) => {
          const bytes = Buffer.from(value);
          return Buffer.concat([
            bytes.length < 24
              ? Buffer.from([0x60 + bytes.length])
              : Buffer.from([0x78, bytes.length]),
            bytes,
          ]);
        };
        const frame = Buffer.concat([
          Buffer.from('a2617467', 'hex'),
          Buffer.from('#commit'),
          Buffer.from('626f7001', 'hex'),
          Buffer.from('a263646964', 'hex'),
          cborText('did:web:example.com'),
          Buffer.from(
            relayConnections === 1 ? '63736571182a' : '637365711829',
            'hex',
          ),
        ]);
        setTimeout(() => {
          pair[1].send(Uint8Array.from([0xff]).buffer);
          for (let i = 0; i < 26; i++)
            pair[1].send(Uint8Array.from(frame).buffer);
          setTimeout(() => pair[1].close(1000, 'fixture completed'), 100);
        }, 200);
        return new Response(null, { status: 101, webSocket: pair[0] });
      }
      if (
        url.hostname === 'pds.example.com' &&
        url.pathname === '/xrpc/com.atproto.sync.listRepos'
      ) {
        assert.equal(url.searchParams.get('limit'), '25');
        return Response.json(crawlPage ?? {}, {
          status: crawlPage ? 200 : 503,
        });
      }
      if (url.hostname === 'api.resend.com') {
        const body = await request.json();
        confirmation = body.text.match(/[a-f0-9]{64}/)?.[0];
        return Response.json({}, { status: mailFails ? 503 : 200 });
      }
      if (url.hostname === 'plc.directory') {
        if (
          request.method === 'GET' &&
          url.pathname === '/' + audit[0].did + '/log/audit'
        ) {
          return Response.json(directoryFails ? {} : audit, {
            status: directoryFails ? 503 : 200,
          });
        }
        if (request.method === 'POST') {
          if (replayLog && url.pathname === '/' + replayLog.did) {
            const operation = JSON.parse(await request.text());
            replayLog.operations.push(operation);
            // The directory accepted the operation but the response was lost.
            return Response.json({}, { status: 503 });
          }
          assert.equal(url.pathname, '/' + did);
          posts.push(await request.text());
          return Response.json({}, { status: fail ? 503 : 200 });
        }
        if (replayLog && url.pathname === '/' + replayLog.did + '/log') {
          return Response.json(replayLog.operations);
        }
        return Response.json({}, { status: 503 });
      }
      return Response.json({}, { status: 503 });
    },
  });
  options.workers[0].config.manifest = {
    mainModule: 'test.js',
    modules: {
      'test.js': {
        type: 'esm',
        contents: `import Worker, { AtprotoRelayConsumer } from './index.js';
export class RelayTestWrapper {
 constructor(ctx,env) { this.ctx=ctx; this.env=env; this.relay=new AtprotoRelayConsumer(ctx,env); }
 async fetch(request) {
   const path=new URL(request.url).pathname;
   if (path === '/__coverage')
     return new Worker(this.ctx,{...this.env,APP_ENV:'local'}).fetch(new Request('http://localhost/__local/coverage'));
   if (path === '/__alarm-disabled') return this.relay.alarm();
   if (path === '/__alarm-import') {
     const relay=new AtprotoRelayConsumer(this.ctx,{...this.env,ATPROTO_DISCOVERY_RELAY_URL:'https://relay.example.com'});
     await relay.fetch(new Request('https://relay.internal/import'));
     return relay.alarm();
   }
   if (path === '/__alarm-replay') {
     const relay=new AtprotoRelayConsumer(this.ctx,{...this.env,ATPROTO_DISCOVERY_RELAY_URL:'https://relay.example.com'});
     return relay.alarm();
   }
   return this.relay.fetch(request);
 }
 async alarm() { return this.relay.alarm(); }
}
export default { async fetch(request,env,ctx) {
 const worker=new Worker(ctx,env);
 const url=new URL(request.url);
 if (url.pathname.startsWith('/__probe/')) {
   const bindings={...env,APP_ENV:'local'};
   const variant=url.pathname.slice('/__probe/'.length);
   if (variant === 'no-db') delete bindings.DB;
   if (variant === 'empty-db') bindings.DB=env.EMPTY_DB;
   if (variant === 'no-r2') delete bindings.OBJECTS;
   if (variant === 'no-relay') delete bindings.ATPROTO_RELAY;
   return new Worker(ctx,bindings).fetch(new Request('http://localhost/__local/bindings'));
 }
 if (url.pathname.startsWith('/__unbound/')) {
   url.pathname=url.pathname.slice('/__unbound'.length);
   const bindings={...env};
   delete bindings.GRAPHQL_RATE_LIMITER;
   return new Worker(ctx,bindings).fetch(new Request(url,request));
 }
 if (new URL(request.url).pathname === '/__local/coverage') return new Worker(ctx,{...env,APP_ENV:'local'}).fetch(request);
 if (new URL(request.url).pathname !== '/run') return worker.fetch(request);
 await worker.scheduled({cron:'* * * * *',scheduledTime:Date.now()});
 return new Response('ok');
} }`,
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
      // Account deletion follows foreign keys across the complete schema.
      const tables = schema
        .prepare(
          "SELECT sql FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY rowid",
        )
        .all();
      for (const table of tables) await db.prepare(table.sql).run();
      const objects = schema
        .prepare(
          "SELECT sql FROM sqlite_master WHERE type IN ('index','view','trigger') AND sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY rowid",
        )
        .all();
      for (const object of objects) await db.prepare(object.sql).run();
    } finally {
      schema.close();
    }
    const original = 'did:web:api.baudeberries.com:users:local';
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,display_name,age_attested_at,atproto_did) VALUES ('local','local','local','Local',CURRENT_TIMESTAMP,?1)",
      )
      .bind(original)
      .run();
    await db
      .prepare(
        "INSERT INTO atproto_plc_jobs(account_id,original_did,did,genesis_json,update_json) VALUES ('local',?1,?2,'{}','[]')",
      )
      .bind(original, did)
      .run();
    const run = async () => {
      const result = await mf.dispatchFetch('http://localhost/run');
      assert.equal(result.status, 200);
    };
    const job = () =>
      db
        .prepare("SELECT * FROM atproto_plc_jobs WHERE account_id='local'")
        .first();
    await run();
    assert.equal((await job()).attempts, 1);
    assert.equal((await job()).stage, 'genesis');
    assert.equal((await job()).lease_until, 0);
    fail = false;
    await db.prepare('UPDATE atproto_plc_jobs SET next_attempt_at=0').run();
    await run();
    assert.equal((await job()).stage, 'update');
    await run();
    assert.equal((await job()).stage, 'complete');
    assert.equal(
      (
        await db
          .prepare("SELECT atproto_did FROM forum_accounts WHERE id='local'")
          .first()
      ).atproto_did,
      did,
    );
    assert.deepEqual(posts, ['{}', '{}', '[]']);
    await run();
    assert.equal(posts.length, 3);
    await db
      .prepare(
        "INSERT INTO atproto_crawl_hosts(hostname) VALUES ('pds.example.com')",
      )
      .run();
    await run();
    const crawl = () =>
      db
        .prepare(
          "SELECT * FROM atproto_crawl_hosts WHERE hostname='pds.example.com'",
        )
        .first();
    assert.equal((await crawl()).failures, 1);
    assert.ok((await crawl()).next_attempt_at > Math.floor(Date.now() / 1000));
    await db.prepare('UPDATE atproto_crawl_hosts SET next_attempt_at=0').run();
    crawlPage = {
      repos: [
        { did: 'did:plc:bbbbbbbbbbbbbbbbbbbbbbbb', active: true },
        { did: 'did:plc:cccccccccccccccccccccccc', active: false },
        { did: 'invalid' },
      ],
      cursor: 'next-page',
    };
    await run();
    assert.equal((await crawl()).cursor, 'next-page');
    assert.equal((await crawl()).failures, 0);
    assert.equal(
      (
        await db
          .prepare('SELECT COUNT(*) AS n FROM atproto_discovery_queue')
          .first()
      ).n,
      1,
    );
    crawlPage = { repos: [] };
    await run();
    assert.equal((await crawl()).cursor, '');
    assert.ok((await crawl()).next_attempt_at > Math.floor(Date.now() / 1000));
    // Exercise the production identity endpoint with a real signed session.
    const issuer = audit[0].did;
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,email,email_verified_at,display_name,handle,atproto_did,age_attested_at) VALUES ('plc-user','email','plc@example.com','plc@example.com',CURRENT_TIMESTAMP,'PLC','plc-user',?1,CURRENT_TIMESTAMP)",
      )
      .bind(issuer)
      .run();
    await db
      .prepare(
        "INSERT INTO atproto_sessions(id,account_id,refresh_token_hash,expires_at) VALUES ('plc-session','plc-user',?1,datetime('now','+1 hour'))",
      )
      .bind('a'.repeat(64))
      .run();
    const encode = (v) => Buffer.from(JSON.stringify(v)).toString('base64url');
    const now = Math.floor(Date.now() / 1000);
    const unsigned =
      encode({ alg: 'HS256', typ: 'JWT' }) +
      '.' +
      encode({
        iss: issuer,
        sub: issuer,
        aud: 'did:web:api.baudeberries.com',
        iat: now,
        exp: now + 3600,
        jti: 'plc-session',
        sessionId: 'plc-session',
        scope: 'com.atproto.access',
        privileged: true,
      });
    let token =
      unsigned +
      '.' +
      createHmac('sha256', 'test-plc-session-signing-secret-1234567890')
        .update(unsigned)
        .digest('base64url');
    // Production client metadata, remote JWKS, assertion replay and PKCE.
    const oauthOptions = await mf.dispatchFetch('http://localhost/oauth/par', {
      method: 'OPTIONS',
    });
    const nonce = oauthOptions.headers.get('DPoP-Nonce');
    assert.ok(nonce);
    const signedJwt = (header, claims) => {
      const input = encode(header) + '.' + encode(claims);
      return (
        input +
        '.' +
        sign('sha256', Buffer.from(input), {
          key: oauthKeys.privateKey,
          dsaEncoding: 'ieee-p1363',
        }).toString('base64url')
      );
    };
    const nowSeconds = Math.floor(Date.now() / 1000);
    const assertion = signedJwt(
      { alg: 'ES256', kid: 'client-key' },
      {
        iss: clientId,
        sub: clientId,
        aud: 'http://localhost',
        iat: nowSeconds,
        exp: nowSeconds + 120,
        jti: randomUUID(),
      },
    );
    const oauthForm = new URLSearchParams({
      client_id: clientId,
      redirect_uri: 'https://client.example.com/callback',
      scope: 'atproto transition:generic',
      state: randomUUID(),
      response_type: 'code',
      code_challenge_method: 'S256',
      code_challenge: createHash('sha256')
        .update('a'.repeat(43))
        .digest('base64url'),
      client_assertion_type:
        'urn:ietf:params:oauth:client-assertion-type:jwt-bearer',
      client_assertion: assertion,
    });
    const push = (form, proofNonce = nonce) =>
      mf.dispatchFetch('http://localhost/oauth/par', {
        method: 'POST',
        headers: {
          DPoP: signedJwt(
            { typ: 'dpop+jwt', alg: 'ES256', jwk: oauthJwk },
            {
              htm: 'POST',
              htu: 'http://localhost/oauth/par',
              iat: nowSeconds,
              jti: randomUUID(),
              nonce: proofNonce,
            },
          ),
        },
        body: form,
      });
    const wrongNonce = await push(oauthForm, 'invalid');
    assert.equal((await wrongNonce.json()).error, 'use_dpop_nonce');
    const noAssertion = new URLSearchParams(oauthForm);
    noAssertion.delete('client_assertion');
    assert.equal(
      (await (await push(noAssertion)).json()).error,
      'invalid_client',
    );
    const wrongType = new URLSearchParams(oauthForm);
    wrongType.set('client_assertion_type', 'invalid');
    assert.equal(
      (await (await push(wrongType)).json()).error,
      'invalid_client',
    );
    const pushed = await push(oauthForm);
    assert.equal(pushed.status, 201, await pushed.clone().text());
    assert.ok((await pushed.json()).request_uri);
    assert.equal(
      (await (await push(oauthForm)).json()).error,
      'invalid_client',
    );
    const identity = (method, body, authorized = true) =>
      mf.dispatchFetch('http://localhost/xrpc/com.atproto.identity.' + method, {
        method: 'POST',
        headers: {
          Origin: 'http://localhost',
          'CF-Connecting-IP': '192.0.2.1',
          'Content-Type': 'application/json',
          ...(authorized ? { Authorization: 'Bearer ' + token } : {}),
        },
        body: JSON.stringify(body),
      });
    assert.equal(
      (await identity('requestPlcOperationSignature', {}, false)).status,
      401,
    );
    assert.equal(
      (await identity('requestPlcOperationSignature', {})).status,
      200,
    );
    assert.match(confirmation, /^[a-f0-9]{64}$/);
    mailFails = true;
    const failedMail = await identity('requestPlcOperationSignature', {});
    assert.equal(failedMail.status, 502);
    assert.equal(
      (
        await db
          .prepare(
            "SELECT COUNT(*) AS n FROM atproto_plc_challenges WHERE account_id='plc-user'",
          )
          .first()
      ).n,
      0,
    );
    const unavailable = await identity('signPlcOperation', {});
    assert.equal(unavailable.status, 502);
    assert.equal((await unavailable.json()).error, 'DirectoryUnavailable');
    directoryFails = false;
    mailFails = false;
    assert.equal(
      (await identity('requestPlcOperationSignature', {})).status,
      200,
    );
    for (const [method, payload, error] of [
      ['signPlcOperation', {}, 'TokenRequired'],
      ['signPlcOperation', { token: confirmation }, 'InvalidOperation'],
      ['submitPlcOperation', {}, 'InvalidRequest'],
      ['submitPlcOperation', { operation: {} }, 'InvalidOperation'],
      [
        'submitPlcOperation',
        { operation: audit[0].operation },
        'InvalidOperation',
      ],
    ]) {
      const result = await identity(method, payload);
      assert.equal(result.status, 400);
      assert.equal((await result.json()).error, error);
    }
    const provision = (method, bearer, origin = 'http://localhost') =>
      mf.dispatchFetch('http://localhost/internal/atproto/plc/provision', {
        method,
        headers: {
          Origin: origin,
          'CF-Connecting-IP': '192.0.2.1',
          ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
        },
      });
    assert.equal(
      (await provision('POST', token, 'https://untrusted.example')).status,
      403,
    );
    assert.equal((await provision('OPTIONS')).status, 204);
    assert.equal((await provision('GET')).status, 405);
    assert.equal((await provision('POST')).status, 401);
    // The existing external DID cannot be replaced.
    const ineligible = await provision('POST', token);
    assert.equal(ineligible.status, 409);
    assert.equal((await ineligible.json()).error, 'IdentityNotEligible');
    const hostedDid = 'did:web:api.baudeberries.com:users:provision-user';
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,email,email_verified_at,display_name,handle,atproto_did,age_attested_at) VALUES ('provision-user','email','provision@example.com','provision@example.com',CURRENT_TIMESTAMP,'Provision','provision-user',?1,CURRENT_TIMESTAMP)",
      )
      .bind(hostedDid)
      .run();
    await db
      .prepare(
        "INSERT INTO atproto_sessions(id,account_id,refresh_token_hash,expires_at) VALUES ('provision-session','provision-user',?1,datetime('now','+1 hour'))",
      )
      .bind('b'.repeat(64))
      .run();
    const claims = encode({
      iss: hostedDid,
      sub: hostedDid,
      aud: 'did:web:api.baudeberries.com',
      iat: now,
      exp: now + 3600,
      jti: 'provision-session',
      sessionId: 'provision-session',
      scope: 'com.atproto.access',
      privileged: true,
    });
    const input = encode({ alg: 'HS256', typ: 'JWT' }) + '.' + claims;
    const hostedToken =
      input +
      '.' +
      createHmac('sha256', 'test-plc-session-signing-secret-1234567890')
        .update(input)
        .digest('base64url');
    const queued = await provision('POST', hostedToken);
    assert.equal(queued.status, 202, await queued.clone().text());
    const queuedBody = await queued.json();
    assert.match(queuedBody.did, /^did:plc:[a-z2-7]{24}$/);
    assert.equal(queuedBody.status, 'pending');
    assert.equal((await provision('POST', hostedToken)).status, 409);
    const pending = await db
      .prepare(
        "SELECT * FROM atproto_plc_jobs WHERE account_id='provision-user'",
      )
      .first();
    assert.equal(pending.did, queuedBody.did);
    assert.equal(JSON.parse(pending.genesis_json).prev, null);
    assert.ok(JSON.parse(pending.update_json).prev);
    replayLog = { did: pending.did, operations: [] };
    await run();
    assert.equal(
      (
        await db
          .prepare(
            "SELECT stage FROM atproto_plc_jobs WHERE account_id='provision-user'",
          )
          .first()
      ).stage,
      'update',
    );
    await run();
    assert.equal(
      (
        await db
          .prepare(
            "SELECT stage FROM atproto_plc_jobs WHERE account_id='provision-user'",
          )
          .first()
      ).stage,
      'complete',
    );
    assert.equal(
      (
        await db
          .prepare(
            "SELECT atproto_did FROM forum_accounts WHERE id='provision-user'",
          )
          .first()
      ).atproto_did,
      pending.did,
    );
    assert.equal(replayLog.operations.length, 2);
    assert.ok(
      (
        await db
          .prepare(
            "SELECT revoked_at FROM atproto_sessions WHERE id='provision-session'",
          )
          .first()
      ).revoked_at,
    );
    // Importing a PLC identity must authenticate the shared account and verify
    // the directory head before accepting any operation.
    const password = 'Migration fixture password 123!';
    const salt = Buffer.alloc(32, 7);
    const hash = [
      'pbkdf2-sha256',
      '210000',
      salt.toString('base64url'),
      pbkdf2Sync(password, salt, 210000, 32, 'sha256').toString('base64url'),
    ].join('$');
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,email,email_verified_at,password_hash,display_name,handle,atproto_did,age_attested_at) VALUES ('migration-user','email','migration@example.com','migration@example.com',CURRENT_TIMESTAMP,?1,'Migration','migration',?2,CURRENT_TIMESTAMP)",
      )
      .bind(hash, 'did:web:api.baudeberries.com:users:migration-user')
      .run();
    await db
      .prepare("UPDATE forum_accounts SET password_hash=?1 WHERE id='plc-user'")
      .bind(hash)
      .run();
    const migrate = async (changes) => {
      const response = await mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.server.createAccount',
        {
          method: 'POST',
          headers: {
            Origin: 'http://localhost',
            'CF-Connecting-IP': '192.0.2.2',
            'Content-Type': 'application/json',
          },
          body: JSON.stringify({
            handle: 'migration.social.baudeberries.com',
            email: 'migration@example.com',
            password,
            did: issuer,
            plcOp: audit[0].operation,
            ...changes,
          }),
        },
      );
      return { status: response.status, body: await response.json() };
    };
    for (const [changes, status, error] of [
      [{ did: 'did:web:example.com' }, 400, 'InvalidDid'],
      [{ email: 'missing@example.com' }, 401, 'AuthenticationRequired'],
      [{ password: 'Incorrect password 123!' }, 401, 'AuthenticationRequired'],
      [
        { email: 'plc@example.com', did: 'did:plc:bbbbbbbbbbbbbbbbbbbbbbbb' },
        409,
        'IdentityNotEligible',
      ],
      [{ plcOp: {} }, 400, 'InvalidOperation'],
    ]) {
      const result = await migrate(changes);
      assert.equal(result.status, status, JSON.stringify(result));
      assert.equal(result.body.error, error);
    }
    directoryFails = true;
    const unavailableMigration = await migrate({});
    assert.equal(
      unavailableMigration.status,
      502,
      JSON.stringify(unavailableMigration),
    );
    assert.equal(unavailableMigration.body.error, 'DirectoryUnavailable');
    directoryFails = false;
    const invalidMigration = await migrate({});
    assert.equal(
      invalidMigration.status,
      400,
      JSON.stringify(invalidMigration),
    );
    assert.equal(invalidMigration.body.error, 'InvalidOperation');
    const existingMigration = await migrate({ email: 'plc@example.com' });
    assert.equal(
      existingMigration.status,
      200,
      JSON.stringify(existingMigration),
    );
    assert.equal(existingMigration.body.did, issuer);
    assert.ok(existingMigration.body.accessJwt);
    // Exercise production cookie authentication and CSRF before any write.
    await db
      .prepare(
        "INSERT INTO site_roles(role_key,description) VALUES ('member','Member')",
      )
      .run();
    await db
      .prepare(
        "INSERT INTO site_permissions(permission_key,description) VALUES ('forum.posts.create','Create posts')",
      )
      .run();
    await db
      .prepare(
        "INSERT INTO site_role_permissions(role_key,permission_key) VALUES ('member','forum.posts.create')",
      )
      .run();
    await db
      .prepare(
        "INSERT INTO site_account_roles(account_id,role_key,grant_source) VALUES ('migration-user','member','system')",
      )
      .run();
    const sessionToken = 'migration-cookie-token';
    await db
      .prepare(
        "INSERT INTO forum_sessions(token_hash,csrf_token,account_id,expires_at) VALUES (?1,'csrf-test','migration-user',datetime('now','+1 hour'))",
      )
      .bind(createHash('sha256').update(sessionToken).digest('hex'))
      .run();
    const requestUri = (
      await db
        .prepare(
          'SELECT request_hash FROM atproto_oauth_requests ORDER BY rowid DESC LIMIT 1',
        )
        .first()
    ).request_hash;
    // A fresh request is needed because only the hash is stored.
    const freshAssertion = () =>
      signedJwt(
        { alg: 'ES256', kid: 'client-key' },
        {
          iss: clientId,
          sub: clientId,
          aud: 'http://localhost',
          iat: nowSeconds,
          exp: nowSeconds + 120,
          jti: randomUUID(),
        },
      );
    const freshForm = new URLSearchParams(oauthForm);
    freshForm.set('client_assertion', freshAssertion());
    freshForm.set(
      'code_challenge',
      createHash('sha256').update('b'.repeat(43)).digest('base64url'),
    );
    const freshPush = await push(freshForm);
    assert.equal(freshPush.status, 201);
    const freshUri = (await freshPush.json()).request_uri;
    assert.equal(requestUri?.length, 64);
    const authorizeQuery = new URLSearchParams({
      request_uri: freshUri,
      client_id: clientId,
    });
    const authorizePage = await mf.dispatchFetch(
      'http://localhost/oauth/authorize?' + authorizeQuery,
      {
        headers: { Cookie: 'forum_session=' + sessionToken },
      },
    );
    const csrf = /name="csrf" value="([^"]+)"/.exec(
      await authorizePage.text(),
    )?.[1];
    assert.ok(csrf);
    const consent = await mf.dispatchFetch('http://localhost/oauth/authorize', {
      method: 'POST',
      redirect: 'manual',
      headers: {
        Origin: 'http://localhost',
        Cookie: 'forum_session=' + sessionToken,
      },
      body: new URLSearchParams({
        ...Object.fromEntries(authorizeQuery),
        csrf,
        action: 'approve',
      }),
    });
    assert.equal(consent.status, 303, await consent.clone().text());
    const code = new URL(consent.headers.get('location')).searchParams.get(
      'code',
    );
    assert.ok(code);
    const exchange = (fields) =>
      mf.dispatchFetch('http://localhost/oauth/token', {
        method: 'POST',
        headers: {
          DPoP: signedJwt(
            { typ: 'dpop+jwt', alg: 'ES256', jwk: oauthJwk },
            {
              htm: 'POST',
              htu: 'http://localhost/oauth/token',
              iat: nowSeconds,
              jti: randomUUID(),
              nonce,
            },
          ),
        },
        body: new URLSearchParams({
          ...fields,
          client_id: clientId,
          client_assertion_type:
            'urn:ietf:params:oauth:client-assertion-type:jwt-bearer',
          client_assertion: freshAssertion(),
        }),
      });
    const exchanged = await exchange({
      grant_type: 'authorization_code',
      code,
      redirect_uri: 'https://client.example.com/callback',
      code_verifier: 'b'.repeat(43),
    });
    assert.equal(exchanged.status, 200, await exchanged.clone().text());
    const issued = await exchanged.json();
    assert.ok(issued.access_token && issued.refresh_token);
    const refreshed = await exchange({
      grant_type: 'refresh_token',
      refresh_token: issued.refresh_token,
    });
    assert.equal(refreshed.status, 200, await refreshed.clone().text());
    const refreshedTokens = await refreshed.json();
    assert.notEqual(refreshedTokens.refresh_token, issued.refresh_token);
    const scopedToken = refreshedTokens.access_token;
    const socialWrite = (
      path,
      {
        origin = 'http://localhost',
        ip = true,
        cookie = true,
        csrf = false,
        type = 'application/json',
        body = '{}',
        method = 'POST',
      } = {},
    ) =>
      mf.dispatchFetch('http://localhost' + path, {
        method,
        headers: {
          Origin: origin,
          ...(ip ? { 'CF-Connecting-IP': '192.0.2.3' } : {}),
          ...(cookie ? { Cookie: 'forum_session=' + sessionToken } : {}),
          ...(csrf ? { 'X-CSRF-Token': 'csrf-test' } : {}),
          'Content-Type': type,
        },
        ...(method === 'POST' ? { body } : {}),
      });
    const authRequest = (
      path,
      {
        method = 'POST',
        origin = 'http://localhost',
        cookie = true,
        csrf = true,
        type = 'application/json',
        body = '{}',
      } = {},
    ) =>
      mf.dispatchFetch('http://localhost' + path, {
        method,
        headers: {
          Origin: origin,
          'CF-Connecting-IP': '192.0.2.13',
          'Content-Type': type,
          ...(cookie ? { Cookie: 'forum_session=' + sessionToken } : {}),
          ...(csrf ? { 'X-CSRF-Token': 'csrf-test' } : {}),
        },
        ...(method === 'POST' ? { body } : {}),
      });
    const passwordRoutes = [
      '/xrpc/com.atproto.server.createAppPassword',
      '/xrpc/com.atproto.server.revokeAppPassword',
      '/xrpc/com.atproto.server.listAppPasswords',
    ];
    for (const path of passwordRoutes) {
      assert.equal(
        (await authRequest(path, { origin: 'https://untrusted.example' }))
          .status,
        403,
      );
      assert.equal(
        (await authRequest(path, { method: 'OPTIONS' })).status,
        204,
      );
      assert.equal(
        (
          await authRequest(path, {
            method: path.includes('list') ? 'POST' : 'GET',
          })
        ).status,
        405,
      );
      assert.equal(
        (
          await authRequest(path, {
            method: path.includes('list') ? 'GET' : 'POST',
            cookie: false,
          })
        ).status,
        401,
      );
    }
    for (const path of passwordRoutes.slice(0, 2)) {
      for (const [options, status] of [
        [{ csrf: false }, 403],
        [{ type: 'text/plain' }, 415],
        [{ body: 'x'.repeat(2050) }, 413],
        [{ body: '{' }, 400],
      ])
        assert.equal((await authRequest(path, options)).status, status);
    }
    const createPassword = (name) =>
      authRequest(passwordRoutes[0], { body: JSON.stringify({ name }) });
    const revokePassword = (name) =>
      authRequest(passwordRoutes[1], { body: JSON.stringify({ name }) });
    assert.equal((await createPassword(' ')).status, 400);
    assert.equal((await createPassword('x'.repeat(101))).status, 400);
    assert.equal((await createPassword('coverage')).status, 200);
    assert.equal((await createPassword('coverage')).status, 409);
    const listedPasswords = await authRequest(passwordRoutes[2], {
      method: 'GET',
    });
    assert.ok(
      (await listedPasswords.json()).passwords.some(
        (p) => p.name === 'coverage',
      ),
    );
    assert.equal((await revokePassword('coverage')).status, 200);
    assert.equal((await revokePassword('coverage')).status, 404);
    const mobile = '/auth/mobile/exchange';
    assert.equal(
      (await authRequest(mobile, { origin: 'https://untrusted.example' }))
        .status,
      403,
    );
    assert.equal(
      (await authRequest(mobile, { method: 'OPTIONS' })).status,
      204,
    );
    assert.equal((await authRequest(mobile, { method: 'GET' })).status, 405);
    assert.equal(
      (await authRequest(mobile, { body: 'x'.repeat(1025) })).status,
      400,
    );
    assert.equal((await authRequest(mobile, { body: '{}' })).status, 400);
    assert.equal(
      (
        await authRequest(mobile, {
          body: JSON.stringify({ code: 'x'.repeat(64) }),
        })
      ).status,
      401,
    );
    for (const [options, status] of [
      [{ origin: 'https://untrusted.example' }, 403],
      [{ type: 'text/plain' }, 415],
      [{ cookie: false }, 401],
      [{}, 403],
      [{ csrf: true, body: '{' }, 400],
      [{ csrf: true, body: 'x'.repeat(65536) }, 413],
    ]) {
      const result = await socialWrite('/social/posts', options);
      assert.equal(result.status, status, JSON.stringify(options));
    }
    for (const [path, options, status] of [
      ['/social/media', { origin: 'https://untrusted.example' }, 403],
      ['/social/media', { csrf: true, type: 'text/plain' }, 415],
      ['/social/posts/00000000-0000-4000-8000-000000000001/reaction', {}, 403],
    ]) {
      const result = await socialWrite(path, options);
      assert.equal(result.status, status, path);
    }
    const validPost = { title: 'Teste', bodyMarkdown: 'Conteúdo de teste' };
    for (const [payload, code] of [
      [{ ...validPost, title: '' }, 'INVALID_CONTENT'],
      [{ ...validPost, postType: 'unknown' }, 'INVALID_CONTENT'],
      [
        { ...validPost, projectUrl: 'http://example.com' },
        'INVALID_PROJECT_URL',
      ],
      [{ ...validPost, quotePostId: 'not-a-uuid' }, 'INVALID_QUOTE'],
    ]) {
      const result = await socialWrite('/social/posts', {
        csrf: true,
        body: JSON.stringify(payload),
      });
      assert.equal(result.status, 400, code);
      assert.equal((await result.json()).code, code);
    }
    await db
      .prepare("DELETE FROM site_role_permissions WHERE role_key='member'")
      .run();
    const forbidden = await socialWrite('/social/posts', {
      csrf: true,
      body: JSON.stringify(validPost),
    });
    assert.equal(forbidden.status, 403);
    assert.equal((await forbidden.json()).code, 'FORBIDDEN');
    await db
      .prepare(
        "UPDATE forum_accounts SET status='suspended' WHERE id='migration-user'",
      )
      .run();
    assert.equal(
      (await socialWrite('/social/posts', { csrf: true })).status,
      403,
    );
    await db
      .prepare(
        "UPDATE forum_accounts SET status='active' WHERE id='migration-user'",
      )
      .run();
    const signup = (email, handle) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.server.createAccount',
        {
          method: 'POST',
          headers: {
            Origin: 'https://www.baudeberries.com',
            'Content-Type': 'application/json',
            'CF-Connecting-IP': '192.0.2.4',
          },
          body: JSON.stringify({
            email,
            handle,
            password,
            ageConfirmed: true,
            termsAccepted: true,
            termsVersion: '2026-12-08',
          }),
        },
      );
    const pendingSignup = await signup(
      'new-signup@example.com',
      'new-signup.social.baudeberries.com',
    );
    assert.equal(pendingSignup.status, 400, await pendingSignup.clone().text());
    assert.equal(
      (await pendingSignup.json()).error,
      'EmailVerificationRequired',
    );
    assert.match(confirmation, /^[a-f0-9]{64}$/);
    const emailToken = await db
      .prepare(
        "SELECT return_origin FROM forum_email_tokens WHERE email='new-signup@example.com'",
      )
      .first();
    assert.equal(emailToken.return_origin, 'https://www.baudeberries.com');
    mailFails = true;
    const failedSignup = await signup(
      'failed-signup@example.com',
      'failed-signup.social.baudeberries.com',
    );
    assert.equal(failedSignup.status, 502, await failedSignup.clone().text());
    mailFails = false;
    // Missing rate-limit bindings must fail closed for production writes.
    const exampleId = '00000000-0000-4000-8000-000000000001';
    for (const [path, method] of [
      ['/auth/email/register', 'POST'],
      ['/auth/email/login', 'POST'],
      ['/auth/mobile/exchange', 'POST'],
      ['/auth/logout', 'POST'],
      ['/auth/account', 'PATCH'],
      ['/social/posts', 'POST'],
      ['/social/media', 'POST'],

      ['/social/notifications', 'GET'],
      ['/social/profiles/test', 'GET'],
      ['/social/posts/' + exampleId, 'PATCH'],
      ['/social/posts/' + exampleId + '/comments', 'POST'],
      ['/social/posts/' + exampleId + '/report', 'POST'],
      ['/social/posts/' + exampleId + '/reaction', 'POST'],
      ['/social/accounts/' + exampleId + '/follow', 'POST'],
      ['/xrpc/com.atproto.server.createAccount', 'POST'],
      ['/xrpc/com.atproto.server.createSession', 'POST'],
      ['/xrpc/com.atproto.server.reserveSigningKey', 'POST'],
      ['/xrpc/com.atproto.identity.refreshIdentity', 'POST'],
      ['/xrpc/com.atproto.sync.requestCrawl', 'POST'],
    ]) {
      const result = await mf.dispatchFetch(
        'http://localhost/__unbound' + path,
        {
          method,
          headers: {
            Origin: 'http://localhost',
            'Content-Type': 'application/json',
          },
          ...(method === 'GET' ? {} : { body: '{}' }),
        },
      );
      assert.equal(
        result.status,
        429,
        path + ': ' + (await result.clone().text()),
      );
    }
    const lexicon =
      '/xrpc/com.atproto.lexicon.resolveLexicon?nsid=com.example.test';
    for (const [prefix, method, origin, status] of [
      ['', 'GET', 'https://untrusted.example', 403],
      ['', 'POST', 'http://localhost', 405],
      ['/__unbound', 'GET', 'http://localhost', 429],
    ]) {
      const response = await mf.dispatchFetch(
        'http://localhost' + prefix + lexicon,
        {
          method,
          headers: { Origin: origin },
        },
      );
      assert.equal(response.status, status);
    }
    for (const path of [
      '/xrpc/tools.ozone.server.getConfig',
      '/xrpc/tools.ozone.server.getCapabilities',
      '/xrpc/app.bsky.ageassurance.getState?countryCode=BR',
      '/xrpc/app.bsky.feed.searchTopics',
      '/xrpc/app.bsky.unspecced.getTrends',
    ]) {
      for (const [method, headers, status] of [
        ['GET', { Origin: 'https://untrusted.example' }, 403],
        ['POST', { Origin: 'http://localhost' }, 405],
        [
          'GET',
          { Origin: 'http://localhost', Authorization: 'Bearer invalid' },
          401,
        ],
      ]) {
        const result = await mf.dispatchFetch('http://localhost' + path, {
          method,
          headers,
        });
        if (method === 'POST') {
          assert.ok(
            [401, 403, status].includes(result.status),
            path + ' rejected method',
          );
        } else {
          assert.equal(
            result.status,
            status,
            path +
              ' ' +
              method +
              ' ' +
              JSON.stringify(headers) +
              ': ' +
              (await result.clone().text()),
          );
        }
      }
    }
    const requestCrawl = (body, method = 'POST') =>
      mf.dispatchFetch('http://localhost/xrpc/com.atproto.sync.requestCrawl', {
        method,
        headers: {
          'Content-Type': 'application/json',
          'CF-Connecting-IP': '192.0.2.5',
        },
        ...(method === 'POST' ? { body: JSON.stringify(body) } : {}),
      });
    assert.equal((await requestCrawl({}, 'GET')).status, 405);
    for (const body of [
      {},
      { hostname: '127.0.0.1' },
      { hostname: 'UPPER.example.com' },
      { hostname: 'x'.repeat(5000) },
    ]) {
      assert.equal((await requestCrawl(body)).status, 400);
    }
    assert.equal(
      (await requestCrawl({ hostname: 'crawl.example.com' })).status,
      200,
    );
    await db
      .prepare(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<1000) INSERT INTO atproto_crawl_hosts(hostname) SELECT 'fixture-' || i || '.example.com' FROM n",
      )
      .run();
    const capacity = await requestCrawl({ hostname: 'overflow.example.com' });
    assert.equal(capacity.status, 503);
    assert.equal((await capacity.json()).error, 'RelayCapacityExceeded');
    assert.equal(
      (await requestCrawl({ hostname: 'crawl.example.com' })).status,
      200,
    );
    await db
      .prepare(
        "DELETE FROM atproto_crawl_hosts WHERE hostname LIKE 'fixture-%' OR hostname='crawl.example.com'",
      )
      .run();
    await testScheduledModeration(db, run, issuer);
    const adminRevoke = (body, bearer = token, method = 'POST') =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.temp.revokeAccountCredentials',
        {
          method,
          headers: {
            'Content-Type': 'application/json',
            'CF-Connecting-IP': '192.0.2.12',
            ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
          },
          ...(method === 'POST' ? { body: JSON.stringify(body) } : {}),
        },
      );
    assert.equal((await adminRevoke({}, token, 'GET')).status, 405);
    assert.equal((await adminRevoke({}, '')).status, 401);
    assert.equal((await adminRevoke({}, 'invalid')).status, 401);
    await db
      .prepare(
        "INSERT INTO site_account_roles(account_id,role_key,grant_source) VALUES ('plc-user','member','system')",
      )
      .run();
    assert.equal((await adminRevoke({ account: 'graph-a' })).status, 403);
    await db
      .prepare(
        "INSERT INTO site_permissions(permission_key,description) VALUES ('site.accounts.delete','Delete accounts')",
      )
      .run();
    await db
      .prepare(
        "INSERT INTO site_role_permissions(role_key,permission_key) VALUES ('member','site.accounts.delete')",
      )
      .run();
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,display_name,handle,atproto_did,age_attested_at) VALUES ('revoke-target','local','revoke-target','Target','revoke-target','did:web:api.baudeberries.com:users:revoke-target',CURRENT_TIMESTAMP)",
      )
      .run();
    assert.equal(
      (await adminRevoke({ padding: 'x'.repeat(4096) })).status,
      413,
    );
    assert.equal((await adminRevoke({})).status, 400);
    assert.equal((await adminRevoke({ account: 'missing' })).status, 400);
    const revoked = await adminRevoke({
      account: 'did:web:api.baudeberries.com:users:revoke-target',
    });
    assert.equal(revoked.status, 200, await revoked.clone().text());
    assert.equal(
      (
        await db
          .prepare(
            "SELECT COUNT(*) AS n FROM atproto_admin_audit WHERE action='revokeAccountCredentials'",
          )
          .first()
      ).n,
      1,
    );
    await db
      .prepare("DELETE FROM site_account_roles WHERE account_id='plc-user'")
      .run();
    await db
      .prepare(
        "DELETE FROM site_role_permissions WHERE permission_key='site.accounts.delete'",
      )
      .run();
    // Exercise conversation projections, cursor boundaries and per-account read state.
    const chat = (method, input = {}, write = false, bearer = token) => {
      const query = write ? '' : '?' + new URLSearchParams(input);
      return mf.dispatchFetch(
        'http://localhost/xrpc/chat.bsky.convo.' + method + query,
        {
          method: write ? 'POST' : 'GET',
          headers: {
            Origin: 'http://localhost',
            'CF-Connecting-IP': '192.0.2.14',
            ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
            ...(write ? { 'Content-Type': 'application/json' } : {}),
          },
          ...(write ? { body: JSON.stringify(input) } : {}),
        },
      );
    };
    const members = new URLSearchParams([
      ['members', issuer],
      ['members', 'did:web:api.baudeberries.com:users:migration-user'],
    ]);
    // O destinatário segue o remetente para permitir a primeira conversa.
    await db
      .prepare(
        "INSERT INTO forum_follows(follower_account_id,followed_account_id) VALUES ('migration-user','plc-user')",
      )
      .run();
    const chatCreate = await chat('getConvoForMembers', members);
    await db
      .prepare(
        "DELETE FROM forum_follows WHERE follower_account_id='migration-user' AND followed_account_id='plc-user'",
      )
      .run();
    assert.equal(chatCreate.status, 200, await chatCreate.clone().text());
    const convoId = (await chatCreate.json()).convo.id;
    const send = (text) =>
      chat('sendMessage', { convoId, message: { text } }, true);
    const firstMessage = await send('first');
    assert.equal(firstMessage.status, 200);
    const messageId = (await firstMessage.json()).id;
    assert.equal((await send('second')).status, 200);
    assert.equal(
      (await chat('addReaction', { convoId, messageId, value: '👍' }, true))
        .status,
      200,
    );
    assert.equal(
      (await chat('removeReaction', { convoId, messageId, value: '👍' }, true))
        .status,
      200,
    );
    assert.equal(
      (await chat('addReaction', { convoId, messageId }, true)).status,
      400,
    );
    assert.equal(
      (
        await chat(
          'deleteMessageForSelf',
          { convoId, messageId: 'missing' },
          true,
        )
      ).status,
      404,
    );
    assert.equal(
      (await chat('sendMessageBatch', { items: [] }, true)).status,
      400,
    );
    const batch = await chat(
      'sendMessageBatch',
      {
        items: [{ convoId, message: { text: 'batch' } }],
      },
      true,
    );
    assert.equal(batch.status, 200);
    assert.equal((await batch.json()).items.length, 1);
    const localDid = (
      await db
        .prepare("SELECT atproto_did FROM forum_accounts WHERE id='local'")
        .first()
    ).atproto_did;
    await db
      .prepare("UPDATE forum_accounts SET handle='local-test' WHERE id='local'")
      .run();
    await db
      .prepare(
        "INSERT INTO forum_follows(follower_account_id,followed_account_id) VALUES ('local','plc-user')",
      )
      .run();
    const secondConvo = await chat(
      'getConvoForMembers',
      new URLSearchParams([
        ['members', issuer],
        ['members', localDid],
      ]),
    );
    await db
      .prepare(
        "DELETE FROM forum_follows WHERE follower_account_id='local' AND followed_account_id='plc-user'",
      )
      .run();
    assert.equal(secondConvo.status, 200, await secondConvo.clone().text());
    const convoPage = await chat('listConvos', { limit: '1' });
    const convos = await convoPage.json();
    assert.ok(convos.cursor && convos.convos.length === 1);
    const convoNext = await chat('listConvos', {
      limit: '1',
      cursor: convos.cursor,
    });
    assert.equal((await convoNext.json()).convos.length, 1);
    const page = await chat('getMessages', { convoId, limit: '1' });
    assert.equal(page.status, 200);
    const messages = await page.json();
    assert.ok(messages.cursor && messages.messages.length === 1);
    const next = await chat('getMessages', {
      convoId,
      limit: '1',
      cursor: messages.cursor,
    });
    assert.equal((await next.json()).messages.length, 1);
    assert.equal(
      (await chat('getMessages', { convoId, cursor: '-1' })).status,
      400,
    );
    assert.equal(
      (await chat('getMessages', { convoId, limit: '0' })).status,
      400,
    );
    assert.equal((await chat('listConvos', { status: 'left' })).status, 400);
    assert.equal((await chat('listConvoRequests')).status, 200);
    assert.equal((await chat('getUnreadCounts')).status, 200);
    assert.equal(
      (await chat('updateAllRead', { status: 'bad' }, true)).status,
      400,
    );
    assert.equal(
      (await chat('updateAllRead', { status: 'accepted' }, true)).status,
      200,
    );
    assert.equal((await chat('getLog', { cursor: '-1' })).status, 400);
    const log = await chat('getLog');
    assert.ok((await log.json()).logs.length > 0);
    assert.equal((await chat('getConvo', { convoId }, false, '')).status, 401);
    assert.equal((await chat('getConvo', { convoId: 'missing' })).status, 404);
    assert.equal((await chat('lockConvo', { convoId }, true)).status, 403);
    assert.equal(
      (
        await chat(
          'getConvoAvailability',
          new URLSearchParams([
            ['members', issuer],
            ['members', 'did:plc:missing'],
          ]),
        )
      ).status,
      200,
    );
    // Verify Ozone report assignments, closure validation and permission boundaries.
    await db
      .prepare(
        "INSERT INTO ozone_team_members(account_id,role) VALUES ('plc-user','admin'),('migration-user','moderator')",
      )
      .run();
    await db
      .prepare(
        "INSERT OR IGNORE INTO site_account_roles(account_id,role_key,grant_source) VALUES ('plc-user','member','system')",
      )
      .run();
    const ozone = (method, payload, bearer = token, write = true) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/tools.ozone.report.' +
          method +
          (write ? '' : '?' + new URLSearchParams(payload)),
        {
          method: write ? 'POST' : 'GET',
          headers: {
            Origin: 'http://localhost',
            'CF-Connecting-IP': '192.0.2.15',
            'Content-Type': 'application/json',
            ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
          },
          ...(write ? { body: JSON.stringify(payload) } : {}),
        },
      );
    const report = await mf.dispatchFetch(
      'http://localhost/xrpc/com.atproto.moderation.createReport',
      {
        method: 'POST',
        headers: {
          Authorization: 'Bearer ' + token,
          'Content-Type': 'application/json',
          'CF-Connecting-IP': '192.0.2.15',
        },
        body: JSON.stringify({
          reasonType: 'com.atproto.moderation.defs#reasonSpam',
          subject: {
            $type: 'com.atproto.admin.defs#repoRef',
            did: 'did:web:api.baudeberries.com:users:migration-user',
          },
          reason: 'Coverage report',
        }),
      },
    );
    assert.equal(report.status, 200, await report.clone().text());
    const reportId = (await report.json()).id;
    assert.ok(Number.isInteger(reportId));
    for (const payload of [
      {},
      { reportId: -1 },
      { reportId, queueId: 0 },
      { reportId, queueId: 999999 },
      { reportId, did: 'did:plc:missing' },
    ])
      assert.equal((await ozone('assignModerator', payload)).status, 400);
    assert.equal((await ozone('unassignModerator', { reportId })).status, 400);
    assert.equal(
      (await ozone('assignModerator', { reportId, isPermanent: true })).status,
      200,
    );
    assert.equal((await ozone('assignModerator', { reportId })).status, 200);
    const otherDid = 'did:web:api.baudeberries.com:users:migration-user';
    const conflict = await ozone('assignModerator', {
      reportId,
      did: otherDid,
    });
    assert.equal((await conflict.json()).error, 'AlreadyAssigned');
    const assignments = await ozone(
      'getAssignments',
      { reportIds: String(reportId) },
      token,
      false,
    );
    assert.equal(assignments.status, 200);
    assert.ok(
      (await assignments.json()).assignments.some(
        (a) => a.reportId === reportId,
      ),
    );
    assert.equal((await ozone('unassignModerator', { reportId })).status, 200);
    for (const extra of [
      { subject: 'bad' },
      { subject: otherDid, reportId: -1 },
      { subject: otherDid, actionEventId: -1 },
      { subject: otherDid, actionEventId: 999999 },
      { subject: otherDid, reportTypes: 'bad' },
      { subject: otherDid, internalNote: 1 },
      { subject: otherDid, isAutomated: 'yes' },
    ])
      assert.equal(
        (await ozone('closeReports', extra)).status,
        400,
        JSON.stringify(extra),
      );
    const closed = await ozone('closeReports', {
      subject: otherDid,
      reportId,
      internalNote: 'Reviewed',
      isAutomated: true,
    });
    assert.equal(closed.status, 200, await closed.clone().text());
    assert.ok((await closed.json()).reportIds.includes(reportId));
    await db
      .prepare(
        "DELETE FROM ozone_team_members WHERE account_id IN ('plc-user','migration-user')",
      )
      .run();
    await db
      .prepare("DELETE FROM site_account_roles WHERE account_id='plc-user'")
      .run();
    const readEndpoint = (
      path,
      method = 'GET',
      bearer,
      origin = 'http://localhost',
    ) =>
      mf.dispatchFetch('http://localhost/xrpc/' + path, {
        method,
        headers: {
          Origin: origin,
          ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
        },
      });
    for (const path of [
      'app.bsky.feed.searchTopics',
      'app.bsky.unspecced.getTrends',
    ]) {
      assert.equal((await readEndpoint(path, 'OPTIONS')).status, 204);
      assert.equal((await readEndpoint(path, 'POST')).status, 405);
      assert.equal(
        (
          await readEndpoint(
            path,
            'GET',
            undefined,
            'https://untrusted.example',
          )
        ).status,
        403,
      );
      assert.equal((await readEndpoint(path, 'GET', 'invalid')).status, 401);
      assert.equal((await readEndpoint(path, 'GET', token)).status, 200);
    }
    assert.equal(
      (await readEndpoint('app.bsky.feed.searchTopics?limit=0')).status,
      400,
    );
    for (const [path, method, bearer, status] of [
      ['app.bsky.ageassurance.getConfig', 'GET', undefined, 200],
      ['app.bsky.ageassurance.getState', 'GET', undefined, 401],
      ['app.bsky.ageassurance.getState', 'GET', token, 400],
      ['app.bsky.ageassurance.getState?countryCode=BR', 'GET', token, 200],
      ['app.bsky.ageassurance.begin', 'POST', token, 501],
      ['app.bsky.unspecced.getAgeAssuranceState', 'GET', token, 200],
      ['app.bsky.unspecced.initAgeAssurance', 'POST', token, 501],
    ])
      assert.equal(
        (await readEndpoint(path, method, bearer)).status,
        status,
        path,
      );
    assert.equal(
      (await mf.dispatchFetch('http://localhost/__local/bindings')).status,
      404,
    );
    for (const [variant, expected] of [
      ['ok', 200],
      ['no-db', 500],
      ['empty-db', 500],
      ['no-r2', 500],
      ['no-relay', 500],
    ]) {
      const probe = await mf.dispatchFetch(
        'http://localhost/__probe/' + variant,
      );
      assert.equal(
        probe.status,
        expected,
        variant + ' ' + (await probe.clone().text()),
      );
    }
    const recordAction = (method, body, bearer = token) =>
      mf.dispatchFetch('http://localhost/xrpc/com.atproto.repo.' + method, {
        method: 'POST',
        headers: {
          Origin: 'http://localhost',
          'Content-Type': 'application/json',
          'CF-Connecting-IP': '192.0.2.11',
          ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
        },
        body: JSON.stringify(body),
      });
    const postRecord = {
      $type: 'app.bsky.feed.post',
      text: 'fixture',
      createdAt: '2026-12-17T00:00:00.000Z',
      tags: ['coveragegame'],
    };
    const createWrite = {
      $type: 'com.atproto.repo.applyWrites#create',
      collection: 'app.bsky.feed.post',
      rkey: 'fixture',
      value: postRecord,
    };
    for (const [method, body, bearer, status, error] of [
      ['createRecord', {}, '', 401, 'AuthenticationRequired'],
      ['createRecord', {}, 'invalid', 401, 'InvalidToken'],
      ['createRecord', {}, token, 400, 'InvalidRequest'],
      ['createRecord', { repo: 'did:plc:other' }, token, 403, 'Forbidden'],
      [
        'applyWrites',
        { repo: issuer, writes: [] },
        token,
        400,
        'InvalidRequest',
      ],
      [
        'applyWrites',
        { repo: issuer, writes: [{}] },
        token,
        400,
        'InvalidRequest',
      ],
      [
        'applyWrites',
        { repo: issuer, writes: [createWrite, createWrite] },
        token,
        400,
        'InvalidRequest',
      ],
      [
        'deleteRecord',
        { repo: issuer, collection: 'app.bsky.feed.post' },
        token,
        400,
        'InvalidRequest',
      ],
      [
        'deleteRecord',
        { repo: issuer, collection: 'app.bsky.feed.post', rkey: 'missing' },
        token,
        400,
        'RecordNotFound',
      ],
      [
        'createRecord',
        {
          repo: issuer,
          collection: 'invalid',
          rkey: 'fixture',
          record: postRecord,
        },
        token,
        400,
        'InvalidRequest',
      ],
      [
        'createRecord',
        {
          repo: issuer,
          collection: 'app.bsky.feed.threadgate',
          rkey: 'fixture',
          record: {},
        },
        token,
        400,
        'InvalidRecord',
      ],
    ]) {
      const response = await recordAction(method, body, bearer);
      assert.equal(
        response.status,
        status,
        method + ' ' + JSON.stringify(body),
      );
      assert.equal((await response.json()).error, error);
    }
    const createRecord = await recordAction('createRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture',
      record: postRecord,
    });
    assert.equal(createRecord.status, 200, await createRecord.clone().text());
    const createdRecord = await createRecord.json();
    assert.ok(createdRecord.cid);
    const reference = { uri: createdRecord.uri, cid: createdRecord.cid };
    // Exercise public engagement cursors and owner-only liked feeds in the production Worker.
    for (const [collection, rkey] of [
      ['app.bsky.feed.like', 'fixture-like-1'],
      ['app.bsky.feed.repost', 'fixture-repost'],
    ]) {
      const created = await recordAction('createRecord', {
        repo: issuer,
        collection,
        rkey,
        record: {
          $type: collection,
          subject: reference,
          createdAt: postRecord.createdAt,
        },
      });
      assert.equal(created.status, 200, await created.clone().text());
    }
    // A second actor supplies the second public like for cursor pagination.
    await db
      .prepare(
        "INSERT INTO atproto_repo_records(account_id,collection,rkey,cid,value_json) VALUES ('migration-user','app.bsky.feed.like','fixture-like-2',?1,?2)",
      )
      .bind(
        reference.cid,
        JSON.stringify({
          $type: 'app.bsky.feed.like',
          subject: reference,
          createdAt: postRecord.createdAt,
        }),
      )
      .run();
    const engagement = (method, params, bearer) =>
      readEndpoint(
        'app.bsky.feed.' + method + '?' + new URLSearchParams(params),
        'GET',
        bearer,
      );
    for (const [method, field] of [
      ['getLikes', 'likes'],
      ['getRepostedBy', 'repostedBy'],
    ]) {
      assert.equal((await engagement(method, { uri: 'bad' })).status, 400);
      assert.equal(
        (await engagement(method, { uri: reference.uri, cursor: 'bad' }))
          .status,
        400,
      );
      assert.equal(
        (await engagement(method, { uri: reference.uri, limit: '0' })).status,
        400,
      );
      const first = await engagement(method, {
        uri: reference.uri,
        limit: '1',
      });
      assert.equal(first.status, 200, await first.clone().text());
      const page = await first.json();
      assert.equal(page[field].length, 1);
      if (method === 'getLikes') {
        assert.ok(page.cursor);
        const second = await engagement(method, {
          uri: reference.uri,
          limit: '1',
          cursor: page.cursor,
        });
        assert.equal((await second.json())[field].length, 1);
      }
    }
    for (const [params, bearer, status] of [
      [{ actor: issuer }, undefined, 401],
      [{ actor: issuer, cursor: 'bad' }, token, 400],
      [{ actor: 'did:plc:missing' }, token, 400],
      [{ actor: 'migration', limit: '0' }, token, 400],
      [{ actor: 'migration' }, token, 403],
    ])
      assert.equal(
        (await engagement('getActorLikes', params, bearer)).status,
        status,
      );
    const secondPost = await recordAction('createRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture-second',
      record: { ...postRecord, text: 'second fixture' },
    });
    assert.equal(secondPost.status, 200, await secondPost.clone().text());
    const secondRef = await secondPost.json();
    const extraLike = await recordAction('createRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.like',
      rkey: 'fixture-like-other',
      record: {
        $type: 'app.bsky.feed.like',
        subject: { uri: secondRef.uri, cid: secondRef.cid },
        createdAt: postRecord.createdAt,
      },
    });
    assert.equal(extraLike.status, 200, await extraLike.clone().text());
    const ownLikes = await engagement(
      'getActorLikes',
      { actor: issuer, limit: '1' },
      token,
    );
    assert.equal(ownLikes.status, 200, await ownLikes.clone().text());
    const ownPage = await ownLikes.json();
    assert.ok(ownPage.cursor && ownPage.feed.length === 1);
    const ownNext = await engagement(
      'getActorLikes',
      { actor: issuer, limit: '1', cursor: ownPage.cursor },
      token,
    );
    assert.equal((await ownNext.json()).feed.length, 1);
    for (const [collection, rkey] of [
      ['app.bsky.feed.like', 'fixture-like-1'],
      ['app.bsky.feed.like', 'fixture-like-other'],
      ['app.bsky.feed.repost', 'fixture-repost'],
      ['app.bsky.feed.post', 'fixture-second'],
    ]) {
      const deleted = await recordAction('deleteRecord', {
        repo: issuer,
        collection,
        rkey,
      });
      assert.equal(deleted.status, 200, await deleted.clone().text());
    }
    await db
      .prepare(
        "DELETE FROM atproto_repo_records WHERE account_id='migration-user' AND rkey='fixture-like-2'",
      )
      .run();
    const replyRecord = await recordAction('createRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture-reply',
      record: {
        $type: 'app.bsky.feed.post',
        text: 'reply',
        createdAt: postRecord.createdAt,
        reply: { root: reference, parent: reference },
      },
    });
    assert.equal(replyRecord.status, 200, await replyRecord.clone().text());
    const replyRef = await replyRecord.json();
    const gate = await recordAction('createRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.threadgate',
      rkey: 'fixture',
      record: {
        $type: 'app.bsky.feed.threadgate',
        post: createdRecord.uri,
        createdAt: postRecord.createdAt,
        hiddenReplies: [replyRef.uri],
        allow: [
          { $type: 'app.bsky.feed.threadgate#mentionRule' },
          { $type: 'app.bsky.feed.threadgate#followerRule' },
          { $type: 'app.bsky.feed.threadgate#followingRule' },
        ],
      },
    });
    assert.equal(gate.status, 200, await gate.clone().text());
    const threadRequest = (method, params) =>
      readEndpoint(
        'app.bsky.unspecced.' + method + '?' + new URLSearchParams(params),
      );
    for (const sort of ['oldest', 'newest', 'top']) {
      const thread = await threadRequest('getPostThreadV2', {
        anchor: createdRecord.uri,
        sort,
        below: '4',
      });
      assert.equal(thread.status, 200, await thread.clone().text());
      assert.equal((await thread.json()).thread.length, 1);
    }
    const anchored = await threadRequest('getPostThreadV2', {
      anchor: replyRef.uri,
      above: 'true',
    });
    assert.equal(anchored.status, 200);
    assert.ok((await anchored.json()).thread.length >= 2);
    const other = await threadRequest('getPostThreadOtherV2', {
      anchor: createdRecord.uri,
    });
    assert.equal(other.status, 200);
    assert.ok(
      (await other.json()).thread.some((item) => item.value.hiddenByThreadgate),
    );
    const removeGate = await recordAction('deleteRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.threadgate',
      rkey: 'fixture',
    });
    assert.equal(removeGate.status, 200, await removeGate.clone().text());
    const quote = await recordAction('createRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture-quote',
      record: {
        $type: 'app.bsky.feed.post',
        text: 'quote',
        createdAt: postRecord.createdAt,
        embed: { $type: 'app.bsky.embed.record', record: reference },
      },
    });
    assert.equal(quote.status, 200, await quote.clone().text());
    const quotes = await readEndpoint(
      'app.bsky.feed.getQuotes?' +
        new URLSearchParams({ uri: createdRecord.uri, sort: 'top' }),
    );
    assert.equal(quotes.status, 200, await quotes.clone().text());
    assert.ok((await quotes.json()).posts.length >= 1);
    const removeQuote = await recordAction('deleteRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture-quote',
    });
    assert.equal(removeQuote.status, 200, await removeQuote.clone().text());
    const removeReply = await recordAction('deleteRecord', {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture-reply',
    });
    assert.equal(removeReply.status, 200, await removeReply.clone().text());
    for (const [path, field] of [
      ['app.bsky.unspecced.getTrends', 'trends'],
      ['app.bsky.unspecced.getTrendsSkeleton', 'trends'],
      ['app.bsky.unspecced.getTrendingTopics', 'topics'],
      ['app.bsky.feed.searchTopics?q=coveragegame', 'topics'],
    ]) {
      const response = await readEndpoint(path);
      assert.equal(
        response.status,
        200,
        path + ' ' + (await response.clone().text()),
      );
      const body = await response.json();
      assert.ok(body[field].length > 0, path);
    }
    for (const [method, body, error] of [
      ['createRecord', { record: postRecord }, 'RecordAlreadyExists'],
      ['putRecord', { record: postRecord, swapRecord: 'wrong' }, 'InvalidSwap'],
      ['deleteRecord', { swapRecord: 'wrong' }, 'InvalidSwap'],
    ]) {
      const response = await recordAction(method, {
        repo: issuer,
        collection: 'app.bsky.feed.post',
        rkey: 'fixture',
        ...body,
      });
      assert.equal(
        response.status,
        400,
        method + ' ' + (await response.clone().text()),
      );
      assert.equal((await response.json()).error, error);
    }
    const readRecord = (method, params) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.repo.' +
          method +
          '?' +
          new URLSearchParams(params),
        { headers: { Origin: 'http://localhost' } },
      );
    const recordQuery = {
      repo: issuer,
      collection: 'app.bsky.feed.post',
      rkey: 'fixture',
    };
    assert.equal(
      (await (await readRecord('getRecord', recordQuery)).json()).cid,
      createdRecord.cid,
    );
    assert.equal(
      (await readRecord('getRecord', { ...recordQuery, cid: 'wrong' })).status,
      400,
    );
    assert.equal(
      (await readRecord('listRecords', { ...recordQuery, limit: '101' }))
        .status,
      400,
    );
    for (const reverse of ['true', 'false']) {
      const listed = await (
        await readRecord('listRecords', { ...recordQuery, reverse })
      ).json();
      assert.equal(listed.records.length, 1);
    }
    const deletedRecord = await recordAction('deleteRecord', recordQuery);
    assert.equal(deletedRecord.status, 200, await deletedRecord.clone().text());
    assert.equal((await readRecord('getRecord', recordQuery)).status, 400);
    for (const id of ['graph-a', 'graph-b']) {
      await db
        .prepare(
          "INSERT INTO forum_accounts(id,provider,provider_subject,display_name,handle,atproto_did,age_attested_at) VALUES (?1,'local',?1,?1,?1,?2,CURRENT_TIMESTAMP)",
        )
        .bind(id, 'did:web:api.baudeberries.com:users:' + id)
        .run();
      await db
        .prepare(
          "INSERT INTO forum_follows(follower_account_id,followed_account_id) VALUES (?1,'migration-user')",
        )
        .bind(id)
        .run();
    }
    for (const method of ['getFollowers', 'getFollows']) {
      const graph = (params, verb = 'GET', bearer) =>
        mf.dispatchFetch(
          'http://localhost/xrpc/app.bsky.graph.' +
            method +
            '?' +
            new URLSearchParams(params),
          {
            method: verb,
            headers: {
              Origin: 'http://localhost',
              ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
            },
          },
        );
      assert.equal((await graph({}, 'OPTIONS')).status, 204);
      assert.equal((await graph({}, 'POST')).status, 405);
      for (const params of [
        {},
        { actor: 'migration', limit: '0' },
        { actor: 'migration', limit: '101' },
        { actor: 'migration', sort: 'random' },
        { actor: 'migration', cursor: '!!!' },
        {
          actor: 'migration',
          cursor: Buffer.from(
            JSON.stringify({ rank: -1, createdAt: 'x', accountId: 'x' }),
          ).toString('base64url'),
        },
      ]) {
        assert.equal(
          (await graph(params)).status,
          400,
          method + JSON.stringify(params),
        );
      }
      assert.equal(
        (await graph({ actor: 'migration' }, 'GET', 'invalid')).status,
        401,
      );
    }
    const followers = (params) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/app.bsky.graph.getFollowers?' +
          new URLSearchParams(params),
        { headers: { Origin: 'http://localhost' } },
      );
    for (const sort of ['latest', 'top']) {
      const first = await (
        await followers({ actor: 'migration', limit: '1', sort })
      ).json();
      assert.equal(first.followers.length, 1);
      assert.ok(first.cursor);
      const second = await (
        await followers({
          actor: 'migration',
          limit: '1',
          sort,
          cursor: first.cursor,
        })
      ).json();
      assert.equal(second.followers.length, 1);
      assert.notEqual(second.followers[0].did, first.followers[0].did);
    }
    const space =
      'at:space/did:web:api.baudeberries.com:users:graph-a/com.example.space/managed';
    await db
      .prepare(
        "INSERT INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision) VALUES (?1,'graph-a','com.example.space','managed',?2,'managed','2222222222222')",
      )
      .bind(
        space,
        JSON.stringify({
          $type: 'com.atproto.space.defs#managed',
          managingApp: 'did:web:manager.example.com#svc',
        }),
      )
      .run();
    const spaceCall = (method, payload, verb = 'POST') =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.space.' +
          method +
          (verb === 'GET' ? '?' + new URLSearchParams(payload) : ''),
        {
          method: verb,
          headers: {
            Origin: 'http://localhost',
            Authorization: 'Bearer ' + token,
            'Content-Type': 'application/json',
            'CF-Connecting-IP': '192.0.2.13',
          },
          ...(verb === 'POST' ? { body: JSON.stringify(payload) } : {}),
        },
      );
    const ownerSpace = await spaceCall('createSpace', {
      spaceType: 'com.example.group',
      skey: 'coverage',
      policy: {
        $type: 'com.atproto.memberspace.policy',
        publishPolicy: true,
        publishMembers: true,
      },
    });
    assert.equal(ownerSpace.status, 200, await ownerSpace.clone().text());
    const ownerUri = (await ownerSpace.json()).space;
    const ownerRecord = await spaceCall('createRecord', {
      space: ownerUri,
      repo: issuer,
      collection: 'com.example.note',
      rkey: 'archive',
      record: { $type: 'com.example.note', text: 'archive' },
    });
    assert.equal(ownerRecord.status, 200, await ownerRecord.clone().text());
    const archive = await spaceCall(
      'getRepo',
      { space: ownerUri, repo: issuer },
      'GET',
    );
    assert.equal(archive.status, 200, await archive.clone().text());
    const archiveBytes = Buffer.from(await archive.arrayBuffer());
    assert.deepEqual([...archiveBytes.subarray(0, 4)], [0x2a, 0x6c, 1, 0]);
    const importArchive = (body) =>
      mf.dispatchFetch('http://localhost/xrpc/com.atproto.space.importRepo', {
        method: 'POST',
        headers: {
          Authorization: 'Bearer ' + token,
          'Content-Type': 'application/vnd.dasl.star',
          'CF-Connecting-IP': '192.0.2.13',
        },
        body,
      });
    assert.equal((await importArchive(archiveBytes)).status, 200);
    for (const invalid of [
      Buffer.concat([archiveBytes, Buffer.from([0])]),
      Buffer.from(archiveBytes).fill(0, 0, 1),
    ])
      assert.equal((await importArchive(invalid)).status, 400);
    const spaceRecord = {
      space,
      repo: issuer,
      collection: 'com.example.note',
      rkey: 'first',
      record: { $type: 'com.example.note', text: 'private' },
    };
    // Verify individual space grants using a DPoP-bound OAuth token.
    const setSpaceScope = (scope) =>
      db
        .prepare(
          'UPDATE atproto_oauth_sessions SET effective_scope=?1 WHERE access_hash=?2',
        )
        .bind(scope, createHash('sha256').update(scopedToken).digest('hex'))
        .run();
    const spaceGrant =
      'space:com.example.group?collection=*&action=read&action=create&action=update&action=delete&manage=create&manage=update&manage=delete';
    const scopedSpace = (method, input, verb = 'POST') => {
      const path = '/xrpc/com.atproto.space.' + method;
      return mf.dispatchFetch(
        'http://localhost' +
          path +
          (verb === 'GET' ? '?' + new URLSearchParams(input) : ''),
        {
          method: verb,
          headers: {
            Origin: 'http://localhost',
            'CF-Connecting-IP': '192.0.2.13',
            'Content-Type': Buffer.isBuffer(input)
              ? 'application/vnd.dasl.star'
              : 'application/json',
            Authorization: 'DPoP ' + scopedToken,
            DPoP: signedJwt(
              { typ: 'dpop+jwt', alg: 'ES256', jwk: oauthJwk },
              {
                htm: verb,
                htu: 'http://localhost' + path,
                iat: Math.floor(Date.now() / 1000),
                jti: randomUUID(),
                nonce,
                ath: createHash('sha256')
                  .update(scopedToken)
                  .digest('base64url'),
              },
            ),
          },
          ...(verb === 'POST'
            ? { body: Buffer.isBuffer(input) ? input : JSON.stringify(input) }
            : {}),
        },
      );
    };
    await setSpaceScope('atproto ' + spaceGrant);
    const scopedCreated = await scopedSpace('createSpace', {
      spaceType: 'com.example.group',
      skey: 'scoped',
      policy: {
        $type: 'com.atproto.memberspace.policy',
        publishPolicy: true,
        publishMembers: true,
      },
    });
    assert.equal(scopedCreated.status, 200, await scopedCreated.clone().text());
    const scopedUri = (await scopedCreated.json()).space;
    const scopedRecord = {
      space: scopedUri,
      repo: 'did:web:api.baudeberries.com:users:migration-user',
      collection: 'com.example.note',
      rkey: 'one',
      record: { $type: 'com.example.note', text: 'scoped' },
    };
    const scopedWrite = await scopedSpace('createRecord', scopedRecord);
    assert.equal(scopedWrite.status, 200, await scopedWrite.clone().text());
    assert.equal(
      (
        await scopedSpace(
          'getRecord',
          { ...scopedRecord, record: undefined },
          'GET',
        )
      ).status,
      200,
    );
    assert.equal(
      (
        await scopedSpace(
          'listSpaces',
          {
            spaceType: 'com.example.group',
            spaceDid: scopedRecord.repo,
          },
          'GET',
        )
      ).status,
      200,
    );
    const scopedArchive = await scopedSpace(
      'getRepo',
      { space: scopedUri, repo: scopedRecord.repo },
      'GET',
    );
    assert.equal(scopedArchive.status, 200, await scopedArchive.clone().text());
    const scopedBytes = Buffer.from(await scopedArchive.arrayBuffer());
    assert.equal((await scopedSpace('importRepo', scopedBytes)).status, 200);
    const scopedBatch = await scopedSpace('applyWrites', {
      space: scopedUri,
      repo: scopedRecord.repo,
      writes: [
        {
          $type: 'com.atproto.space.applyWrites#create',
          collection: 'com.example.note',
          rkey: 'two',
          value: scopedRecord.record,
        },
      ],
    });
    assert.equal(scopedBatch.status, 200, await scopedBatch.clone().text());
    assert.equal(
      (
        await scopedSpace('clearRecords', {
          space: scopedUri,
          repo: scopedRecord.repo,
        })
      ).status,
      200,
    );
    await setSpaceScope(
      'atproto space:com.example.group?collection=com.example.note&action=read',
    );
    assert.equal(
      (await scopedSpace('createRecord', { ...scopedRecord, rkey: 'two' }))
        .status,
      403,
    );
    assert.equal(
      (
        await scopedSpace('clearRecords', {
          space: scopedUri,
          repo: scopedRecord.repo,
        })
      ).status,
      403,
    );
    assert.equal((await scopedSpace('importRepo', scopedBytes)).status, 403);
    assert.equal((await scopedSpace('listSpaces', {}, 'GET')).status, 403);
    const spaceCreated = await spaceCall('createRecord', spaceRecord);
    assert.equal(spaceCreated.status, 200, await spaceCreated.clone().text());
    const spaceRead = await spaceCall('getRecord', spaceRecord, 'GET');
    assert.equal(spaceRead.status, 200, await spaceRead.clone().text());
    assert.equal((await spaceRead.json()).value.text, 'private');
    assert.ok(managedChecks >= 2);
    const writeBase = {
      $type: 'com.atproto.space.applyWrites#create',
      collection: 'com.example.note',
      rkey: 'second',
      value: spaceRecord.record,
    };
    const spaceWrite = (writes) =>
      spaceCall('applyWrites', { space, repo: issuer, writes });
    for (const writes of [
      [],
      [{}],
      [{ ...writeBase, collection: 'invalid' }],
      [writeBase, writeBase],
    ]) {
      const invalid = await spaceWrite(writes);
      assert.equal(invalid.status, 400);
    }
    const batchCreated = await spaceWrite([writeBase]);
    assert.equal(batchCreated.status, 200, await batchCreated.clone().text());
    assert.equal(
      (await batchCreated.json()).results[0].$type,
      'com.atproto.space.applyWrites#createResult',
    );
    const batchUpdated = await spaceWrite([
      {
        ...writeBase,
        $type: 'com.atproto.space.applyWrites#update',
        value: { ...spaceRecord.record, text: 'updated' },
      },
    ]);
    assert.equal(batchUpdated.status, 200);
    const batchDeleted = await spaceWrite([
      { ...writeBase, $type: 'com.atproto.space.applyWrites#delete' },
    ]);
    assert.equal(batchDeleted.status, 200);
    const cleared = await spaceCall('clearRecords', { space, repo: issuer });
    assert.equal(cleared.status, 200, await cleared.clone().text());
    managedAccess = { read: false, write: false };
    assert.equal(
      (await spaceCall('getRecord', spaceRecord, 'GET')).status,
      403,
    );
    managedAccess = null;
    assert.equal(
      (await spaceCall('getRecord', spaceRecord, 'GET')).status,
      502,
    );
    managedAccess = { read: true, write: true };
    const authorizeSpace = (payload) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.space.authorizeSpaceSync',
        {
          method: 'POST',
          headers: {
            Origin: 'http://localhost',
            'Content-Type': 'application/json',
            'CF-Connecting-IP': '192.0.2.14',
          },
          body: JSON.stringify(payload),
        },
      );
    const syncInput = {
      space,
      credentialKey:
        'did:key:zDnaepsL7AXenJkVYdkh5KuKsSU7Ykh7kyXaLLU7auN9FWSiZ',
    };
    for (const [changes, error] of [
      [{ clientAttestation: 'not.a.jwt' }, 'InvalidClientAttestation'],
      [{ delegationToken: 'not.a.jwt' }, 'InvalidDelegationToken'],
      [
        { notify: { endpoint: 'http://unsafe.example', token: 'token' } },
        'RegistrationNotConfirmed',
      ],
    ]) {
      const response = await authorizeSpace({ ...syncInput, ...changes });
      assert.equal(response.status, 400, error);
      assert.equal((await response.json()).error, error);
    }
    const authorizedSpace = await authorizeSpace(syncInput);
    assert.equal(
      authorizedSpace.status,
      200,
      await authorizedSpace.clone().text(),
    );
    assert.ok((await authorizedSpace.json()).credential);
    managedAccess = { read: false, write: false };
    assert.equal((await authorizeSpace(syncInput)).status, 400);
    managedAccess = null;
    assert.equal((await authorizeSpace(syncInput)).status, 502);
    managedAccess = { read: true, write: true };
    const registration = await authorizeSpace({
      ...syncInput,
      notify: {
        endpoint: 'https://notify.example.com',
        token: 'fixture-token',
      },
    });
    assert.equal(registration.status, 200, await registration.clone().text());
    assert.equal(
      (await spaceWrite([{ ...writeBase, rkey: 'notify' }])).status,
      200,
    );
    notifyFails = true;
    await run();
    const notifyQueued = await db
      .prepare(
        'SELECT attempts,next_attempt FROM atproto_space_notify_queue WHERE space_uri=?1',
      )
      .bind(space)
      .first();
    assert.equal(notifyQueued.attempts, 1);
    assert.ok(notifyQueued.next_attempt > Math.floor(Date.now() / 1000));
    notifyFails = false;
    await db
      .prepare(
        'UPDATE atproto_space_notify_queue SET next_attempt=0 WHERE space_uri=?1',
      )
      .bind(space)
      .run();
    await run();
    assert.equal(
      (
        await db
          .prepare(
            'SELECT COUNT(*) AS n FROM atproto_space_notify_queue WHERE space_uri=?1',
          )
          .bind(space)
          .first()
      ).n,
      0,
    );
    assert.ok(
      notifications.some(
        (n) => n.update?.$type === 'com.atproto.space.defs#repoWrite',
      ),
    );
    await db
      .prepare('UPDATE atproto_space_writers SET removed=1 WHERE space_uri=?1')
      .bind(space)
      .run();
    await run();
    assert.ok(
      notifications.some(
        (n) => n.update?.$type === 'com.atproto.space.defs#repoRemoved',
      ),
    );
    await db
      .prepare(
        'UPDATE atproto_space_notify SET expires_at=0 WHERE space_uri=?1',
      )
      .bind(space)
      .run();
    await db
      .prepare('UPDATE atproto_space_writers SET removed=0 WHERE space_uri=?1')
      .bind(space)
      .run();
    await run();
    assert.ok(
      notifications.some(
        (n) =>
          n.update?.$type ===
          'com.atproto.space.notifySpaceUpdate#registrationExpired',
      ),
    );
    assert.equal(
      (
        await db
          .prepare(
            'SELECT COUNT(*) AS n FROM atproto_space_notify WHERE space_uri=?1',
          )
          .bind(space)
          .first()
      ).n,
      0,
    );
    for (const id of ['graph-a', 'graph-b']) {
      await db
        .prepare(
          "INSERT INTO forum_blocks(actor_account_id,target_account_id) VALUES ('plc-user',?1)",
        )
        .bind(id)
        .run();
      await db
        .prepare(
          "INSERT INTO atproto_actor_mutes(account_id,target_did) VALUES ('plc-user',?1)",
        )
        .bind('did:web:api.baudeberries.com:users:' + id)
        .run();
    }
    for (const [method, field] of [
      ['getBlocks', 'blocks'],
      ['getMutes', 'mutes'],
    ]) {
      const list = (params, bearer) =>
        mf.dispatchFetch(
          'http://localhost/xrpc/app.bsky.graph.' +
            method +
            '?' +
            new URLSearchParams(params),
          {
            headers: {
              Origin: 'http://localhost',
              ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
            },
          },
        );
      assert.equal((await list({ limit: '0' })).status, 400);
      assert.equal((await list({ cursor: 'invalid' })).status, 400);
      assert.equal((await list({})).status, 401);
      assert.equal((await list({}, 'invalid')).status, 401);
      const firstResponse = await list({ limit: '1' }, token);
      assert.equal(
        firstResponse.status,
        200,
        await firstResponse.clone().text(),
      );
      const first = await firstResponse.json();
      assert.equal(first[field].length, 1);
      assert.ok(first.cursor);
      const second = await (
        await list({ limit: '1', cursor: first.cursor }, token)
      ).json();
      assert.equal(second[field].length, 1);
      assert.notEqual(second[field][0].did, first[field][0].did);
    }
    // Published media is public; drafts require the owning account and missing
    // objects must never reveal whether a private record exists.
    const objects = await mf.getR2Bucket('OBJECTS');
    await db
      .prepare(
        "INSERT INTO site_permissions(permission_key,description) VALUES ('forum.media.read.own','Read own media')",
      )
      .run();
    await db
      .prepare(
        "INSERT INTO site_role_permissions(role_key,permission_key) VALUES ('member','forum.media.read.own')",
      )
      .run();
    const mediaIds = [
      '00000000-0000-4000-8000-000000000101',
      '00000000-0000-4000-8000-000000000102',
      '00000000-0000-4000-8000-000000000103',
    ];
    const mediaBytes = Buffer.from('fixture image');
    const digest = createHash('sha256').update(mediaBytes).digest('hex');
    for (const [index, id] of mediaIds.entries()) {
      const key = 'fixture/' + id;
      if (index !== 2) await objects.put(key, mediaBytes);
      await db
        .prepare(
          "INSERT INTO forum_media(id,owner_account_id,object_key,original_name,content_type,byte_size,sha256,published_at) VALUES (?1,'migration-user',?2,'fixture.png','image/png',?3,?4,?5)",
        )
        .bind(
          id,
          key,
          mediaBytes.length,
          digest,
          index === 1 ? null : '2026-01-01',
        )
        .run();
    }
    const media = (
      id,
      method = 'GET',
      origin = 'http://localhost',
      cookie = '',
    ) =>
      mf.dispatchFetch('http://localhost/social/media/' + id, {
        method,
        headers: {
          Origin: origin,
          ...(cookie ? { Cookie: 'forum_session=' + cookie } : {}),
        },
      });
    assert.equal((await media(mediaIds[0], 'OPTIONS')).status, 204);
    assert.equal(
      (await media(mediaIds[0], 'OPTIONS', 'https://untrusted.example')).status,
      403,
    );
    assert.equal(
      (await media(mediaIds[0], 'GET', 'https://untrusted.example')).status,
      403,
    );
    assert.equal((await media('invalid')).status, 404);
    const publicMedia = await media(mediaIds[0]);
    assert.equal(publicMedia.status, 200);
    assert.equal(await publicMedia.text(), mediaBytes.toString());
    assert.match(publicMedia.headers.get('cache-control'), /public/);
    assert.equal((await media(mediaIds[1])).status, 404);
    const privateMedia = await media(
      mediaIds[1],
      'GET',
      'http://localhost',
      sessionToken,
    );
    assert.equal(privateMedia.status, 200);
    assert.match(privateMedia.headers.get('cache-control'), /private/);
    assert.equal((await media(mediaIds[2])).status, 404);
    const relayNamespace = await mf.getDurableObjectNamespace('ATPROTO_RELAY');
    const relay = relayNamespace.get(
      relayNamespace.idFromName('coverage-relay'),
    );
    const relayFetch = (path) => relay.fetch('https://relay.internal' + path);
    assert.equal(
      await (await relayFetch('/probe')).text(),
      'AtprotoRelayConsumer',
    );
    assert.equal(
      await (await relayFetch('/start')).text(),
      'Relay consumer scheduled',
    );
    assert.equal(
      await (await relayFetch('/import')).text(),
      'Relay consumer scheduled',
    );
    assert.equal(
      await (await relayFetch('/__alarm-disabled')).text(),
      'Relay consumer disabled',
    );
    assert.equal(
      await (await relayFetch('/__alarm-import')).text(),
      'Relay window completed',
    );
    const replay = relayNamespace.get(
      relayNamespace.idFromName('coverage-replay'),
    );
    const replayed = await replay.fetch(
      'https://relay.internal/__alarm-replay',
    );
    assert.equal(replayed.status, 200, await replayed.clone().text());
    assert.equal(await replayed.text(), 'Relay window completed');
    assert.equal(relayConnections, 1, 'Relay websocket was not opened');
    const cursors = await db
      .prepare('SELECT * FROM atproto_relay_cursors')
      .all();
    assert.equal(
      cursors.results.find((r) => r.relay === 'https://relay.example.com')?.seq,
      42,
      JSON.stringify(cursors.results),
    );
    assert.equal(
      await (
        await replay.fetch('https://relay.internal/__alarm-replay')
      ).text(),
      'Relay window completed',
    );
    assert.equal(relayConnections, 2);
    assert.equal(
      (
        await db
          .prepare(
            "SELECT seq FROM atproto_relay_cursors WHERE relay='https://relay.example.com'",
          )
          .first()
      ).seq,
      42,
    );
    if (coverage) {
      const profile = await relayFetch('/__coverage');
      assert.equal(profile.status, 200);
      await saveProfile(Buffer.from(await profile.arrayBuffer()));
    }
    const emailAction = (method, body, bearer = token, verb = 'POST') =>
      mf.dispatchFetch('http://localhost/xrpc/com.atproto.server.' + method, {
        method: verb,
        headers: {
          Origin: 'http://localhost',
          'Content-Type': 'application/json',
          'CF-Connecting-IP': '192.0.2.10',
          ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
        },
        ...(verb === 'POST' ? { body: JSON.stringify(body) } : {}),
      });
    assert.equal(
      (await emailAction('requestEmailUpdate', {}, '', 'GET')).status,
      405,
    );
    assert.equal((await emailAction('requestEmailUpdate', {}, '')).status, 401);
    assert.equal(
      (await emailAction('requestEmailUpdate', {}, 'invalid')).status,
      401,
    );
    mailFails = true;
    const failedEmail = await emailAction('requestEmailUpdate', {});
    assert.equal(failedEmail.status, 502);
    assert.equal((await failedEmail.json()).error, 'EmailDeliveryFailed');
    mailFails = false;
    const updateChallenge = await emailAction('requestEmailUpdate', {});
    assert.equal(
      updateChallenge.status,
      200,
      await updateChallenge.clone().text(),
    );
    const oldEmailToken = confirmation;
    assert.match(oldEmailToken, /^[a-f0-9]{64}$/);
    for (const [method, body, error] of [
      ['updateEmail', { emailAuthFactor: true }, 'UnsupportedEmailAuthFactor'],
      ['updateEmail', { email: 'invalid' }, 'InvalidEmail'],
      ['updateEmail', { email: 'new@example.com' }, 'TokenRequired'],
      [
        'updateEmail',
        { email: 'new@example.com', token: 'x'.repeat(64) },
        'InvalidToken',
      ],
      ['confirmEmail', { email: 'invalid' }, 'InvalidEmail'],
      ['confirmEmail', { email: 'new@example.com' }, 'InvalidToken'],
    ]) {
      const response = await emailAction(method, body);
      assert.equal(response.status, 400, method + ' ' + error);
      assert.equal((await response.json()).error, error);
    }
    const newEmailChallenge = await emailAction('updateEmail', {
      email: 'new-plc@example.com',
      token: oldEmailToken,
    });
    assert.equal(
      newEmailChallenge.status,
      200,
      await newEmailChallenge.clone().text(),
    );
    assert.match(confirmation, /^[a-f0-9]{64}$/);
    assert.notEqual(confirmation, oldEmailToken);
    assert.equal(
      (
        await emailAction('updateEmail', {
          email: 'new-plc@example.com',
          token: oldEmailToken,
        })
      ).status,
      400,
    );
    const newEmailToken = confirmation;
    assert.equal(
      (
        await emailAction('confirmEmail', {
          email: 'other@example.com',
          token: newEmailToken,
        })
      ).status,
      400,
    );
    assert.equal(
      (
        await emailAction('confirmEmail', {
          email: 'new-plc@example.com',
          token: newEmailToken,
        })
      ).status,
      200,
    );
    assert.equal((await emailAction('requestEmailUpdate', {})).status, 401);
    const updatedAccount = await db
      .prepare("SELECT email FROM forum_accounts WHERE id='plc-user'")
      .first();
    assert.equal(updatedAccount.email, 'new-plc@example.com');
    await db
      .prepare(
        "INSERT INTO atproto_sessions(id,account_id,refresh_token_hash,expires_at) VALUES ('plc-new-session','plc-user',?1,datetime('now','+1 hour'))",
      )
      .bind('c'.repeat(64))
      .run();
    const renewed =
      encode({ alg: 'HS256', typ: 'JWT' }) +
      '.' +
      encode({
        iss: issuer,
        sub: issuer,
        aud: 'did:web:api.baudeberries.com',
        iat: now,
        exp: now + 3600,
        jti: 'plc-new-session',
        sessionId: 'plc-new-session',
        scope: 'com.atproto.access',
        privileged: true,
      });
    token =
      renewed +
      '.' +
      createHmac('sha256', 'test-plc-session-signing-secret-1234567890')
        .update(renewed)
        .digest('base64url');
    // Production deletion requires a privileged session and email confirmation.
    const deletionRequest = (method, bearer, origin = 'http://localhost') =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.server.requestAccountDelete',
        {
          method,
          headers: {
            Origin: origin,
            'CF-Connecting-IP': '192.0.2.8',
            ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
          },
        },
      );
    assert.equal(
      (await deletionRequest('POST', token, 'https://untrusted.example'))
        .status,
      403,
    );
    assert.equal((await deletionRequest('OPTIONS')).status, 204);
    assert.equal((await deletionRequest('GET')).status, 405);
    assert.equal((await deletionRequest('POST')).status, 401);
    mailFails = true;
    const failedDeletion = await deletionRequest('POST', token);
    assert.equal(
      failedDeletion.status,
      503,
      await failedDeletion.clone().text(),
    );
    assert.equal((await failedDeletion.json()).error, 'EmailSendFailed');
    assert.equal(
      (
        await db
          .prepare(
            "SELECT COUNT(*) AS n FROM atproto_account_deletion_tokens WHERE account_id='plc-user'",
          )
          .first()
      ).n,
      0,
    );
    mailFails = false;
    const requestedDeletion = await deletionRequest('POST', token);
    assert.equal(
      requestedDeletion.status,
      200,
      await requestedDeletion.clone().text(),
    );
    const deletionToken = confirmation;
    assert.match(deletionToken, /^[a-f0-9]{64}$/);
    const deleteAccount = (body) =>
      mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.server.deleteAccount',
        {
          method: 'POST',
          headers: {
            Origin: 'http://localhost',
            'Content-Type': 'application/json',
            'CF-Connecting-IP': '192.0.2.8',
          },
          body: JSON.stringify(body),
        },
      );
    const deletionBody = { did: issuer, token: deletionToken, password };
    for (const [body, error] of [
      [{}, 'InvalidRequest'],
      [{ ...deletionBody, token: 'short' }, 'InvalidToken'],
      [{ ...deletionBody, password: 'wrong' }, 'InvalidPassword'],
    ]) {
      const response = await deleteAccount(body);
      assert.equal(response.status, 400);
      assert.equal((await response.json()).error, error);
    }
    const deleted = await deleteAccount(deletionBody);
    assert.equal(deleted.status, 200, await deleted.clone().text());
    assert.equal((await deleteAccount(deletionBody)).status, 400);
    // Both thread variants validate parameters before reading repository data.
    const anchor =
      'at://did:web:api.baudeberries.com:users:missing/app.bsky.feed.post/example';
    for (const method of ['getPostThreadV2', 'getPostThreadOtherV2']) {
      const thread = (params, verb = 'GET', bearer) =>
        mf.dispatchFetch(
          'http://localhost/xrpc/app.bsky.unspecced.' +
            method +
            '?' +
            new URLSearchParams(params),
          {
            method: verb,
            headers: {
              Origin: 'http://localhost',
              'CF-Connecting-IP': '192.0.2.9',
              ...(bearer ? { Authorization: 'Bearer ' + bearer } : {}),
            },
          },
        );
      assert.equal((await thread({}, 'OPTIONS')).status, 204);
      assert.equal((await thread({}, 'POST')).status, 405);
      for (const params of [
        {},
        { anchor: 'invalid' },
        { anchor, below: '21' },
        { anchor, below: '-1' },
        { anchor, branchingFactor: '101' },
        { anchor, above: 'yes' },
        { anchor, sort: 'random' },
      ]) {
        const response = await thread(params);
        assert.equal(
          response.status,
          400,
          method + ' ' + JSON.stringify(params),
        );
        assert.equal((await response.json()).error, 'InvalidRequest');
      }
      const invalidToken = await thread({ anchor }, 'GET', 'invalid');
      assert.equal(invalidToken.status, 401);
      assert.equal((await invalidToken.json()).error, 'InvalidToken');
      const missingThread = await thread({ anchor });
      assert.equal(missingThread.status, 400);
      assert.equal((await missingThread.json()).error, 'NotFound');
    }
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

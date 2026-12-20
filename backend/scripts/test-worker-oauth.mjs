import assert from 'node:assert/strict';
import { createHash, generateKeyPairSync, randomUUID, sign } from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

// Run the actual OAuth handlers with isolated provider responses and migrated D1 tables.
export async function testWorkerOAuth({ coverage, saveProfile }) {
  let scenario = 'ok';
  let challenge;
  let expectedProvider;
  let accountCookie;
  let dnsRequests = 0;
  let dnsAvailable = false;
  let remoteSchemaValid = true;
  const remoteDid = 'did:plc:abcdefghijklmnopqrstuvwx';
  const schemaCid =
    'bafyreidimc3e244igayibemav6sq2h6jeqndd6seqyf6ytz7uix754zqwy';
  const remoteSchema = {
    $type: 'com.atproto.lexicon.schema',
    id: 'app.example.auth',
    lexicon: 1,
    defs: {
      main: {
        type: 'permission-set',
        permissions: [
          {
            type: 'permission',
            resource: 'repo',
            collection: ['app.example.post'],
          },
        ],
      },
    },
  };
  const clientKeys = generateKeyPairSync('ec', { namedCurve: 'P-256' });
  const clientJwk = {
    ...clientKeys.publicKey.export({ format: 'jwk' }),
    kid: 'client-key',
    alg: 'ES256',
  };
  const clientId = 'https://client.example.com/metadata.json';
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: {
      APP_ENV: 'local',
      PUBLIC_API_URL: 'http://localhost:8787',
      PUBLIC_SITE_URL: 'http://localhost:5173',
      ALLOWED_ORIGINS: 'http://localhost:5173',
      GOOGLE_OAUTH_CLIENT_ID: 'google-client',
      GOOGLE_OAUTH_CLIENT_SECRET: 'google-secret',
      GITHUB_OAUTH_CLIENT_ID: 'github-client',
      GITHUB_OAUTH_CLIENT_SECRET: 'github-secret',
    },
    d1Databases: { DB: 'oauth-test' },
    outboundService: async (request) => {
      const url = new URL(request.url);
      if (url.href === clientId) {
        if (scenario === 'metadata-error')
          return Response.json({}, { status: 503 });
        return Response.json({
          client_id: clientId,
          redirect_uris: ['https://client.example.com/callback'],
          scope: 'atproto include:app.example.auth include:app.example.bad',
          response_types: ['code'],
          grant_types: ['authorization_code', 'refresh_token'],
          token_endpoint_auth_method: 'private_key_jwt',
          token_endpoint_auth_signing_alg: 'ES256',
          dpop_bound_access_tokens: true,
          ...(scenario === 'remote-jwks'
            ? { jwks_uri: 'https://client.example.com/keys.json' }
            : { jwks: { keys: [clientJwk] } }),
        });
      }
      if (url.href === 'https://client.example.com/keys.json') {
        return Response.json({ keys: [clientJwk] });
      }
      if (url.hostname === 'cloudflare-dns.com') {
        dnsRequests++;
        if (dnsAvailable) {
          const name = url.searchParams.get('name');
          assert.equal(name, '_lexicon.example.app');
          return Response.json({
            Status: 0,
            Answer: [
              {
                name: name + '.',
                type: 16,
                data: '"did=did:plc:abcdefghijklmnopqrstuvwx"',
              },
            ],
          });
        }
        return Response.json({}, { status: 503 });
      }
      if (url.href === 'https://plc.directory/' + remoteDid) {
        return Response.json({
          id: remoteDid,
          verificationMethod: [
            {
              id: '#atproto',
              controller: remoteDid,
              type: 'Multikey',
              publicKeyMultibase:
                'zQ3shXjHeiBuRCKmM36cuYnm7YEMzhGnCmCyW92sRJ9pribSF',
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
      }
      if (
        url.hostname === 'pds.example.com' &&
        url.pathname === '/xrpc/com.atproto.repo.getRecord'
      ) {
        assert.equal(url.searchParams.get('repo'), remoteDid);
        assert.equal(url.searchParams.get('rkey'), remoteSchema.id);
        return Response.json({
          cid: remoteSchemaValid ? schemaCid : 'invalid',
          value: remoteSchema,
        });
      }
      if (['oauth2.googleapis.com', 'github.com'].includes(url.hostname)) {
        assert.equal(request.method, 'POST');
        const form = new URLSearchParams(await request.text());
        assert.equal(form.get('client_secret'), expectedProvider + '-secret');
        assert.equal(
          form.get('redirect_uri'),
          `http://localhost:8787/auth/${expectedProvider}/callback`,
        );
        assert.equal(
          createHash('sha256')
            .update(form.get('code_verifier'))
            .digest('base64url'),
          challenge,
        );
        if (scenario === 'token-error')
          return Response.json({}, { status: 401 });
        return Response.json({ access_token: 'test-access' });
      }
      if (
        ['openidconnect.googleapis.com', 'api.github.com'].includes(
          url.hostname,
        )
      ) {
        assert.equal(
          request.headers.get('Authorization'),
          'Bearer test-access',
        );
        if (scenario === 'profile-error')
          return Response.json({}, { status: 503 });
        if (expectedProvider === 'google') {
          return Response.json({
            sub: scenario === 'new' ? 'new-google' : 'google-sub',
            name: 'Google User',
            picture: 'https://lh3.googleusercontent.com/avatar',
          });
        }
        return Response.json({
          id: 123,
          login: 'github-user',
          name: null,
          avatar_url: 'https://avatars.githubusercontent.com/u/123',
        });
      }
      throw new Error('Unexpected OAuth outbound request: ' + url);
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
  const incompleteEnv = { ...options.workers[0].config.env };
  delete incompleteEnv.GOOGLE_OAUTH_CLIENT_SECRET;
  delete incompleteEnv.GITHUB_OAUTH_CLIENT_SECRET;
  const incomplete = new Miniflare({
    ...options,
    workers: [
      {
        ...options.workers[0],
        config: { ...options.workers[0].config, env: incompleteEnv },
      },
    ],
  });
  try {
    for (const provider of ['google', 'github']) {
      const response = await incomplete.dispatchFetch(
        `http://localhost/auth/${provider}/start?returnTo=http://localhost:5173`,
        { redirect: 'manual' },
      );
      assert.equal(response.status, 503);
      assert.equal(response.headers.get('location'), null);
    }
  } finally {
    await incomplete.dispose();
  }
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
        'forum_sessions',
        'forum_oauth_states',
        'account_oauth_identities',
        'forum_mobile_auth_codes',
        'site_roles',
        'site_permissions',
        'site_role_permissions',
        'site_role_inheritance',
        'site_account_roles',
        'site_role_assignment_audit',
        'atproto_oauth_proofs',
        'atproto_oauth_challenges',
        'atproto_oauth_requests',
        'atproto_oauth_sessions',
        'atproto_permission_set_cache',
        'atproto_repo_records',
        'atproto_account_deactivations',
        'atproto_subject_status',
      ]) {
        const row = schema
          .prepare(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name=?",
          )
          .get(name);
        assert(row, name);
        await db.prepare(row.sql).run();
      }
      for (const role of schema.prepare('SELECT * FROM site_roles').all())
        await db
          .prepare(
            'INSERT INTO site_roles(role_key,description,is_assignable) VALUES (?1,?2,?3)',
          )
          .bind(role.role_key, role.description, role.is_assignable)
          .run();
    } finally {
      schema.close();
    }
    const start = async (provider, extra = {}) => {
      expectedProvider = provider;
      const params = new URLSearchParams({
        returnTo: 'http://localhost:5173',
        returnPath: '/dashboard',
        ...extra,
      });
      const response = await mf.dispatchFetch(
        'http://localhost/auth/' + provider + '/start?' + params,
        { redirect: 'manual' },
      );
      assert.equal(response.status, 302);
      const target = new URL(response.headers.get('location'));
      assert.equal(target.searchParams.get('client_id'), provider + '-client');
      assert.equal(
        target.searchParams.get('redirect_uri'),
        `http://localhost:8787/auth/${provider}/callback`,
      );
      if (provider === 'google') {
        assert.equal(target.searchParams.get('scope'), 'openid profile');
        assert.equal(target.searchParams.get('prompt'), 'select_account');
      }
      challenge = target.searchParams.get('code_challenge');
      assert(challenge);
      assert.equal(target.searchParams.get('code_challenge_method'), 'S256');
      return {
        state: target.searchParams.get('state'),
        cookie: response.headers.get('set-cookie').split(';')[0],
      };
    };
    const callback = (provider, state, cookie, extra = {}) =>
      mf.dispatchFetch(
        'http://localhost/auth/' +
          provider +
          '/callback?' +
          new URLSearchParams({ state, code: 'test-code', ...extra }),
        { redirect: 'manual', headers: cookie ? { Cookie: cookie } : {} },
      );
    const failed = (response) => {
      assert.equal(response.status, 302);
      assert.match(response.headers.get('location'), /auth=failed/);
      assert(!response.headers.get('set-cookie'));
    };
    const consent = { ageConfirmed: '1', termsVersion: '2026-12-08' };
    for (const query of [
      { returnTo: 'https://attacker.example' },
      { returnTo: 'http://localhost:5173', returnPath: '//attacker.example' },
      { returnTo: 'http://localhost:5173', mobileApp: 'unknown' },
      {
        returnTo: 'http://localhost:5173',
        ageConfirmed: '1',
        termsVersion: 'old',
      },
    ]) {
      failed(
        await mf.dispatchFetch(
          'http://localhost/auth/google/start?' + new URLSearchParams(query),
          { redirect: 'manual' },
        ),
      );
    }
    for (const path of ['/auth/google/start', '/auth/google/callback']) {
      const response = await mf.dispatchFetch('http://localhost' + path, {
        method: 'POST',
      });
      assert.equal(response.status, 405);
    }
    for (const provider of ['google', 'github']) {
      scenario = 'ok';
      let session = await start(provider, consent);
      let result = await callback(provider, session.state, session.cookie);
      assert.equal(result.status, 302);
      assert.match(result.headers.get('location'), /\/dashboard\?auth=success/);
      assert.match(result.headers.get('set-cookie'), /HttpOnly/);
      accountCookie = result.headers.get('set-cookie').split(';')[0];
      failed(await callback(provider, session.state, session.cookie));
      session = await start(provider);
      result = await callback(provider, session.state, session.cookie);
      assert.equal(result.status, 302, await result.clone().text());
      assert.match(result.headers.get('location'), /auth=success/);
      session = await start(provider, { ...consent, mobileApp: 'store' });
      result = await callback(provider, session.state, session.cookie);
      assert.match(
        result.headers.get('location'),
        /^baudeberries-store:\/\/auth\/callback\?code=/,
      );
      for (const bad of [
        'missing-cookie',
        'wrong-cookie',
        'provider-error',
        'token-error',
        'profile-error',
      ]) {
        scenario = bad;
        session = await start(provider, consent);
        result = await callback(
          provider,
          session.state,
          bad === 'missing-cookie'
            ? undefined
            : bad === 'wrong-cookie'
              ? session.cookie + 'bad'
              : session.cookie,
          bad === 'provider-error' ? { error: 'access_denied' } : {},
        );
        failed(result);
      }
    }
    scenario = 'new';
    const unknown = await start('google');
    assert.match(
      (await callback('google', unknown.state, unknown.cookie)).headers.get(
        'location',
      ),
      /auth=unlinked/,
    );
    assert.equal(
      (await db.prepare('SELECT count(*) n FROM forum_accounts').first()).n,
      2,
    );
    // A signed-in account can explicitly link a second provider with CSRF proof.
    scenario = 'new';
    const link = (cookie, csrf) =>
      mf.dispatchFetch(
        'http://localhost/auth/google/link?' +
          new URLSearchParams({
            returnTo: 'http://localhost:5173',
            returnPath: '/dashboard',
          }),
        {
          method: 'POST',
          redirect: 'manual',
          headers: {
            Origin: 'http://localhost:5173',
            Cookie: cookie,
            'X-CSRF-Token': csrf,
          },
        },
      );
    assert.equal((await link(accountCookie, 'invalid')).status, 403);
    const sessionRow = await db
      .prepare('SELECT csrf_token FROM forum_sessions WHERE token_hash = ?')
      .bind(
        createHash('sha256').update(accountCookie.split('=')[1]).digest('hex'),
      )
      .first();
    const linked = await link(accountCookie, sessionRow.csrf_token);
    assert.equal(linked.status, 200);
    const linkUrl = new URL((await linked.json()).authorizationUrl);
    challenge = linkUrl.searchParams.get('code_challenge');
    const linkCookie = linked.headers.get('set-cookie').split(';')[0];
    const linkResult = await callback(
      'google',
      linkUrl.searchParams.get('state'),
      linkCookie + '; ' + accountCookie,
    );
    assert.match(linkResult.headers.get('location'), /auth=linked/);
    const linkedLogin = await start('google');
    assert.match(
      (
        await callback('google', linkedLogin.state, linkedLogin.cookie)
      ).headers.get('location'),
      /auth=success/,
    );
    scenario = 'ok';
    scenario = 'ok';
    const original = await start('google');
    const originalResult = await callback(
      'google',
      original.state,
      original.cookie,
    );
    const originalCookie = originalResult.headers
      .get('set-cookie')
      .split(';')[0];
    const originalSession = await db
      .prepare('SELECT csrf_token FROM forum_sessions WHERE token_hash = ?')
      .bind(
        createHash('sha256').update(originalCookie.split('=')[1]).digest('hex'),
      )
      .first();
    const conflict = await link(originalCookie, originalSession.csrf_token);
    assert.equal(conflict.status, 200);
    const conflictUrl = new URL((await conflict.json()).authorizationUrl);
    challenge = conflictUrl.searchParams.get('code_challenge');
    scenario = 'new';
    const conflictResult = await callback(
      'google',
      conflictUrl.searchParams.get('state'),
      conflict.headers.get('set-cookie').split(';')[0] + '; ' + originalCookie,
    );
    assert.match(conflictResult.headers.get('location'), /auth=link_failed/);
    scenario = 'ok';
    await db
      .prepare(
        "UPDATE forum_accounts SET status='suspended' WHERE provider='google'",
      )
      .run();
    for (const extra of [{}, consent]) {
      const suspended = await start('google', extra);
      failed(await callback('google', suspended.state, suspended.cookie));
    }
    // Confidential OAuth clients must prove possession of their registered key.
    const dpopKeys = generateKeyPairSync('ec', { namedCurve: 'P-256' });
    const dpopJwk = dpopKeys.publicKey.export({ format: 'jwk' });
    const jwt = (header, claims, key) => {
      const encode = (value) =>
        Buffer.from(JSON.stringify(value)).toString('base64url');
      const input = encode(header) + '.' + encode(claims);
      return (
        input +
        '.' +
        sign('sha256', Buffer.from(input), {
          key,
          dsaEncoding: 'ieee-p1363',
        }).toString('base64url')
      );
    };
    const parUrl = 'http://localhost/oauth/par';
    const challengeResponse = await mf.dispatchFetch(parUrl, {
      method: 'POST',
    });
    const nonce = challengeResponse.headers.get('DPoP-Nonce');
    assert(nonce);
    const now = Math.floor(Date.now() / 1000);
    const assertion = jwt(
      { alg: 'ES256', kid: 'client-key' },
      {
        iss: clientId,
        sub: clientId,
        aud: 'http://localhost',
        iat: now,
        exp: now + 120,
        jti: randomUUID(),
      },
      clientKeys.privateKey,
    );
    const proofFor = (path) =>
      jwt(
        { typ: 'dpop+jwt', alg: 'ES256', jwk: dpopJwk },
        {
          htm: 'POST',
          htu: 'http://localhost' + path,
          iat: Math.floor(Date.now() / 1000),
          jti: randomUUID(),
          nonce,
        },
        dpopKeys.privateKey,
      );
    const push = async (extra, verifier = randomUUID().repeat(2)) => {
      const proof = proofFor('/oauth/par');
      return mf.dispatchFetch(parUrl, {
        method: 'POST',
        headers: {
          DPoP: proof,
          'Content-Type': 'application/x-www-form-urlencoded',
        },
        body: new URLSearchParams({
          client_id: clientId,
          redirect_uri: 'https://client.example.com/callback',
          scope: 'atproto',
          state: randomUUID(),
          response_type: 'code',
          code_challenge_method: 'S256',
          code_challenge: createHash('sha256')
            .update(verifier)
            .digest('base64url'),
          ...extra,
        }).toString(),
      });
    };
    const credentials = {
      client_assertion_type:
        'urn:ietf:params:oauth:client-assertion-type:jwt-bearer',
      client_assertion: assertion,
    };
    const permissionAssertion = () => ({
      ...credentials,
      client_assertion: jwt(
        { alg: 'ES256', kid: 'client-key' },
        {
          iss: clientId,
          sub: clientId,
          aud: 'http://localhost',
          iat: now,
          exp: now + 120,
          jti: randomUUID(),
        },
        clientKeys.privateKey,
      ),
    });
    const permissionSchema = {
      id: 'app.example.auth',
      lexicon: 1,
      defs: {
        main: {
          type: 'permission-set',
          permissions: [
            {
              type: 'permission',
              resource: 'repo',
              collection: ['app.example.post'],
            },
          ],
        },
      },
    };
    await db
      .prepare(
        'INSERT INTO atproto_permission_set_cache(nsid,schema_json,resolved_at) VALUES (?1,?2,?3)',
      )
      .bind(permissionSchema.id, JSON.stringify(permissionSchema), now)
      .run();
    const scoped = () =>
      push({
        ...permissionAssertion(),
        scope: 'atproto include:app.example.auth',
      });
    const fresh = await scoped();
    assert.equal(
      fresh.status,
      201,
      fresh.status === 201 ? '' : await fresh.text(),
    );
    assert.equal(dnsRequests, 0);
    await db
      .prepare(
        'UPDATE atproto_permission_set_cache SET resolved_at=?1 WHERE nsid=?2',
      )
      .bind(now - 7200, permissionSchema.id)
      .run();
    const fallback = await scoped();
    assert.equal(
      fallback.status,
      201,
      fallback.status === 201 ? '' : await fallback.text(),
    );
    assert.equal(dnsRequests, 1);
    await db
      .prepare(
        'UPDATE atproto_permission_set_cache SET resolved_at=?1 WHERE nsid=?2',
      )
      .bind(now - 90000, permissionSchema.id)
      .run();
    assert.equal((await (await scoped()).json()).error, 'invalid_scope');
    assert.equal(dnsRequests, 2);
    // A locally hosted, CID-verified Lexicon refreshes the expired cache.
    dnsAvailable = true;
    permissionSchema.$type = 'com.atproto.lexicon.schema';
    await db
      .prepare(
        "INSERT INTO forum_accounts(id,provider,provider_subject,display_name,handle,atproto_did,age_attested_at) VALUES ('lexicon','local','lexicon','Lexicon','lexicon','did:plc:abcdefghijklmnopqrstuvwx',CURRENT_TIMESTAMP)",
      )
      .run();
    await db
      .prepare(
        'INSERT INTO atproto_repo_records(account_id,collection,rkey,cid,value_json) VALUES (?1,?2,?3,?4,?5)',
      )
      .bind(
        'lexicon',
        'com.atproto.lexicon.schema',
        permissionSchema.id,
        'bafyreidimc3e244igayibemav6sq2h6jeqndd6seqyf6ytz7uix754zqwy',
        JSON.stringify(permissionSchema),
      )
      .run();
    const resolved = await scoped();
    assert.equal(
      resolved.status,
      201,
      resolved.status === 201 ? '' : await resolved.text(),
    );
    assert.equal(dnsRequests, 3);
    assert.equal((await scoped()).status, 201);
    assert.equal(dnsRequests, 3);
    await db
      .prepare(
        "UPDATE atproto_permission_set_cache SET schema_json='{}' WHERE nsid=?1",
      )
      .bind(permissionSchema.id)
      .run();
    assert.equal((await (await scoped()).json()).error, 'invalid_scope');
    await db
      .prepare(
        "UPDATE forum_accounts SET status='suspended' WHERE id='lexicon'",
      )
      .run();
    await db.prepare('DELETE FROM atproto_permission_set_cache').run();
    const remoteResolved = await scoped();
    assert.equal(
      remoteResolved.status,
      201,
      remoteResolved.status === 201 ? '' : await remoteResolved.text(),
    );
    await db.prepare('DELETE FROM atproto_permission_set_cache').run();
    remoteSchemaValid = false;
    assert.equal((await (await scoped()).json()).error, 'invalid_scope');
    scenario = 'metadata-error';
    assert.equal(
      (await (await push(credentials)).json()).error,
      'invalid_client',
    );
    scenario = 'ok';
    assert.equal((await (await push({})).json()).error, 'invalid_client');
    assert.equal(
      (
        await (
          await push({ ...credentials, client_assertion: 'invalid' })
        ).json()
      ).error,
      'invalid_client',
    );
    const accepted = await push(credentials);
    assert.equal(accepted.status, 201, await accepted.text());
    assert.equal(
      (await (await push(credentials)).json()).error,
      'invalid_client',
    );
    scenario = 'remote-jwks';
    const remoteAssertion = jwt(
      { alg: 'ES256', kid: 'client-key' },
      {
        iss: clientId,
        sub: clientId,
        aud: 'http://localhost',
        iat: now,
        exp: now + 120,
        jti: randomUUID(),
      },
      clientKeys.privateKey,
    );
    const remote = await push(
      {
        ...credentials,
        client_assertion: remoteAssertion,
      },
      'a'.repeat(43),
    );
    assert.equal(
      remote.status,
      201,
      remote.status === 201 ? '' : await remote.text(),
    );
    const { request_uri } = await remote.json();
    const query = new URLSearchParams({ request_uri, client_id: clientId });
    const consentPage = await mf.dispatchFetch(
      'http://localhost/oauth/authorize?' + query,
      {
        headers: { Cookie: accountCookie },
      },
    );
    const csrf = /name="csrf" value="([^"]+)"/.exec(
      await consentPage.text(),
    )?.[1];
    assert(csrf);
    const approval = await mf.dispatchFetch(
      'http://localhost/oauth/authorize',
      {
        method: 'POST',
        redirect: 'manual',
        headers: {
          Cookie: accountCookie,
          Origin: 'http://localhost',
          'Content-Type': 'application/x-www-form-urlencoded',
        },
        body: new URLSearchParams({
          ...Object.fromEntries(query),
          csrf,
          action: 'approve',
        }).toString(),
      },
    );
    assert.equal(approval.status, 303);
    const code = new URL(approval.headers.get('location')).searchParams.get(
      'code',
    );
    assert(code);
    const freshAssertion = () =>
      jwt(
        { alg: 'ES256', kid: 'client-key' },
        {
          iss: clientId,
          sub: clientId,
          aud: 'http://localhost',
          iat: now,
          exp: now + 120,
          jti: randomUUID(),
        },
        clientKeys.privateKey,
      );
    const exchange = (form) =>
      mf.dispatchFetch('http://localhost/oauth/token', {
        method: 'POST',
        headers: {
          DPoP: proofFor('/oauth/token'),
          'Content-Type': 'application/x-www-form-urlencoded',
        },
        body: new URLSearchParams({ client_id: clientId, ...form }).toString(),
      });
    const grant = {
      grant_type: 'authorization_code',
      code,
      code_verifier: 'a'.repeat(43),
      redirect_uri: 'https://client.example.com/callback',
    };
    assert.equal(
      (await (await exchange(grant)).json()).error,
      'invalid_client',
    );
    const unprovisioned = await exchange({
      ...grant,
      ...credentials,
      client_assertion: freshAssertion(),
    });
    assert.equal((await unprovisioned.json()).error, 'invalid_grant');
    await db
      .prepare(
        "UPDATE forum_accounts SET atproto_did='did:plc:abcdefghijklmnopqrstuvwx' WHERE status='active'",
      )
      .run();
    const wrongVerifier = await exchange({
      ...grant,
      ...credentials,
      client_assertion: freshAssertion(),
      code_verifier: 'b'.repeat(43),
    });
    assert.equal((await wrongVerifier.json()).error, 'invalid_grant');
    const exchanged = await exchange({
      ...grant,
      ...credentials,
      client_assertion: freshAssertion(),
    });
    assert.equal(
      exchanged.status,
      200,
      exchanged.status === 200 ? '' : await exchanged.text(),
    );
    const tokens = await exchanged.json();
    assert.equal(tokens.token_type, 'DPoP');
    const refresh = {
      grant_type: 'refresh_token',
      refresh_token: tokens.refresh_token,
    };
    const refreshed = await exchange({
      ...refresh,
      ...credentials,
      client_assertion: freshAssertion(),
    });
    assert.equal(
      refreshed.status,
      200,
      refreshed.status === 200 ? '' : await refreshed.text(),
    );
    const replay = await exchange({
      ...refresh,
      ...credentials,
      client_assertion: freshAssertion(),
    });
    assert.equal((await replay.json()).error, 'invalid_grant');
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

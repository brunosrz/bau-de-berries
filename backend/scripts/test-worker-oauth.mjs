import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

// Run the actual OAuth handlers with isolated provider responses and migrated D1 tables.
export async function testWorkerOAuth({ coverage, saveProfile }) {
  let scenario = 'ok';
  let challenge;
  let expectedProvider;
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
      if (['oauth2.googleapis.com', 'github.com'].includes(url.hostname)) {
        assert.equal(request.method, 'POST');
        const form = new URLSearchParams(await request.text());
        assert.equal(form.get('client_secret'), expectedProvider + '-secret');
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
        'forum_mobile_auth_codes',
        'site_roles',
        'site_account_roles',
        'site_role_assignment_audit',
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
      failed(await callback(provider, session.state, session.cookie));
      session = await start(provider);
      result = await callback(provider, session.state, session.cookie);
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
    failed(await callback('google', unknown.state, unknown.cookie));
    assert.equal(
      (await db.prepare('SELECT count(*) n FROM forum_accounts').first()).n,
      2,
    );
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

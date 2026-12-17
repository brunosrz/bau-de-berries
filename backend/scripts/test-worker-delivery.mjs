// Exercise the real scheduled push and video delivery against isolated D1, R2 and provider mocks.
import assert from 'node:assert/strict';
import { generateKeyPairSync, verify } from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

export async function testWorkerDelivery({ coverage, saveProfile }) {
  const { privateKey, publicKey } = generateKeyPairSync('rsa', {
    modulusLength: 2048,
  });
  const account = {
    project_id: 'test-project',
    client_email: 'test@example.com',
    private_key: privateKey.export({ type: 'pkcs8', format: 'pem' }),
  };
  let mode = 'success';
  let calls = 0;
  let videoMode = 'pending';
  const videoUid = '0123456789abcdef0123456789abcdef';
  let videoCalls = [];
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: {
      APP_ENV: 'local',
      FCM_SERVICE_ACCOUNT_JSON: JSON.stringify(account),
      ATPROTO_STREAM_ACCOUNT_ID: 'a'.repeat(32),
      ATPROTO_STREAM_API_TOKEN: 'stream-test-token',
    },
    d1Databases: { DB: 'push-test' },
    r2Buckets: { OBJECTS: 'delivery-objects' },
    outboundService: async (request) => {
      const url = new URL(request.url);
      if (url.hostname === 'api.cloudflare.com') {
        assert.equal(
          request.headers.get('Authorization'),
          'Bearer stream-test-token',
        );
        const path = url.pathname.split('/stream/')[1];
        videoCalls.push(request.method + ' ' + path);
        if (request.method === 'DELETE')
          return Response.json({ success: true, result: {} });
        if (path === videoUid) {
          if (videoMode === 'unavailable')
            return Response.json({}, { status: 503 });
          return Response.json({
            success: true,
            result: {
              status: { state: videoMode === 'error' ? 'error' : 'ready' },
              readyToStream: videoMode !== 'pending',
            },
          });
        }
        if (path === videoUid + '/downloads' && videoMode === 'create-download')
          return Response.json({ success: true, result: { default: null } });
        if (
          path === videoUid + '/downloads' &&
          videoMode === 'encoding-download'
        )
          return Response.json({
            success: true,
            result: { default: { status: 'inprogress' } },
          });
        if (path === videoUid + '/token' && videoMode === 'token-failure')
          return Response.json({}, { status: 503 });
        if (
          path === videoUid + '/downloads' ||
          path === videoUid + '/downloads/default'
        )
          return Response.json({
            success: true,
            result: {
              default: {
                status: videoMode === 'download-error' ? 'error' : 'ready',
                url:
                  videoMode === 'unsafe-url'
                    ? 'https://evil.example/' +
                      videoUid +
                      '/downloads/default.mp4'
                    : 'https://customer-test.cloudflarestream.com/' +
                      videoUid +
                      '/downloads/default.mp4',
              },
            },
          });
        if (path === videoUid + '/token')
          return Response.json({
            success: true,
            result: { token: 'signed-token' },
          });
      }
      if (url.hostname === 'customer-test.cloudflarestream.com') {
        assert.equal(url.pathname, '/signed-token/downloads/default.mp4');
        return new Response(
          videoMode === 'invalid-mp4'
            ? Buffer.from('not an mp4')
            : Buffer.from('0000ftypisomtest'),
        );
      }
      if (url.hostname === 'oauth2.googleapis.com') {
        const form = new URLSearchParams(await request.text());
        const [header, claims, signature] = form.get('assertion').split('.');
        assert(
          verify(
            'RSA-SHA256',
            Buffer.from(header + '.' + claims),
            publicKey,
            Buffer.from(signature, 'base64url'),
          ),
        );
        assert.equal(
          JSON.parse(Buffer.from(claims, 'base64url')).iss,
          account.client_email,
        );
        if (mode === 'auth-failure') return Response.json({}, { status: 503 });
        if (mode === 'no-token') return Response.json({});
        return Response.json({ access_token: 'mock-access' });
      }
      if (url.hostname === 'fcm.googleapis.com') {
        calls++;
        assert.equal(
          request.headers.get('Authorization'),
          'Bearer mock-access',
        );
        assert.equal((await request.json()).message.token, 'device');
        if (mode === 'invalid')
          return Response.json(
            { error: { details: [{ errorCode: 'UNREGISTERED' }] } },
            { status: 404 },
          );
        if (mode === 'bad')
          return Response.json({ error: {} }, { status: 400 });
        if (mode === 'retry')
          return Response.json({ error: {} }, { status: 503 });
        return Response.json({ name: 'sent' });
      }
      throw new Error('Unexpected outbound request: ' + url);
    },
  });
  options.workers[0].config.manifest = {
    mainModule: 'test.js',
    modules: {
      'test.js': {
        type: 'esm',
        contents: `import Worker from './index.js';
export default { async fetch(request, env, ctx) {
  const worker = new Worker(ctx, env);
  if (new URL(request.url).pathname === '/run') {
    await worker.scheduled({cron:'* * * * *',scheduledTime:Date.now()});
    return new Response('ok');
  }
  return worker.fetch(request);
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
    await db.exec(`CREATE TABLE atproto_push_delivery_failures(registration_id TEXT,notification_id TEXT,attempts INTEGER,reason TEXT,failed_at TEXT DEFAULT CURRENT_TIMESTAMP,PRIMARY KEY(registration_id,notification_id));
CREATE TABLE atproto_push_outbox(registration_id TEXT,notification_id TEXT,attempts INTEGER DEFAULT 0,available_at TEXT DEFAULT CURRENT_TIMESTAMP,lease_until TEXT,lease_id TEXT,PRIMARY KEY(registration_id,notification_id));
CREATE TABLE atproto_push_registrations(id TEXT PRIMARY KEY,account_id TEXT,token TEXT,platform TEXT);
CREATE TABLE forum_accounts(id TEXT PRIMARY KEY,status TEXT,atproto_did TEXT);
CREATE TABLE atproto_visible_notifications(id TEXT,recipient_account_id TEXT,actor_account_id TEXT,kind TEXT);
CREATE TABLE atproto_effective_blocks(actor_account_id TEXT,target_account_id TEXT);
CREATE TABLE ozone_inbox_notifications(id INTEGER,account_id TEXT,category TEXT,reason TEXT,push_state TEXT);
CREATE TABLE ozone_inbox_preferences(account_id TEXT,reports INTEGER,labels INTEGER,account INTEGER);
CREATE TABLE atproto_chat_push_eligible(message_id TEXT,account_id TEXT);
INSERT INTO forum_accounts(id,status) VALUES('recipient','active');
INSERT INTO atproto_push_registrations VALUES('registration','recipient','device','web');
INSERT INTO atproto_visible_notifications VALUES('notification','recipient','actor','like');`);
    // Scheduled delivery also runs maintenance jobs. Give those jobs their
    // real, empty tables from the migrations, keeping the push fixtures isolated.
    const schema = new DatabaseSync(':memory:');
    try {
      for (const name of (await readdir('backend/migrations'))
        .filter((n) => n.endsWith('.sql'))
        .sort()) {
        schema.exec(await readFile('backend/migrations/' + name, 'utf8'));
      }
      for (const name of [
        'atproto_space_notify',
        'atproto_space_writers',
        'atproto_video_parts',
        'atproto_video_garbage',
        'atproto_video_jobs',
        'atproto_blobs',
        'ozone_scheduled_actions',
        'atproto_space_notify_queue',
        'ozone_threat_signatures',
        'ozone_scheduled_moderation',
        'ozone_moderation_events',
        'atproto_handle_updates',
        'atproto_plc_jobs',
        'atproto_crawl_hosts',
        'atproto_discovery_queue',
        'atproto_federated_repos',
        'atproto_feed_interactions',
        'atproto_video_uploads',
      ]) {
        const row = schema
          .prepare(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name=?",
          )
          .get(name);
        if (row) await db.prepare(row.sql).run();
      }
    } finally {
      schema.close();
    }
    const run = async () => {
      const response = await mf.dispatchFetch('http://localhost/run');
      assert.equal(response.status, 200, await response.text());
    };
    for (mode of ['auth-failure', 'no-token']) {
      await db
        .prepare(
          "INSERT INTO atproto_push_outbox(registration_id,notification_id) VALUES('registration','notification')",
        )
        .run();
      await run();
      assert.equal(
        (await db.prepare('SELECT * FROM atproto_push_outbox').all()).results
          .length,
        1,
      );
      assert.equal(calls, 0);
      await db.prepare('DELETE FROM atproto_push_outbox').run();
    }
    mode = 'retry';
    await db
      .prepare(
        "INSERT INTO atproto_push_outbox(registration_id,notification_id,attempts) VALUES('registration','notification',5)",
      )
      .run();
    await run();
    assert.equal(
      (
        await db
          .prepare('SELECT reason FROM atproto_push_delivery_failures')
          .first()
      ).reason,
      'retry_exhausted',
    );
    assert.equal(
      (await db.prepare('SELECT * FROM atproto_push_outbox').all()).results
        .length,
      0,
    );
    await db.prepare('DELETE FROM atproto_push_delivery_failures').run();
    // Blocked notifications must never reach FCM.
    await db.exec(
      "INSERT INTO atproto_effective_blocks VALUES('recipient','actor'); INSERT INTO atproto_push_outbox(registration_id,notification_id) VALUES('registration','notification');",
    );
    await run();
    assert.equal(calls, 1);
    assert.equal(
      (await db.prepare('SELECT * FROM atproto_push_outbox').all()).results
        .length,
      0,
    );
    await db.prepare('DELETE FROM atproto_effective_blocks').run();
    for (mode of ['success', 'retry', 'bad', 'invalid']) {
      await db
        .prepare(
          "INSERT INTO atproto_push_outbox(registration_id,notification_id) VALUES('registration','notification')",
        )
        .run();
      await run();
      const outbox = await db
        .prepare('SELECT * FROM atproto_push_outbox')
        .all();
      const failure = await db
        .prepare('SELECT * FROM atproto_push_delivery_failures')
        .all();
      if (mode === 'retry') {
        assert.equal(outbox.results[0]?.attempts, 1);
        await db.prepare('DELETE FROM atproto_push_outbox').run();
      } else {
        assert.equal(outbox.results.length, 0, mode);
      }
      if (mode === 'bad')
        assert.equal(failure.results[0]?.reason, 'invalid_request');
      if (mode === 'invalid')
        assert.equal(
          (await db.prepare('SELECT * FROM atproto_push_registrations').all())
            .results.length,
          0,
        );
    }
    assert.equal(calls, 5);
    const bucket = await mf.getR2Bucket('OBJECTS');
    for (const [scenario, expected] of [
      ['unavailable', 'processing'],
      ['pending', 'processing'],
      ['error', 'failed'],
      ['download-error', 'failed'],
      ['invalid-mp4', 'failed'],
      ['encoding-download', 'processing'],
      ['token-failure', 'processing'],
      ['unsafe-url', 'processing'],
      ['create-download', 'completed'],
      ['ready', 'completed'],
    ]) {
      videoMode = scenario;
      videoCalls = [];
      await db
        .prepare(
          "INSERT INTO atproto_video_jobs(id,account_id,did,provider_uid,state,input_size) VALUES('video-job','recipient','did:web:example.com',?,'processing',100)",
        )
        .bind(videoUid)
        .run();
      await run();
      const job = await db
        .prepare(
          "SELECT state,blob_json,provider_uid FROM atproto_video_jobs WHERE id='video-job'",
        )
        .first();
      assert.equal(job.state, expected, scenario);
      if (expected === 'completed') {
        const blob = JSON.parse(job.blob_json);
        assert.equal(blob.mimeType, 'video/mp4');
        const stored = await bucket.get(
          'atproto-blobs/recipient/' + blob.ref.$link,
        );
        assert.equal(await stored.text(), '0000ftypisomtest');
        assert.equal(job.provider_uid, null);
        assert(videoCalls.includes('DELETE ' + videoUid));
        if (scenario === 'create-download')
          assert(
            videoCalls.includes('POST ' + videoUid + '/downloads/default'),
          );
      }
      await db
        .prepare("DELETE FROM atproto_video_jobs WHERE id='video-job'")
        .run();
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

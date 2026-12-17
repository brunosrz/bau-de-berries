// Exercise the real scheduled push and video delivery against isolated D1, R2 and provider mocks.
import assert from 'node:assert/strict';
import {
  createECDH,
  createHmac,
  createPrivateKey,
  generateKeyPairSync,
  sign,
  verify,
} from 'node:crypto';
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
  const notificationBodies = [];
  let managedMode = 'allow';
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: {
      APP_ENV: 'local',
      FCM_SERVICE_ACCOUNT_JSON: JSON.stringify(account),
      ATPROTO_JWT_SECRET: 'test-session-signing-secret-for-contact-fixtures',
      CONTACT_HASH_SECRET: 'test-contact-hash-secret-for-contact-fixtures',
      TWILIO_ACCOUNT_SID: 'ACtest123',
      TWILIO_AUTH_TOKEN: 'test-token',
      TWILIO_VERIFY_SERVICE_SID: 'VAtest123',
      ATPROTO_REPO_SIGNING_SECRET:
        'test-repository-signing-secret-for-video-fixtures',
      ATPROTO_STREAM_ACCOUNT_ID: 'a'.repeat(32),
      ATPROTO_STREAM_API_TOKEN: 'stream-test-token',
    },
    d1Databases: { DB: 'push-test' },
    r2Buckets: { OBJECTS: 'delivery-objects' },
    outboundService: async (request) => {
      const url = new URL(request.url);
      if (
        url.hostname === 'manager.example.com' &&
        url.pathname === '/.well-known/did.json'
      )
        return Response.json({
          id: 'did:web:manager.example.com',
          service: [
            { id: '#app', serviceEndpoint: 'https://policy.example.com' },
          ],
        });
      if (url.hostname === 'policy.example.com') {
        assert.equal(
          url.pathname,
          '/xrpc/com.atproto.managedspace.checkAccess',
        );
        const auth = request.headers
          .get('Authorization')
          .slice('Bearer '.length);
        const claims = JSON.parse(Buffer.from(auth.split('.')[1], 'base64url'));
        assert.equal(claims.iss, 'did:web:example.com');
        assert.equal(claims.aud, 'did:web:manager.example.com#app');
        if (managedMode === 'unavailable')
          return Response.json({}, { status: 503 });
        return Response.json({ read: managedMode === 'allow', write: false });
      }
      if (url.hostname === 'notify.example.com') {
        const body = await request.json();
        if (url.pathname === '/xrpc/com.atproto.space.confirmRegistration')
          return Response.json({
            challenge:
              body.token === 'bad-registration' ? 'wrong' : body.challenge,
          });
        assert.equal(url.pathname, '/xrpc/com.atproto.space.notifySpaceUpdate');
        notificationBodies.push(body);
        return Response.json(
          {},
          { status: body.token === 'retry' ? 503 : 200 },
        );
      }
      if (url.hostname === 'verify.twilio.com') {
        assert.equal(
          request.headers.get('Authorization'),
          'Basic ' + Buffer.from('ACtest123:test-token').toString('base64'),
        );
        const form = new URLSearchParams(await request.text());
        assert(form.get('To').startsWith('+'));
        return Response.json({
          status: url.pathname.endsWith('VerificationCheck')
            ? form.get('Code') === '123456'
              ? 'approved'
              : 'pending'
            : 'pending',
        });
      }
      if (url.hostname === 'api.cloudflare.com') {
        assert.equal(
          request.headers.get('Authorization'),
          'Bearer stream-test-token',
        );
        const path = url.pathname.split('/stream/')[1];
        videoCalls.push(request.method + ' ' + path);
        if (path === 'direct_upload') {
          assert.equal(request.method, 'POST');
          assert.equal((await request.json()).requireSignedURLs, true);
          if (videoMode === 'upload-failure')
            return Response.json({}, { status: 503 });
          return Response.json({
            success: true,
            result: {
              uid: videoUid,
              uploadURL: 'https://upload.videodelivery.net/upload/test',
            },
          });
        }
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
      if (url.hostname === 'upload.videodelivery.net') {
        assert.equal(request.method, 'POST');
        assert.match(
          request.headers.get('Content-Type'),
          /^multipart\/form-data; boundary=/,
        );
        assert((await request.text()).includes('0000ftypisomtest'));
        return new Response('uploaded');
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
CREATE TABLE forum_accounts(id TEXT PRIMARY KEY,status TEXT,atproto_did TEXT,handle TEXT,email TEXT,email_verified_at TEXT,display_name TEXT,avatar_url TEXT);
CREATE TABLE atproto_visible_notifications(id TEXT,recipient_account_id TEXT,actor_account_id TEXT,kind TEXT);
CREATE TABLE atproto_effective_blocks(actor_account_id TEXT,target_account_id TEXT);
CREATE TABLE forum_follows(follower_account_id TEXT,followed_account_id TEXT);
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
        'atproto_sessions',
        'atproto_app_passwords',
        'atproto_contact_challenges',
        'atproto_contact_tokens',
        'atproto_contact_phones',
        'atproto_contact_imports',
        'atproto_contact_dismissals',
        'atproto_phone_verification_cooldowns',
        'atproto_spaces',
        'atproto_space_writers',
        'atproto_space_records',
        'atproto_space_notify',
        'atproto_space_notify_queue',
        'atproto_video_parts',
        'atproto_video_garbage',
        'atproto_video_jobs',
        'atproto_blobs',
        'ozone_scheduled_actions',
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

    // Sign real service JWTs for the local fixture repository.
    const did = 'did:web:example.com';
    await db
      .prepare("UPDATE forum_accounts SET atproto_did=? WHERE id='recipient'")
      .bind(did)
      .run();
    const secret = 'test-repository-signing-secret-for-video-fixtures';
    const d = createHmac('sha256', secret)
      .update('baudeberries-atproto-repo-secp256k1-v1\0')
      .update(did)
      .update(Buffer.from([0]))
      .digest();
    const ecdh = createECDH('secp256k1');
    ecdh.setPrivateKey(d);
    const point = ecdh.getPublicKey();
    const key = createPrivateKey({
      format: 'jwk',
      key: {
        kty: 'EC',
        crv: 'secp256k1',
        d: d.toString('base64url'),
        x: point.subarray(1, 33).toString('base64url'),
        y: point.subarray(33).toString('base64url'),
      },
    });
    const token = (method) => {
      const encode = (v) =>
        Buffer.from(JSON.stringify(v)).toString('base64url');
      const now = Math.floor(Date.now() / 1000);
      const input =
        encode({ alg: 'ES256K', typ: 'JWT', kid: '#atproto' }) +
        '.' +
        encode({
          iss: did,
          aud: 'did:web:api.baudeberries.com#video',
          lxm: 'app.bsky.video.' + method,
          iat: now,
          exp: now + 300,
          jti: 'video-test',
        });
      const signature = sign('sha256', Buffer.from(input), {
        key,
        dsaEncoding: 'ieee-p1363',
      });
      const order = BigInt(
        '0xfffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141',
      );
      const s = BigInt('0x' + signature.subarray(32).toString('hex'));
      if (s > order / 2n)
        Buffer.from((order - s).toString(16).padStart(64, '0'), 'hex').copy(
          signature,
          32,
        );
      return input + '.' + signature.toString('base64url');
    };
    const call = async (
      method,
      { query = '', body, type = 'application/json' } = {},
    ) => {
      const response = await mf.dispatchFetch(
        'http://localhost/xrpc/app.bsky.video.' + method + query,
        {
          method: ['getUploadStatus', 'getUploadLimits'].includes(method)
            ? 'GET'
            : 'POST',
          headers: {
            Authorization: 'Bearer ' + token(method),
            'Content-Type': type,
          },
          body,
        },
      );
      return { status: response.status, body: await response.json() };
    };
    const start = await call('startUpload', {
      body: JSON.stringify({ sizeBytes: 16, mimeType: 'video/mp4' }),
    });
    assert.equal(start.status, 200, JSON.stringify(start.body));
    const jobId = start.body.jobId;
    const query = '?' + new URLSearchParams({ jobId, partNumber: '1' });
    const missing = await call('finishUpload', {
      body: JSON.stringify({ jobId }),
    });
    assert.equal(missing.body.error, 'MissingParts');
    const wrongType = await call('uploadPart', {
      query,
      body: '0000ftypisomtest',
    });
    assert.equal(wrongType.body.error, 'UnsupportedContentType');
    const wrongSize = await call('uploadPart', {
      query,
      body: 'short',
      type: 'application/octet-stream',
    });
    assert.equal(wrongSize.body.error, 'PartSizeMismatch');
    const part = await call('uploadPart', {
      query,
      body: '0000ftypisomtest',
      type: 'application/octet-stream',
    });
    assert.equal(part.status, 200, JSON.stringify(part.body));
    const status = await call('getUploadStatus', { query });
    assert.deepEqual(status.body.receivedParts, [1]);
    const finished = await call('finishUpload', {
      body: JSON.stringify({ jobId }),
    });
    assert.equal(finished.status, 200, JSON.stringify(finished.body));
    assert.equal(finished.body.jobStatus.state, 'JOB_STATE_ENCODING');
    const repeated = await call('finishUpload', {
      body: JSON.stringify({ jobId }),
    });
    assert.equal(repeated.status, 200);
    const second = await call('startUpload', {
      body: JSON.stringify({ sizeBytes: 16, mimeType: 'video/mp4' }),
    });
    assert.equal(second.status, 200);
    const aborted = await call('abortUpload', {
      body: JSON.stringify({ jobId: second.body.jobId }),
    });
    assert.equal(aborted.body.state, 'aborted');
    const limits = await call('getUploadLimits');
    assert.equal(limits.status, 200);
    assert.equal(limits.body.canUpload, true);
    const invalidVideo = await call('uploadVideo', {
      body: 'invalid',
      type: 'video/mp4',
    });
    assert.equal(invalidVideo.body.error, 'InvalidRequest');
    videoMode = 'upload-failure';
    const failedUpload = await call('uploadVideo', {
      body: '0000ftypisomtest',
      type: 'video/mp4',
    });
    assert.equal(failedUpload.status, 503);
    assert.equal(failedUpload.body.error, 'VideoServiceUnavailable');
    videoMode = 'pending';
    const direct = await call('uploadVideo', {
      body: '0000ftypisomtest',
      type: 'video/mp4',
    });
    assert.equal(direct.status, 200, JSON.stringify(direct.body));
    assert.equal(direct.body.jobStatus.state, 'JOB_STATE_ENCODING');
    const jobResponse = await mf.dispatchFetch(
      'http://localhost/xrpc/app.bsky.video.getJobStatus?jobId=' +
        direct.body.jobStatus.jobId,
    );
    assert.equal(
      (await jobResponse.json()).jobStatus.state,
      'JOB_STATE_ENCODING',
    );

    // Durable space notifications coalesce revisions and retry failed deliveries.
    const space = 'at:space/did:web:example.com/com.example.group/test';
    const repo = 'did:web:writer.example.com';
    const endpoint = 'https://notify.example.com';
    await db
      .prepare(
        "INSERT INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision) VALUES(?,'recipient','com.example.group','test','{}','members','2222222222222')",
      )
      .bind(space)
      .run();
    await db
      .prepare(
        "INSERT INTO atproto_space_writers(space_uri,repo_did,repo_rev,space_rev,removed) VALUES(?,?, '2222222222222','2222222222222',0)",
      )
      .bind(space, repo)
      .run();
    for (const [token, expiry, removed, expected] of [
      ['success', 9999999999, 0, 'repoWrite'],
      ['removed', 9999999999, 1, 'repoRemoved'],
      ['expired', 1, 0, 'registrationExpired'],
      ['retry', 9999999999, 0, 'repoWrite'],
    ]) {
      await db
        .prepare('UPDATE atproto_space_writers SET removed=? WHERE space_uri=?')
        .bind(removed, space)
        .run();
      await db
        .prepare(
          'INSERT INTO atproto_space_notify(space_uri,endpoint,token,expires_at) VALUES(?,?,?,?)',
        )
        .bind(space, endpoint, token, expiry)
        .run();
      await db
        .prepare(
          "INSERT INTO atproto_space_notify_queue(space_uri,endpoint,token,repo_did,space_rev) VALUES(?,?,?,?, '2222222222222')",
        )
        .bind(space, endpoint, token, repo)
        .run();
      await run();
      const last = notificationBodies.at(-1);
      assert.equal(last.token, token);
      assert(last.update.$type.endsWith(expected), JSON.stringify(last));
      const queue = await db
        .prepare(
          'SELECT attempts FROM atproto_space_notify_queue WHERE token=?',
        )
        .bind(token)
        .first();
      if (token === 'retry') assert.equal(queue.attempts, 1);
      else assert.equal(queue, null);
      const registration = await db
        .prepare('SELECT token FROM atproto_space_notify WHERE token=?')
        .bind(token)
        .first();
      if (token === 'expired') assert.equal(registration, null);
      await db
        .prepare('DELETE FROM atproto_space_notify WHERE token=?')
        .bind(token)
        .run();
    }
    // Managed spaces consult the registered service and fail closed on errors.
    const managedSpace =
      'at:space/did:web:example.com/com.example.group/managed';
    await db
      .prepare(
        "INSERT INTO atproto_spaces(uri,authority_id,space_type,skey,policy_json,policy_type,revision) VALUES(?,'recipient','com.example.group','managed',?,'managed','2222222222222')",
      )
      .bind(
        managedSpace,
        JSON.stringify({
          $type: 'com.atproto.managedspace.policy',
          managingApp: 'did:web:manager.example.com#app',
        }),
      )
      .run();
    for (const [scenario, status, error] of [
      ['deny', 400, 'SpaceNotFound'],
      ['unavailable', 502, 'UpstreamFailure'],
      ['allow', 200, undefined],
    ]) {
      managedMode = scenario;
      const response = await mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.space.authorizeSpaceSync',
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            space: managedSpace,
            credentialKey:
              'did:key:zDnaepsL7AXenJkVYdkh5KuKsSU7Ykh7kyXaLLU7auN9FWSiZ',
          }),
        },
      );
      const body = await response.json();
      assert.equal(response.status, status, JSON.stringify(body));
      if (error) assert.equal(body.error, error);
      else
        assert.equal(
          JSON.parse(Buffer.from(body.credential.split('.')[1], 'base64url'))
            .sub,
          managedSpace,
        );
    }
    const registerNotify = async (token) => {
      const response = await mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.space.authorizeSpaceSync',
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            space: managedSpace,
            credentialKey:
              'did:key:zDnaepsL7AXenJkVYdkh5KuKsSU7Ykh7kyXaLLU7auN9FWSiZ',
            notify: { endpoint, token },
          }),
        },
      );
      return { status: response.status, body: await response.json() };
    };
    assert.equal(
      (await registerNotify('bad-registration')).body.error,
      'RegistrationNotConfirmed',
    );
    assert.equal((await registerNotify('registered')).status, 200);
    assert.equal((await registerNotify('registered')).status, 200);
    assert.equal(
      (
        await db
          .prepare(
            "SELECT COUNT(*) AS n FROM atproto_space_notify WHERE token='registered'",
          )
          .first()
      ).n,
      1,
    );
    // Exercise SMS verification, one-use imports, mutual matching and deletion.
    const session = async (id, issuer) => {
      await db
        .prepare(
          "INSERT INTO forum_accounts(id,status,atproto_did,handle,display_name) VALUES(?,'active',?,?,?) ON CONFLICT(id) DO UPDATE SET atproto_did=excluded.atproto_did,handle=excluded.handle,display_name=excluded.display_name",
        )
        .bind(id, issuer, id, id)
        .run();
      await db
        .prepare(
          "INSERT INTO atproto_sessions(id,account_id,refresh_token_hash,expires_at) VALUES(?,?,?,datetime('now','+1 hour'))",
        )
        .bind(id, id, id.padEnd(64, 'a'))
        .run();
      const encode = (v) =>
        Buffer.from(JSON.stringify(v)).toString('base64url');
      const now = Math.floor(Date.now() / 1000);
      const input =
        encode({ alg: 'HS256', typ: 'JWT' }) +
        '.' +
        encode({
          iss: issuer,
          sub: issuer,
          aud: 'did:web:api.baudeberries.com',
          iat: now,
          exp: now + 3600,
          jti: id,
          sessionId: id,
          scope: 'com.atproto.access',
          privileged: true,
        });
      return (
        input +
        '.' +
        createHmac('sha256', 'test-session-signing-secret-for-contact-fixtures')
          .update(input)
          .digest('base64url')
      );
    };
    const alice = await session('alice', 'did:web:alice.example.com');
    const bob = await session('bob', 'did:web:bob.example.com');
    const contact = async (method, token, payload, query = '') => {
      const response = await mf.dispatchFetch(
        'http://localhost/xrpc/app.bsky.contact.' + method + query,
        {
          method: ['getMatches', 'getSyncStatus'].includes(method)
            ? 'GET'
            : 'POST',
          headers: {
            Authorization: 'Bearer ' + token,
            'Content-Type': 'application/json',
          },
          body: payload === undefined ? undefined : JSON.stringify(payload),
        },
      );
      return { status: response.status, body: await response.json() };
    };
    const phones = ['+15550000001', '+15550000002'];
    const contactTokens = [];
    for (const [index, auth] of [alice, bob].entries()) {
      const phone = phones[index];
      assert.equal(
        (await contact('startPhoneVerification', auth, { phone })).status,
        200,
      );
      assert.equal(
        (await contact('startPhoneVerification', auth, { phone })).status,
        429,
      );
      assert.equal(
        (await contact('verifyPhone', auth, { phone, code: '000000' })).status,
        400,
      );
      const verified = await contact('verifyPhone', auth, {
        phone,
        code: '123456',
      });
      assert.equal(verified.status, 200, JSON.stringify(verified.body));
      contactTokens.push(verified.body.token);
    }
    // A verification token belongs only to the account that requested it.
    assert.equal(
      (
        await contact('importContacts', bob, {
          token: contactTokens[0],
          contacts: [phones[0]],
        })
      ).body.error,
      'InvalidToken',
    );
    assert.equal(
      (await contact('startPhoneVerification', alice, { phone: 'not-a-phone' }))
        .body.error,
      'InvalidPhone',
    );
    assert.equal(
      (await contact('verifyPhone', alice, { phone: phones[0], code: 'abc' }))
        .body.error,
      'InvalidCode',
    );
    const signupSms = async (phoneNumber) => {
      const response = await mf.dispatchFetch(
        'http://localhost/xrpc/com.atproto.temp.requestPhoneVerification',
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ phoneNumber }),
        },
      );
      return response.status;
    };
    assert.equal(await signupSms('+15550000003'), 200);
    assert.equal(await signupSms('+15550000003'), 429);
    assert.equal(await signupSms('invalid'), 400);
    const importedBob = await contact('importContacts', bob, {
      token: contactTokens[1],
      contacts: [phones[0]],
    });
    assert.equal(importedBob.status, 200);
    assert.deepEqual(importedBob.body.matchesAndContactIndexes, []);
    const importedAlice = await contact('importContacts', alice, {
      token: contactTokens[0],
      contacts: [phones[1], 'invalid', phones[0]],
    });
    assert.equal(importedAlice.status, 200);
    assert.equal(
      importedAlice.body.matchesAndContactIndexes[0].match.did,
      'did:web:bob.example.com',
    );
    assert.equal(
      importedAlice.body.matchesAndContactIndexes[0].contactIndex,
      0,
    );
    assert.equal(
      (
        await contact('importContacts', alice, {
          token: contactTokens[0],
          contacts: [phones[1]],
        })
      ).body.error,
      'InvalidToken',
    );
    const matches = await contact('getMatches', alice);
    assert.equal(matches.body.matches.length, 1);
    assert.equal(
      (await contact('getMatches', alice, undefined, '?limit=0')).body.error,
      'InvalidLimit',
    );
    assert.equal(
      (await contact('getSyncStatus', alice)).body.syncStatus.matchesCount,
      1,
    );
    assert.equal(
      (
        await contact('dismissMatch', alice, {
          subject: 'did:web:bob.example.com',
        })
      ).status,
      200,
    );
    assert.equal((await contact('getMatches', alice)).body.matches.length, 0);
    assert.equal((await contact('removeData', alice, {})).status, 200);
    assert.deepEqual((await contact('getSyncStatus', alice)).body, {});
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

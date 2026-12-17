import assert from 'node:assert/strict';
import { readFile, readdir } from 'node:fs/promises';
import { DatabaseSync } from 'node:sqlite';
import { Miniflare, Response, convertV4MiniflareOptions } from 'miniflare';

// Verify the durable PLC job transitions without contacting the public directory.
export async function testWorkerPlc({ coverage, saveProfile }) {
  const did = 'did:plc:abcdefghijklmnopqrstuvwx';
  let fail = true;
  let posts = [];
  const options = convertV4MiniflareOptions({
    modules: true,
    script: 'export default {}',
    compatibilityDate: '2026-12-07',
    bindings: {
      APP_ENV: 'production',
      ATPROTO_PLC_ROTATION_SECRET: 'rotation-secret-for-local-test-1234567890',
      ATPROTO_REPO_SIGNING_SECRET:
        'repository-secret-for-local-test-1234567890',
    },
    d1Databases: { DB: 'plc-test' },
    outboundService: async (request) => {
      const url = new URL(request.url);
      if (url.hostname === 'plc.directory') {
        if (request.method === 'POST') {
          assert.equal(url.pathname, '/' + did);
          posts.push(await request.text());
          return Response.json({}, { status: fail ? 503 : 200 });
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
        contents: `import Worker from './index.js';
export default { async fetch(request,env,ctx) {
 const worker=new Worker(ctx,env);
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
      // Scheduled maintenance uses these tables even when no jobs are pending.
      for (const name of [
        'forum_accounts',
        'atproto_plc_jobs',
        'atproto_sessions',
        'atproto_oauth_sessions',
        'atproto_oauth_requests',
        'atproto_push_registrations',
        'atproto_push_delivery_failures',
        'atproto_push_outbox',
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
        'atproto_crawl_hosts',
        'atproto_discovery_queue',
        'atproto_federated_repos',
        'atproto_feed_interactions',
        'atproto_video_uploads',
      ]) {
        const table = schema
          .prepare(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name=?",
          )
          .get(name);
        if (table) await db.prepare(table.sql).run();
      }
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

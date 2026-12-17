import assert from 'node:assert/strict';

// Verify recovery and expiry against the Worker and its isolated D1 database.
export async function testScheduledModeration(db, run, issuer) {
  // Recover durable moderation events left pending by an interrupted worker.
  const subject = JSON.stringify({ did: issuer });
  const insertEvent = (type, event) =>
    db
      .prepare(
        "INSERT INTO ozone_moderation_events(subject_key,subject_json,event_type,event_json,created_by,actor_account_id,created_at) VALUES (?1,?2,?3,?4,?1,'plc-user',datetime('now','-10 minutes'))",
      )
      .bind(issuer, subject, type, JSON.stringify(event))
      .run();
  for (const [type, event] of [
    ['modEventPriorityScore', { score: 73 }],
    ['modEventMute', { durationInHours: 2 }],
    ['modEventMuteReporter', { durationInHours: 3 }],
    ['modEventTag', { add: ['review'], remove: [], durationInHours: 2 }],
    ['modEventComment', { sticky: true, comment: 'Review' }],
    ['modEventAcknowledge', {}],
    [
      'modEventLabel',
      { createLabelVals: ['spam'], negateLabelVals: [], durationInHours: 1 },
    ],
  ])
    await insertEvent(type, event);
  await run();
  const state = await db
    .prepare('SELECT * FROM ozone_subject_state WHERE subject_key=?1')
    .bind(issuer)
    .first();
  assert.equal(state.priority_score, 73);
  assert.equal(state.sticky_comment, 'Review');
  assert.equal(state.review_state, 'acknowledged');
  assert.ok(state.muted_until);
  assert.ok(state.reporter_muted_until);
  assert.equal(
    (
      await db
        .prepare(
          "SELECT count(*) AS n FROM ozone_moderation_events WHERE state='applied'",
        )
        .first()
    ).n,
    7,
  );
  const scheduled = await db
    .prepare('SELECT * FROM ozone_scheduled_actions')
    .first();
  assert.equal(scheduled.action, 'negateLabel');
  await db
    .prepare(
      "UPDATE ozone_scheduled_actions SET due_at=datetime('now','-1 minute')",
    )
    .run();
  await run();
  const labels = await db
    .prepare('SELECT label_json FROM atproto_label_events ORDER BY seq')
    .all();
  assert.equal(labels.results.length, 2);
  assert.equal(JSON.parse(labels.results[1].label_json).neg, true);
  assert.ok(
    (
      await db
        .prepare('SELECT completed_at FROM ozone_scheduled_actions')
        .first()
    ).completed_at,
  );
  for (const [type, event] of [
    ['modEventUnmute', {}],
    ['modEventUnmuteReporter', {}],
    ['modEventTag', { add: ['resolved'], remove: ['review'] }],
    ['modEventEscalate', {}],
  ])
    await insertEvent(type, event);
  // A pending email for a missing account must fail without sending anything.
  await db
    .prepare(
      "INSERT INTO ozone_moderation_events(subject_key,subject_json,event_type,event_json,created_by,actor_account_id,created_at) VALUES ('did:plc:missing','{\"did\":\"did:plc:missing\"}','modEventEmail','{}',?1,'plc-user',datetime('now','-10 minutes'))",
    )
    .bind(issuer)
    .run();
  await run();
  const cleared = await db
    .prepare('SELECT * FROM ozone_subject_state WHERE subject_key=?1')
    .bind(issuer)
    .first();
  assert.equal(cleared.muted_until, null);
  assert.equal(cleared.reporter_muted_until, null);
  assert.equal(cleared.review_state, 'escalated');
  const tags = await db
    .prepare('SELECT tag FROM ozone_subject_tags WHERE subject_key=?1')
    .bind(issuer)
    .all();
  assert.deepEqual(
    tags.results.map((r) => r.tag),
    ['resolved'],
  );
  assert.equal(
    (
      await db
        .prepare(
          "SELECT state FROM ozone_moderation_events WHERE subject_key='did:plc:missing'",
        )
        .first()
    ).state,
    'failed',
  );
}

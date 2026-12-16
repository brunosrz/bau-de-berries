CREATE TABLE ozone_scheduled_moderation (
  id TEXT PRIMARY KEY,
  did TEXT NOT NULL,
  actor_id TEXT NOT NULL,
  actor_did TEXT NOT NULL,
  action_json TEXT NOT NULL CHECK(json_valid(action_json)),
  tool_json TEXT,
  execute_at TEXT,
  execute_after TEXT,
  execute_until TEXT,
  due_at TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','running','executed','cancelled','failed')),
  lease_until TEXT,
  execution_event_id INTEGER REFERENCES ozone_moderation_events(id),
  failure TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX ozone_moderation_due ON ozone_scheduled_moderation(status,due_at);

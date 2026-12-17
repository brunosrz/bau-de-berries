CREATE TABLE ozone_moderation_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  subject_key TEXT NOT NULL,
  subject_json TEXT NOT NULL CHECK(json_valid(subject_json)),
  event_type TEXT NOT NULL,
  event_json TEXT NOT NULL CHECK(json_valid(event_json)),
  created_by TEXT NOT NULL,
  actor_account_id TEXT NOT NULL,
  external_id TEXT,
  tool_json TEXT,
  report_action_json TEXT,
  state TEXT NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','applied','failed')),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX ozone_external_event ON ozone_moderation_events(subject_key,event_type,external_id) WHERE external_id IS NOT NULL;
CREATE INDEX ozone_events_subject ON ozone_moderation_events(subject_key,id);
CREATE TABLE ozone_subject_state (
  subject_key TEXT PRIMARY KEY,
  muted_until TEXT,
  reporter_muted_until TEXT,
  priority_score INTEGER CHECK(priority_score BETWEEN 0 AND 100),
  sticky_comment TEXT,
  review_state TEXT
);
CREATE TABLE ozone_subject_tags (
  subject_key TEXT NOT NULL,
  tag TEXT NOT NULL,
  expires_at TEXT,
  PRIMARY KEY(subject_key,tag)
);
CREATE TABLE ozone_scheduled_actions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id INTEGER NOT NULL REFERENCES ozone_moderation_events(id),
  subject_key TEXT NOT NULL,
  action TEXT NOT NULL,
  value TEXT,
  due_at TEXT NOT NULL,
  completed_at TEXT
);
CREATE INDEX ozone_scheduled_due ON ozone_scheduled_actions(due_at) WHERE completed_at IS NULL;
ALTER TABLE forum_reports ADD COLUMN is_escalated INTEGER NOT NULL DEFAULT 0 CHECK(is_escalated IN (0,1));
ALTER TABLE forum_reports ADD COLUMN is_muted INTEGER NOT NULL DEFAULT 0 CHECK(is_muted IN (0,1));
CREATE TRIGGER ozone_report_mute AFTER INSERT ON forum_reports BEGIN
  UPDATE forum_reports SET is_muted=1 WHERE report_number=NEW.report_number AND EXISTS(
    SELECT 1 FROM ozone_subject_state s WHERE
      (s.subject_key=coalesce(json_extract(NEW.subject_json,'$.uri'),json_extract(NEW.subject_json,'$.did')) AND s.muted_until>CURRENT_TIMESTAMP)
      OR (s.subject_key=(SELECT atproto_did FROM forum_accounts WHERE id=NEW.reporter_account_id) AND s.reporter_muted_until>CURRENT_TIMESTAMP)
  );
END;
CREATE TABLE ozone_event_reports (
  event_id INTEGER NOT NULL REFERENCES ozone_moderation_events(id),
  report_number INTEGER NOT NULL REFERENCES forum_reports(report_number) ON DELETE CASCADE,
  PRIMARY KEY(event_id,report_number)
);

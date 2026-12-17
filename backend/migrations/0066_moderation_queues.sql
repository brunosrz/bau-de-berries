CREATE TABLE moderation_queues (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  config_json TEXT NOT NULL CHECK(json_valid(config_json)),
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
  strict_access INTEGER NOT NULL DEFAULT 0 CHECK(strict_access IN (0,1)),
  deleted_at TEXT
);
ALTER TABLE forum_reports ADD COLUMN queue_id INTEGER REFERENCES moderation_queues(id);
CREATE INDEX forum_reports_queue ON forum_reports(queue_id,status,report_number);
CREATE TABLE moderation_queue_assignments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  queue_id INTEGER NOT NULL REFERENCES moderation_queues(id),
  moderator_did TEXT NOT NULL,
  start_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  end_at TEXT
);
CREATE UNIQUE INDEX moderation_queue_active_member ON moderation_queue_assignments(queue_id,moderator_did) WHERE end_at IS NULL;
CREATE TABLE moderation_queue_activity (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  report_number INTEGER NOT NULL REFERENCES forum_reports(report_number) ON DELETE CASCADE,
  queue_id INTEGER REFERENCES moderation_queues(id),
  actor_did TEXT,
  note TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
-- Automatic routing uses the same report subjects and labels as moderation.
CREATE TRIGGER moderation_route_report AFTER INSERT ON forum_reports BEGIN
  UPDATE forum_reports SET queue_id=(
    SELECT q.id FROM moderation_queues q WHERE q.enabled=1 AND q.deleted_at IS NULL
    AND (coalesce(json_array_length(q.config_json,'$.subjectTypes'),0)>0 OR coalesce(json_array_length(q.config_json,'$.reportTypes'),0)>0)
    AND (coalesce(json_array_length(q.config_json,'$.subjectTypes'),0)=0 OR
      (json_extract(NEW.subject_json,'$.uri') IS NOT NULL AND EXISTS(SELECT 1 FROM json_each(q.config_json,'$.subjectTypes') WHERE value='record')) OR
      (json_extract(NEW.subject_json,'$.did') IS NOT NULL AND EXISTS(SELECT 1 FROM json_each(q.config_json,'$.subjectTypes') WHERE value='account')))
    AND (json_extract(q.config_json,'$.collection') IS NULL OR instr(json_extract(NEW.subject_json,'$.uri'),'/' || json_extract(q.config_json,'$.collection') || '/')>0)
    AND (coalesce(json_array_length(q.config_json,'$.reportTypes'),0)=0 OR NEW.reason_type IN (SELECT value FROM json_each(q.config_json,'$.reportTypes')))
    AND (coalesce(json_array_length(q.config_json,'$.reporterTags'),0)=0 OR EXISTS(
      SELECT 1 FROM atproto_label_events l JOIN forum_accounts a ON a.atproto_did=l.uri
      WHERE a.id=NEW.reporter_account_id AND l.val IN (SELECT value FROM json_each(q.config_json,'$.reporterTags'))
      AND coalesce(json_extract(l.label_json,'$.neg'),0)=0 AND NOT EXISTS(SELECT 1 FROM atproto_label_events n WHERE n.uri=l.uri AND n.val=l.val AND n.seq>l.seq)))
    AND (coalesce(json_array_length(q.config_json,'$.accountTags'),0)=0 OR EXISTS(
      SELECT 1 FROM atproto_label_events l WHERE l.uri=coalesce(json_extract(NEW.subject_json,'$.did'),
        substr(json_extract(NEW.subject_json,'$.uri'),6,instr(substr(json_extract(NEW.subject_json,'$.uri'),6),'/')-1))
      AND l.val IN (SELECT value FROM json_each(q.config_json,'$.accountTags'))
      AND coalesce(json_extract(l.label_json,'$.neg'),0)=0 AND NOT EXISTS(SELECT 1 FROM atproto_label_events n WHERE n.uri=l.uri AND n.val=l.val AND n.seq>l.seq)))
    ORDER BY q.id LIMIT 1
  ) WHERE report_number=NEW.report_number;
END;

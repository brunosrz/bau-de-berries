CREATE TABLE ozone_report_activities (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 report_number INTEGER NOT NULL REFERENCES forum_reports(report_number) ON DELETE CASCADE,
 kind TEXT NOT NULL,
 actor_did TEXT NOT NULL,
 previous_status TEXT,
 internal_note TEXT,
 public_note TEXT,
 automated INTEGER NOT NULL DEFAULT 0 CHECK(automated IN (0,1)),
 meta_json TEXT,
 request_key TEXT UNIQUE,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX ozone_report_activity_report ON ozone_report_activities(report_number,id DESC);
CREATE INDEX ozone_report_activity_actor ON ozone_report_activities(actor_did,id DESC);
INSERT INTO ozone_report_activities(report_number,kind,actor_did,previous_status,automated,created_at)
SELECT report_number,CASE WHEN status IN ('resolved','dismissed') THEN 'closeActivity'
 WHEN status='reviewing' THEN 'assignmentActivity' ELSE 'reopenActivity' END,
 actor_did,'open',0,strftime('%Y-%m-%dT%H:%M:%fZ',created_at)
FROM moderation_report_events WHERE kind='status' AND actor_did IS NOT NULL;
CREATE TABLE ozone_activity_write_guard(report_number INTEGER PRIMARY KEY);
CREATE TRIGGER ozone_activity_status AFTER UPDATE OF status ON forum_reports
WHEN OLD.status<>NEW.status AND NEW.reviewed_by IS NOT NULL
 AND NOT EXISTS(SELECT 1 FROM ozone_activity_write_guard WHERE report_number=NEW.report_number) BEGIN
 INSERT INTO ozone_report_activities(report_number,kind,actor_did,previous_status)
 VALUES(NEW.report_number,CASE WHEN NEW.status IN ('resolved','dismissed') THEN 'closeActivity'
 WHEN NEW.status='reviewing' THEN 'assignmentActivity' ELSE 'reopenActivity' END,
 (SELECT atproto_did FROM forum_accounts WHERE id=NEW.reviewed_by),
 CASE WHEN OLD.status IN ('resolved','dismissed') THEN 'closed' WHEN OLD.status='reviewing' THEN 'assigned'
 WHEN OLD.is_escalated=1 THEN 'escalated' WHEN OLD.queue_id IS NOT NULL THEN 'queued' ELSE 'open' END);
END;

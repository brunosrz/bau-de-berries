-- Protocol and native reports share a durable event history.
CREATE TABLE moderation_report_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  report_number INTEGER NOT NULL REFERENCES forum_reports(report_number) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK(kind IN ('created','status')),
  actor_did TEXT,
  status TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX moderation_report_events_report ON moderation_report_events(report_number,id);
INSERT INTO moderation_report_events(report_number,kind,actor_did,status,created_at)
SELECT r.report_number,'created',a.atproto_did,r.status,r.created_at
FROM forum_reports r LEFT JOIN forum_accounts a ON a.id=r.reporter_account_id ORDER BY r.report_number;
CREATE TRIGGER moderation_report_created AFTER INSERT ON forum_reports BEGIN
  INSERT INTO moderation_report_events(report_number,kind,actor_did,status,created_at)
  VALUES(NEW.report_number,'created',(SELECT atproto_did FROM forum_accounts WHERE id=NEW.reporter_account_id),NEW.status,NEW.created_at);
END;
CREATE TRIGGER moderation_report_status AFTER UPDATE OF status ON forum_reports WHEN OLD.status<>NEW.status BEGIN
  INSERT INTO moderation_report_events(report_number,kind,actor_did,status)
  VALUES(NEW.report_number,'status',(SELECT atproto_did FROM forum_accounts WHERE id=NEW.reviewed_by),NEW.status);
END;

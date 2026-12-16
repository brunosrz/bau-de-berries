CREATE TABLE moderation_report_assignments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  report_number INTEGER NOT NULL REFERENCES forum_reports(report_number) ON DELETE CASCADE,
  moderator_did TEXT NOT NULL,
  start_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  end_at TEXT,
  permanent INTEGER NOT NULL DEFAULT 0 CHECK(permanent IN (0,1))
);
CREATE UNIQUE INDEX moderation_one_active_assignment ON moderation_report_assignments(report_number) WHERE end_at IS NULL;
CREATE INDEX moderation_assignments_did ON moderation_report_assignments(moderator_did,id);
CREATE TRIGGER moderation_close_assignment AFTER UPDATE OF status ON forum_reports
WHEN NEW.status IN ('resolved','dismissed','open') AND OLD.status<>NEW.status BEGIN
  UPDATE moderation_report_assignments SET end_at=CURRENT_TIMESTAMP WHERE report_number=NEW.report_number AND end_at IS NULL;
END;

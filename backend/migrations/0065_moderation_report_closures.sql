CREATE TABLE moderation_report_closures (
  operation_id TEXT NOT NULL,
  report_number INTEGER NOT NULL REFERENCES forum_reports(report_number) ON DELETE CASCADE,
  actor_account_id TEXT NOT NULL,
  internal_note TEXT,
  automated INTEGER NOT NULL DEFAULT 0 CHECK(automated IN (0,1)),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY(operation_id,report_number)
);

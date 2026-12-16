-- One report queue for native and AT Protocol moderation.
ALTER TABLE forum_reports RENAME TO forum_reports_legacy;
DROP INDEX IF EXISTS forum_reports_status_created_at;
CREATE TABLE forum_reports (
    report_number INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    post_id TEXT REFERENCES forum_posts(id) ON DELETE CASCADE,
    reporter_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    subject_json TEXT,
    reason_type TEXT NOT NULL DEFAULT 'com.atproto.moderation.defs#reasonOther',
    reason TEXT,
    mod_tool_json TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','reviewing','resolved','dismissed')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    reviewed_by TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    reviewed_at TEXT
);
INSERT INTO forum_reports (id, post_id, reporter_account_id, reason, status, created_at)
SELECT id, post_id, reporter_account_id, reason, status, created_at FROM forum_reports_legacy;
DROP TABLE forum_reports_legacy;
CREATE INDEX forum_reports_status_created_at ON forum_reports(status, created_at, report_number);

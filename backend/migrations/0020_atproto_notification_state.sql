CREATE TABLE atproto_notification_state (
    account_id TEXT PRIMARY KEY NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    seen_at TEXT,
    preferences_json TEXT NOT NULL DEFAULT '{}',
    priority INTEGER NOT NULL DEFAULT 0 CHECK (priority IN (0, 1))
);

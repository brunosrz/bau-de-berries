CREATE TABLE forum_social_preferences (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    preferences_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

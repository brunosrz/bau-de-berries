-- Self-deactivation is distinct from administrative suspension.
CREATE TABLE atproto_account_deactivations (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    delete_after TEXT,
    deactivated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

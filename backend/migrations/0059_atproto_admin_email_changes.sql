CREATE TABLE atproto_admin_email_changes (
    token_hash TEXT PRIMARY KEY,
    account_id TEXT NOT NULL UNIQUE REFERENCES forum_accounts(id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    actor_account_id TEXT NOT NULL,
    expires_at TEXT NOT NULL
);

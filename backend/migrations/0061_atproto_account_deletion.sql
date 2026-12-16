CREATE TABLE atproto_account_deletion_tokens (
    token_hash TEXT PRIMARY KEY,
    account_id TEXT NOT NULL UNIQUE REFERENCES forum_accounts(id) ON DELETE CASCADE,
    expires_at TEXT NOT NULL
);

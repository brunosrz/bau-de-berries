CREATE TABLE atproto_plc_challenges (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE CHECK(length(token_hash)=64),
    expires_at TEXT NOT NULL
);

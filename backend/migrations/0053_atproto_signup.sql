-- A pending PDS signup shares the existing site account and email verification.
CREATE TABLE atproto_signup_requests (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    handle TEXT NOT NULL UNIQUE,
    expires_at TEXT NOT NULL
);

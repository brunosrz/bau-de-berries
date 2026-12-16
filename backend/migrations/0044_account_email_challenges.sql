CREATE TABLE account_email_challenges (
  token_hash TEXT PRIMARY KEY CHECK(length(token_hash)=64),
  account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  purpose TEXT NOT NULL CHECK(purpose IN ('update','confirm')),
  email TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  UNIQUE(account_id,purpose)
);
CREATE INDEX account_email_challenges_expiry ON account_email_challenges(expires_at);

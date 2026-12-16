CREATE TABLE account_password_reset_tokens (
  token_hash TEXT PRIMARY KEY CHECK(length(token_hash)=64),
  account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  expires_at TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX account_password_reset_expiry ON account_password_reset_tokens(expires_at);
CREATE INDEX account_password_reset_account ON account_password_reset_tokens(account_id);

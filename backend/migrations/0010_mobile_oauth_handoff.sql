ALTER TABLE forum_oauth_states
    ADD COLUMN client_type TEXT NOT NULL DEFAULT 'web'
    CHECK (client_type IN ('web', 'mobile'));

ALTER TABLE forum_email_tokens
    ADD COLUMN client_type TEXT NOT NULL DEFAULT 'web'
    CHECK (client_type IN ('web', 'mobile'));

CREATE TABLE forum_mobile_auth_codes (
    code_hash TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TEXT NOT NULL
);

CREATE INDEX forum_mobile_auth_codes_expiration
    ON forum_mobile_auth_codes (expires_at);

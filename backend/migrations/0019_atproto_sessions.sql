ALTER TABLE forum_accounts ADD COLUMN atproto_did TEXT;

UPDATE forum_accounts
SET atproto_did = 'did:web:api.baudeberries.com:users:' || id
WHERE atproto_did IS NULL;

CREATE UNIQUE INDEX forum_accounts_atproto_did_unique
    ON forum_accounts (atproto_did);

CREATE TRIGGER forum_accounts_assign_atproto_did
AFTER INSERT ON forum_accounts
WHEN NEW.atproto_did IS NULL
BEGIN
    UPDATE forum_accounts
    SET atproto_did = 'did:web:api.baudeberries.com:users:' || NEW.id
    WHERE id = NEW.id;
END;

CREATE TABLE atproto_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    app_password_id TEXT REFERENCES atproto_app_passwords(id) ON DELETE CASCADE,
    refresh_token_hash TEXT NOT NULL UNIQUE CHECK (length(refresh_token_hash) = 64),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TEXT NOT NULL,
    revoked_at TEXT
);

CREATE INDEX atproto_sessions_account_active
    ON atproto_sessions (account_id, created_at DESC)
    WHERE revoked_at IS NULL;

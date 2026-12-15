CREATE TABLE atproto_app_passwords (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    password_hash TEXT NOT NULL UNIQUE CHECK (length(password_hash) = 64),
    privileged INTEGER NOT NULL DEFAULT 0 CHECK (privileged IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    revoked_at TEXT
);

CREATE UNIQUE INDEX atproto_app_passwords_active_name
    ON atproto_app_passwords (account_id, name)
    WHERE revoked_at IS NULL;

CREATE INDEX atproto_app_passwords_account_created
    ON atproto_app_passwords (account_id, created_at DESC, id);

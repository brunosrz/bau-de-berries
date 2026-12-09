CREATE TABLE IF NOT EXISTS forum_accounts (
    id TEXT PRIMARY KEY NOT NULL,
    provider TEXT NOT NULL CHECK (provider IN ('google', 'github', 'email', 'local')),
    provider_subject TEXT NOT NULL,
    email TEXT,
    password_hash TEXT,
    email_verified_at TEXT,
    display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 80),
    avatar_url TEXT CHECK (avatar_url IS NULL OR avatar_url LIKE 'https://%'),
    age_attested_at TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(provider, provider_subject)
);

CREATE UNIQUE INDEX IF NOT EXISTS forum_accounts_email_unique ON forum_accounts (email) WHERE email IS NOT NULL;

CREATE TABLE IF NOT EXISTS forum_email_tokens (
    token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64),
    email TEXT NOT NULL,
    display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 80),
    expires_at TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS forum_email_tokens_expiration ON forum_email_tokens (expires_at);

CREATE TABLE IF NOT EXISTS forum_sessions (
    token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64),
    csrf_token TEXT NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS forum_sessions_expiration ON forum_sessions (expires_at);

CREATE TABLE IF NOT EXISTS forum_oauth_states (
    state_hash TEXT PRIMARY KEY NOT NULL CHECK (length(state_hash) = 64),
    provider TEXT NOT NULL CHECK (provider IN ('google', 'github')),
    code_verifier TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS forum_oauth_states_expiration
    ON forum_oauth_states (expires_at);

ALTER TABLE forum_posts
    ADD COLUMN author_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL;

CREATE TABLE IF NOT EXISTS forum_comments (
    id TEXT PRIMARY KEY NOT NULL,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    author_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    body_markdown TEXT NOT NULL CHECK (length(body_markdown) BETWEEN 1 AND 5000),
    status TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('published', 'hidden', 'deleted')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS forum_comments_publication_order
    ON forum_comments (post_id, status, created_at, id);

CREATE TABLE IF NOT EXISTS forum_reports (
    id TEXT PRIMARY KEY NOT NULL,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    reporter_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    reason TEXT NOT NULL CHECK (length(reason) BETWEEN 5 AND 1000),
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'reviewing', 'resolved', 'dismissed')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS forum_reports_status_created_at ON forum_reports (status, created_at);

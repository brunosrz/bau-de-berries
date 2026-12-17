-- OAuth requests, authorization codes and rotating DPoP-bound sessions.
CREATE TABLE atproto_oauth_requests (
    request_hash TEXT PRIMARY KEY,
    client_id TEXT NOT NULL,
    redirect_uri TEXT NOT NULL,
    scope TEXT NOT NULL,
    state TEXT NOT NULL,
    challenge TEXT NOT NULL,
    dpop_jkt TEXT NOT NULL,
    login_hint TEXT,
    client_key_json TEXT,
    expires_at INTEGER NOT NULL,
    account_id TEXT REFERENCES forum_accounts(id) ON DELETE CASCADE,
    form_csrf_hash TEXT,
    code_hash TEXT UNIQUE,
    code_expires_at INTEGER,
    consumed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE atproto_oauth_challenges (
    challenge_hash TEXT PRIMARY KEY,
    expires_at INTEGER NOT NULL
);
CREATE TABLE atproto_oauth_proofs (
    proof_hash TEXT PRIMARY KEY,
    expires_at INTEGER NOT NULL
);
CREATE TABLE atproto_oauth_sessions (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    client_id TEXT NOT NULL,
    authorization_hash TEXT UNIQUE,
    dpop_jkt TEXT NOT NULL,
    client_key_json TEXT,
    scope TEXT NOT NULL,
    access_hash TEXT NOT NULL UNIQUE,
    access_expires_at INTEGER NOT NULL,
    refresh_hash TEXT NOT NULL UNIQUE,
    refresh_expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    revoked INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX atproto_oauth_requests_expiry ON atproto_oauth_requests(expires_at);
CREATE INDEX atproto_oauth_proofs_expiry ON atproto_oauth_proofs(expires_at);

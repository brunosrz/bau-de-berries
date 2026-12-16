CREATE TABLE atproto_discovery_state (
    relay TEXT PRIMARY KEY,
    cursor TEXT
);
CREATE TABLE atproto_discovery_queue (
    did TEXT PRIMARY KEY,
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL DEFAULT 0,
    lease_until INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX atproto_discovery_ready ON atproto_discovery_queue(next_attempt_at,lease_until);
CREATE TABLE atproto_relay_cursors (
    relay TEXT PRIMARY KEY,
    seq INTEGER NOT NULL
);

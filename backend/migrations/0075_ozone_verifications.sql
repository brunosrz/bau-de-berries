CREATE TABLE ozone_verifications (
    uri TEXT PRIMARY KEY,
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    handle TEXT NOT NULL,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL,
    revoked_at TEXT,
    revoked_by TEXT,
    revoke_reason TEXT
);
CREATE UNIQUE INDEX ozone_verifications_active ON ozone_verifications(issuer,subject) WHERE revoked_at IS NULL;
CREATE INDEX ozone_verifications_subject ON ozone_verifications(subject,revoked_at);

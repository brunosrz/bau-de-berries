-- Administrative credential changes never store passwords or password hashes in the audit log.
CREATE TABLE atproto_admin_audit (
    id TEXT PRIMARY KEY,
    actor_account_id TEXT NOT NULL,
    target_did TEXT NOT NULL,
    action TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX atproto_admin_audit_target ON atproto_admin_audit(target_did, created_at);

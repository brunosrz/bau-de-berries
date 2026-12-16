-- Signed public operations form a durable outbox. Private keys never enter D1.
CREATE TABLE atproto_plc_jobs (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    original_did TEXT NOT NULL,
    did TEXT NOT NULL UNIQUE,
    genesis_json TEXT NOT NULL CHECK(json_valid(genesis_json)),
    update_json TEXT NOT NULL CHECK(json_valid(update_json)),
    stage TEXT NOT NULL DEFAULT 'genesis' CHECK(stage IN ('genesis','update','complete')),
    lease_until INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL DEFAULT 0,
    attempts INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX atproto_plc_jobs_ready ON atproto_plc_jobs(stage,next_attempt_at,lease_until);
CREATE TRIGGER atproto_plc_no_repository_writes
BEFORE INSERT ON atproto_repo_events
WHEN EXISTS(SELECT 1 FROM atproto_plc_jobs WHERE account_id=NEW.account_id AND stage<>'complete')
BEGIN
    SELECT RAISE(ABORT,'atproto_identity_provisioning');
END;
CREATE TRIGGER atproto_plc_no_handle_change
BEFORE UPDATE OF handle ON forum_accounts
WHEN NEW.handle<>OLD.handle AND EXISTS(
    SELECT 1 FROM atproto_plc_jobs WHERE account_id=OLD.id AND stage<>'complete'
)
BEGIN
    SELECT RAISE(ABORT,'atproto_identity_provisioning');
END;

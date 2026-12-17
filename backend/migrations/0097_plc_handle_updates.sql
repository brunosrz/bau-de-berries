-- Reserve handles while a signed PLC operation is being published.
CREATE TABLE atproto_handle_updates (
 account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
 did TEXT NOT NULL,
 handle TEXT NOT NULL UNIQUE,
 operation_json TEXT CHECK(operation_json IS NULL OR json_valid(operation_json)),
 actor_account_id TEXT,
 attempts INTEGER NOT NULL DEFAULT 0,
 next_attempt_at INTEGER NOT NULL DEFAULT 0,
 lease_until INTEGER NOT NULL DEFAULT 0
);
CREATE TRIGGER reserved_pending_handle_insert BEFORE INSERT ON forum_accounts
WHEN NEW.handle IS NOT NULL AND EXISTS(
 SELECT 1 FROM atproto_handle_updates WHERE handle=NEW.handle AND account_id<>NEW.id
) BEGIN SELECT RAISE(ABORT,'handle reserved'); END;
CREATE TRIGGER reserved_pending_handle_update BEFORE UPDATE OF handle ON forum_accounts
WHEN NEW.handle IS NOT NULL AND EXISTS(
 SELECT 1 FROM atproto_handle_updates WHERE handle=NEW.handle AND account_id<>NEW.id
) BEGIN SELECT RAISE(ABORT,'handle reserved'); END;

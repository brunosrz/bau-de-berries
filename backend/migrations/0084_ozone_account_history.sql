-- Identity history contains only the fields exposed to authorized hosting moderators.
CREATE TABLE atproto_account_history (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 event TEXT NOT NULL,
 details TEXT NOT NULL CHECK(json_valid(details)),
 actor_did TEXT NOT NULL,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX atproto_account_history_account ON atproto_account_history(account_id,id DESC);
INSERT INTO atproto_account_history(account_id,event,details,actor_did,created_at)
 SELECT id,'accountCreated',json_object('email',email,'handle',handle),atproto_did,
 strftime('%Y-%m-%dT%H:%M:%fZ',created_at) FROM forum_accounts WHERE atproto_did IS NOT NULL;
CREATE TRIGGER account_history_created AFTER INSERT ON forum_accounts
 WHEN NEW.atproto_did IS NOT NULL BEGIN
 INSERT INTO atproto_account_history(account_id,event,details,actor_did,created_at)
 VALUES(NEW.id,'accountCreated',json_object('email',NEW.email,'handle',NEW.handle),NEW.atproto_did,
 strftime('%Y-%m-%dT%H:%M:%fZ',NEW.created_at)); END;
CREATE TRIGGER account_history_identity AFTER UPDATE OF atproto_did ON forum_accounts
 WHEN OLD.atproto_did IS NULL AND NEW.atproto_did IS NOT NULL BEGIN
 INSERT INTO atproto_account_history(account_id,event,details,actor_did,created_at)
 VALUES(NEW.id,'accountCreated',json_object('email',NEW.email,'handle',NEW.handle),NEW.atproto_did,
 strftime('%Y-%m-%dT%H:%M:%fZ',NEW.created_at)); END;
CREATE TRIGGER account_history_email AFTER UPDATE OF email ON forum_accounts
 WHEN OLD.email IS NOT NEW.email AND NEW.email IS NOT NULL AND NEW.atproto_did IS NOT NULL BEGIN
 INSERT INTO atproto_account_history(account_id,event,details,actor_did)
 VALUES(NEW.id,'emailUpdated',json_object('email',NEW.email),NEW.atproto_did); END;
CREATE TRIGGER account_history_confirm AFTER UPDATE OF email_verified_at ON forum_accounts
 WHEN OLD.email_verified_at IS NOT NEW.email_verified_at AND NEW.email_verified_at IS NOT NULL
 AND NEW.email IS NOT NULL AND NEW.atproto_did IS NOT NULL BEGIN
 INSERT INTO atproto_account_history(account_id,event,details,actor_did)
 VALUES(NEW.id,'emailConfirmed',json_object('email',NEW.email),NEW.atproto_did); END;
CREATE TRIGGER account_history_password AFTER UPDATE OF password_hash ON forum_accounts
 WHEN OLD.password_hash IS NOT NEW.password_hash AND OLD.password_hash IS NOT NULL AND NEW.atproto_did IS NOT NULL BEGIN
 INSERT INTO atproto_account_history(account_id,event,details,actor_did)
 VALUES(NEW.id,'passwordUpdated','{}',NEW.atproto_did); END;
CREATE TRIGGER account_history_handle AFTER UPDATE OF handle ON forum_accounts
 WHEN OLD.handle IS NOT NEW.handle AND NEW.handle IS NOT NULL AND NEW.atproto_did IS NOT NULL BEGIN
 INSERT INTO atproto_account_history(account_id,event,details,actor_did)
 VALUES(NEW.id,'handleUpdated',json_object('handle',NEW.handle || '.social.baudeberries.com'),NEW.atproto_did); END;

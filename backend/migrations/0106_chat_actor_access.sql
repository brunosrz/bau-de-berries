CREATE TABLE atproto_chat_actor_access (
  account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
  allowed INTEGER NOT NULL CHECK (allowed IN (0,1)),
  updated_by TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
  reference TEXT,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE atproto_chat_actor_access_audit (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  allowed INTEGER NOT NULL CHECK (allowed IN (0,1)),
  updated_by TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
  reference TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TRIGGER atproto_chat_actor_access_insert AFTER INSERT ON atproto_chat_actor_access
BEGIN
  INSERT INTO atproto_chat_actor_access_audit(account_id,allowed,updated_by,reference)
  VALUES (NEW.account_id,NEW.allowed,NEW.updated_by,NEW.reference);
END;
CREATE TRIGGER atproto_chat_actor_access_update AFTER UPDATE ON atproto_chat_actor_access
WHEN OLD.allowed<>NEW.allowed OR OLD.reference IS NOT NEW.reference
BEGIN
  INSERT INTO atproto_chat_actor_access_audit(account_id,allowed,updated_by,reference)
  VALUES (NEW.account_id,NEW.allowed,NEW.updated_by,NEW.reference);
END;

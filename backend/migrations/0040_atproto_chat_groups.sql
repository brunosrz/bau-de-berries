CREATE TABLE atproto_chat_groups (
  convo_id TEXT PRIMARY KEY REFERENCES atproto_chat_convos(id) ON DELETE CASCADE,
  owner_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  requests_read_at TEXT
);
CREATE TABLE atproto_chat_join_links (
  convo_id TEXT PRIMARY KEY REFERENCES atproto_chat_groups(convo_id) ON DELETE CASCADE,
  code TEXT NOT NULL UNIQUE,
  join_rule TEXT NOT NULL CHECK(join_rule IN ('anyone','followedByOwner')),
  require_approval INTEGER NOT NULL CHECK(require_approval IN (0,1)),
  enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE atproto_chat_join_requests (
  convo_id TEXT NOT NULL REFERENCES atproto_chat_groups(convo_id) ON DELETE CASCADE,
  account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  requested_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY(convo_id,account_id)
);
CREATE TRIGGER atproto_chat_group_member_limit_insert
BEFORE INSERT ON atproto_chat_members
WHEN NEW.status <> 'left'
 AND EXISTS (SELECT 1 FROM atproto_chat_groups WHERE convo_id=NEW.convo_id)
 AND NOT EXISTS (SELECT 1 FROM atproto_chat_members WHERE convo_id=NEW.convo_id AND account_id=NEW.account_id AND status <> 'left')
 AND (SELECT COUNT(*) FROM atproto_chat_members WHERE convo_id=NEW.convo_id AND status <> 'left') >= 100
BEGIN
  SELECT RAISE(ABORT,'group_full');
END;
CREATE TRIGGER atproto_chat_group_member_limit_update
BEFORE UPDATE OF status ON atproto_chat_members
WHEN OLD.status='left' AND NEW.status<>'left'
 AND EXISTS (SELECT 1 FROM atproto_chat_groups WHERE convo_id=NEW.convo_id)
 AND (SELECT COUNT(*) FROM atproto_chat_members WHERE convo_id=NEW.convo_id AND status <> 'left') >= 100
BEGIN
  SELECT RAISE(ABORT,'group_full');
END;
CREATE TRIGGER atproto_chat_group_owner_left
AFTER UPDATE OF status ON atproto_chat_members
WHEN NEW.status='left' AND OLD.status<>'left'
BEGIN
  UPDATE atproto_chat_convos SET locked=1 WHERE id=NEW.convo_id
    AND EXISTS (SELECT 1 FROM atproto_chat_groups WHERE convo_id=NEW.convo_id AND owner_id=NEW.account_id);
END;
CREATE TRIGGER atproto_chat_group_send_accepted
BEFORE INSERT ON atproto_chat_messages
WHEN EXISTS (SELECT 1 FROM atproto_chat_groups WHERE convo_id=NEW.convo_id)
 AND NOT EXISTS (SELECT 1 FROM atproto_chat_members WHERE convo_id=NEW.convo_id AND account_id=NEW.sender_id AND status='accepted')
BEGIN
  SELECT RAISE(ABORT,'group membership not accepted');
END;

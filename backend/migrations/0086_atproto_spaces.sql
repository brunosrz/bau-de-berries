-- Space policy state belongs to the existing account authority.
CREATE TABLE atproto_spaces (
 uri TEXT PRIMARY KEY NOT NULL,
 authority_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 space_type TEXT NOT NULL,
 skey TEXT NOT NULL,
 policy_json TEXT NOT NULL CHECK(json_valid(policy_json)),
 policy_type TEXT NOT NULL CHECK(policy_type IN ('personal','members','managed')),
 revision TEXT NOT NULL,
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 UNIQUE(authority_id,space_type,skey)
);
CREATE INDEX atproto_spaces_authority ON atproto_spaces(authority_id,uri);
CREATE TABLE atproto_space_members (
 space_uri TEXT NOT NULL REFERENCES atproto_spaces(uri) ON DELETE CASCADE,
 did TEXT NOT NULL,
 can_read INTEGER NOT NULL CHECK(can_read IN (0,1)),
 can_write INTEGER NOT NULL CHECK(can_write IN (0,1)),
 PRIMARY KEY(space_uri,did)
);
CREATE INDEX atproto_space_members_did ON atproto_space_members(did,space_uri);
CREATE TRIGGER atproto_space_policy_changed AFTER UPDATE OF policy_type ON atproto_spaces
 WHEN OLD.policy_type<>NEW.policy_type BEGIN
 DELETE FROM atproto_space_members WHERE space_uri=NEW.uri;
 END;

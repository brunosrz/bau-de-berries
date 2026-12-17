CREATE TABLE atproto_video_uploads (
 id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 did TEXT NOT NULL, size INTEGER NOT NULL CHECK(size>0), part_size INTEGER NOT NULL,
 part_count INTEGER NOT NULL, state TEXT NOT NULL CHECK(state IN ('created','finishing','completed','failed','aborted','expired')),
 expires_at TEXT NOT NULL, finish_started_at INTEGER, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX atproto_video_upload_account ON atproto_video_uploads(account_id,state,created_at);
CREATE TABLE atproto_video_parts (
 upload_id TEXT NOT NULL REFERENCES atproto_video_uploads(id) ON DELETE CASCADE,
 part_number INTEGER NOT NULL, object_key TEXT NOT NULL, size INTEGER NOT NULL,
 PRIMARY KEY(upload_id,part_number)
);
CREATE TABLE atproto_video_garbage (object_key TEXT PRIMARY KEY, delete_after TEXT NOT NULL DEFAULT (datetime('now','+1 hour')));
CREATE TRIGGER atproto_video_part_replace AFTER UPDATE OF object_key ON atproto_video_parts
WHEN OLD.object_key<>NEW.object_key BEGIN
 INSERT OR IGNORE INTO atproto_video_garbage(object_key) VALUES(OLD.object_key);
END;
CREATE TRIGGER atproto_video_part_delete AFTER DELETE ON atproto_video_parts BEGIN
 INSERT OR IGNORE INTO atproto_video_garbage(object_key) VALUES(OLD.object_key);
END;

CREATE TABLE atproto_space_notify (
 space_uri TEXT NOT NULL REFERENCES atproto_spaces(uri) ON DELETE CASCADE,
 endpoint TEXT NOT NULL,
 token TEXT NOT NULL,
 expires_at INTEGER NOT NULL,
 PRIMARY KEY(space_uri,endpoint,token)
);
CREATE TABLE atproto_space_notify_queue (
 space_uri TEXT NOT NULL REFERENCES atproto_spaces(uri) ON DELETE CASCADE,
 endpoint TEXT NOT NULL,
 token TEXT NOT NULL,
 repo_did TEXT NOT NULL,
 space_rev TEXT NOT NULL,
 attempts INTEGER NOT NULL DEFAULT 0,
 next_attempt INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(space_uri,endpoint,token,repo_did),
 FOREIGN KEY(space_uri,endpoint,token) REFERENCES atproto_space_notify(space_uri,endpoint,token) ON DELETE CASCADE
);
CREATE TRIGGER atproto_space_notify_writer_insert AFTER INSERT ON atproto_space_writers BEGIN
 INSERT INTO atproto_space_notify_queue(space_uri,endpoint,token,repo_did,space_rev)
 SELECT NEW.space_uri,endpoint,token,NEW.repo_did,NEW.space_rev FROM atproto_space_notify
 WHERE space_uri=NEW.space_uri
 ON CONFLICT(space_uri,endpoint,token,repo_did) DO UPDATE SET space_rev=excluded.space_rev,attempts=0,next_attempt=0;
END;
CREATE TRIGGER atproto_space_notify_writer_update AFTER UPDATE OF space_rev,removed ON atproto_space_writers
WHEN NEW.space_rev<>OLD.space_rev OR NEW.removed<>OLD.removed BEGIN
 INSERT INTO atproto_space_notify_queue(space_uri,endpoint,token,repo_did,space_rev)
 SELECT NEW.space_uri,endpoint,token,NEW.repo_did,NEW.space_rev FROM atproto_space_notify
 WHERE space_uri=NEW.space_uri
 ON CONFLICT(space_uri,endpoint,token,repo_did) DO UPDATE SET space_rev=excluded.space_rev,attempts=0,next_attempt=0;
END;

-- The writer set tracks the latest change per repository, including removals.
CREATE TABLE atproto_space_writers (
 space_uri TEXT NOT NULL REFERENCES atproto_spaces(uri) ON DELETE CASCADE,
 repo_did TEXT NOT NULL,
 repo_rev TEXT NOT NULL,
 space_rev TEXT NOT NULL,
 removed INTEGER NOT NULL DEFAULT 0 CHECK(removed IN (0,1)),
 PRIMARY KEY(space_uri,repo_did)
);
CREATE INDEX atproto_space_writers_revision ON atproto_space_writers(space_uri,space_rev,repo_did);
INSERT INTO atproto_space_writers(space_uri,repo_did,repo_rev,space_rev)
 SELECT space_uri,repo_did,MAX(revision),MAX(revision) FROM atproto_space_record_ops GROUP BY space_uri,repo_did;
CREATE TRIGGER atproto_space_writer_on_record_op AFTER INSERT ON atproto_space_record_ops BEGIN
 INSERT INTO atproto_space_writers(space_uri,repo_did,repo_rev,space_rev,removed)
 VALUES(NEW.space_uri,NEW.repo_did,NEW.revision,NEW.revision,0)
 ON CONFLICT(space_uri,repo_did) DO UPDATE SET repo_rev=excluded.repo_rev,space_rev=excluded.space_rev,removed=0
 WHERE excluded.space_rev>=atproto_space_writers.space_rev;
END;

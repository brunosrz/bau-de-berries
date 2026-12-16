ALTER TABLE atproto_space_writers ADD COLUMN remote_data TEXT;
DROP TRIGGER atproto_space_writer_on_record_op;
CREATE TRIGGER atproto_space_writer_on_record_op AFTER INSERT ON atproto_space_record_ops BEGIN
 INSERT INTO atproto_space_writers(space_uri,repo_did,repo_rev,space_rev,removed,remote_data)
 VALUES(NEW.space_uri,NEW.repo_did,NEW.revision,NEW.revision,0,NULL)
 ON CONFLICT(space_uri,repo_did) DO UPDATE SET repo_rev=excluded.repo_rev,space_rev=excluded.space_rev,removed=0,remote_data=NULL
 WHERE excluded.space_rev>=atproto_space_writers.space_rev;
END;

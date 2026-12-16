CREATE TABLE atproto_space_records (
 space_uri TEXT NOT NULL REFERENCES atproto_spaces(uri) ON DELETE CASCADE,
 repo_did TEXT NOT NULL,
 collection TEXT NOT NULL,
 rkey TEXT NOT NULL,
 cid TEXT NOT NULL,
 value_json TEXT NOT NULL CHECK(json_valid(value_json)),
 revision TEXT NOT NULL,
 PRIMARY KEY(space_uri,repo_did,collection,rkey)
);
CREATE TABLE atproto_space_record_ops (
 space_uri TEXT NOT NULL REFERENCES atproto_spaces(uri) ON DELETE CASCADE,
 repo_did TEXT NOT NULL,
 revision TEXT NOT NULL,
 collection TEXT NOT NULL,
 rkey TEXT NOT NULL,
 cid TEXT,
 prev TEXT,
 PRIMARY KEY(space_uri,repo_did,revision,collection,rkey)
);

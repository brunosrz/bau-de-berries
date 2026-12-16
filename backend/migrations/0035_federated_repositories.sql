CREATE TABLE atproto_federated_repos (
    did TEXT PRIMARY KEY,
    pds TEXT NOT NULL,
    rev TEXT NOT NULL,
    commit_cid TEXT NOT NULL,
    indexed_at TEXT NOT NULL
);
CREATE TABLE atproto_federated_records (
    did TEXT NOT NULL REFERENCES atproto_federated_repos(did) ON DELETE CASCADE,
    collection TEXT NOT NULL,
    rkey TEXT NOT NULL,
    cid TEXT NOT NULL,
    value_json TEXT NOT NULL CHECK(json_valid(value_json)),
    PRIMARY KEY(did,collection,rkey)
);
CREATE INDEX atproto_federated_collection ON atproto_federated_records(collection,did,rkey);
CREATE TRIGGER atproto_federated_revision_guard
BEFORE UPDATE OF rev, commit_cid ON atproto_federated_repos
WHEN NEW.rev < OLD.rev OR (NEW.rev = OLD.rev AND NEW.commit_cid <> OLD.commit_cid)
BEGIN
    SELECT RAISE(ABORT, 'federated revision conflict');
END;

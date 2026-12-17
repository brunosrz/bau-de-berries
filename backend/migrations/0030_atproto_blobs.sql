CREATE TABLE atproto_blobs (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    cid TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size INTEGER NOT NULL,
    object_key TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (account_id, cid)
);
CREATE TABLE atproto_record_blobs (
    account_id TEXT NOT NULL,
    collection TEXT NOT NULL,
    rkey TEXT NOT NULL,
    cid TEXT NOT NULL,
    rev TEXT NOT NULL,
    PRIMARY KEY (account_id, collection, rkey, cid),
    FOREIGN KEY (account_id, collection, rkey) REFERENCES atproto_repo_records(account_id, collection, rkey) ON DELETE CASCADE,
    FOREIGN KEY (account_id, cid) REFERENCES atproto_blobs(account_id, cid) ON DELETE CASCADE
);
CREATE INDEX atproto_record_blobs_cid ON atproto_record_blobs(account_id, cid, rev);

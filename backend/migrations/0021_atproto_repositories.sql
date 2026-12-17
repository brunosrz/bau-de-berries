-- AT Protocol record storage for collections without a native Baú representation.
-- Repository heads and their signed history are advanced atomically by the writer.
CREATE TABLE atproto_repo_heads (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    rev TEXT NOT NULL DEFAULT '',
    commit_cid TEXT NOT NULL DEFAULT '',
    commit_bytes TEXT NOT NULL DEFAULT ''
);

CREATE TABLE atproto_repo_records (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    collection TEXT NOT NULL,
    rkey TEXT NOT NULL,
    cid TEXT NOT NULL,
    value_json TEXT NOT NULL,
    PRIMARY KEY (account_id, collection, rkey)
);

CREATE TABLE atproto_repo_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    previous_rev TEXT NOT NULL,
    rev TEXT NOT NULL,
    commit_cid TEXT NOT NULL,
    commit_bytes TEXT NOT NULL,
    operations_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (account_id, rev)
);

-- D1 batches are transactions. Reject a stale writer before any records change.
CREATE TRIGGER atproto_repo_events_check_head
BEFORE INSERT ON atproto_repo_events
WHEN NOT EXISTS (
    SELECT 1 FROM atproto_repo_heads
    WHERE account_id = NEW.account_id AND rev = NEW.previous_rev
)
BEGIN
    SELECT RAISE(ABORT, 'atproto_repo_conflict');
END;

CREATE TRIGGER atproto_repo_events_advance_head
AFTER INSERT ON atproto_repo_events
BEGIN
    UPDATE atproto_repo_heads
    SET rev = NEW.rev, commit_cid = NEW.commit_cid, commit_bytes = NEW.commit_bytes
    WHERE account_id = NEW.account_id;
END;

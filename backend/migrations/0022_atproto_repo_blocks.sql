-- Immutable blocks support incremental sync and historical commit replay.
CREATE TABLE atproto_repo_blocks (
    cid TEXT PRIMARY KEY NOT NULL,
    bytes_base64 TEXT NOT NULL
);

CREATE TABLE atproto_repo_event_blocks (
    event_seq INTEGER NOT NULL REFERENCES atproto_repo_events(seq) ON DELETE CASCADE,
    cid TEXT NOT NULL REFERENCES atproto_repo_blocks(cid),
    PRIMARY KEY (event_seq, cid)
);

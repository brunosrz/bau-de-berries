-- Private bookmarks of verified remote posts. Local bookmarks remain in the shared social store.
CREATE TABLE atproto_federated_bookmarks (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    uri TEXT NOT NULL,
    cid TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (account_id, uri)
);
CREATE INDEX atproto_federated_bookmarks_page ON atproto_federated_bookmarks(account_id, created_at DESC, uri DESC);

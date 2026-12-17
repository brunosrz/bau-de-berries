CREATE TABLE atproto_native_blocks (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    target_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    rkey TEXT NOT NULL,
    PRIMARY KEY (account_id, target_id),
    UNIQUE (account_id, rkey)
);

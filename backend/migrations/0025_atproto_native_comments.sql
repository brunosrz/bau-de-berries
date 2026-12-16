CREATE TABLE atproto_native_comments (
    comment_id TEXT PRIMARY KEY REFERENCES forum_comments(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    rkey TEXT NOT NULL,
    UNIQUE (account_id, rkey)
);

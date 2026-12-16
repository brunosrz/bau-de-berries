CREATE TABLE atproto_native_engagement (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('like', 'repost')),
    rkey TEXT NOT NULL,
    PRIMARY KEY (account_id, post_id, kind),
    UNIQUE (account_id, kind, rkey)
);

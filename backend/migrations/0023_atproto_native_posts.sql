-- Stable mapping between Baú publications and their signed protocol records.
CREATE TABLE atproto_native_posts (
    post_id TEXT PRIMARY KEY REFERENCES forum_posts(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    rkey TEXT NOT NULL,
    UNIQUE (account_id, rkey)
);

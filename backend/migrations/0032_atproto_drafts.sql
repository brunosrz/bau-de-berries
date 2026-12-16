CREATE TABLE atproto_drafts (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    draft_json TEXT NOT NULL CHECK (json_valid(draft_json)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (account_id, id)
);

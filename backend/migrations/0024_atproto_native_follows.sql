CREATE TABLE atproto_native_follows (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    target_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    rkey TEXT NOT NULL,
    PRIMARY KEY (account_id, target_id),
    UNIQUE (account_id, rkey)
);

CREATE TRIGGER atproto_native_follows_check_block
BEFORE INSERT ON atproto_native_follows
WHEN EXISTS (SELECT 1 FROM forum_blocks WHERE
    (actor_account_id = NEW.account_id AND target_account_id = NEW.target_id) OR
    (actor_account_id = NEW.target_id AND target_account_id = NEW.account_id))
BEGIN
    SELECT RAISE(ABORT, 'relationship_blocked');
END;

CREATE TABLE atproto_thread_mutes (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    PRIMARY KEY(account_id, post_id)
);
CREATE VIEW atproto_visible_notifications AS
SELECT n.* FROM forum_notifications n
WHERE NOT EXISTS (
    SELECT 1 FROM atproto_thread_mutes m
    WHERE m.account_id=n.recipient_account_id
      AND m.post_id=COALESCE(n.post_id,(SELECT c.post_id FROM forum_comments c WHERE c.id=n.comment_id))
);

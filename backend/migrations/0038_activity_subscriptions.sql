CREATE TABLE atproto_activity_subscriptions (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    posts INTEGER NOT NULL CHECK(posts IN (0,1)),
    replies INTEGER NOT NULL CHECK(replies IN (0,1)),
    PRIMARY KEY(account_id, subject_id),
    CHECK(account_id <> subject_id)
);
CREATE TABLE atproto_activity_notifications (
    id TEXT PRIMARY KEY,
    recipient_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    actor_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    kind TEXT NOT NULL DEFAULT 'subscribed-post',
    post_id TEXT REFERENCES forum_posts(id) ON DELETE CASCADE,
    comment_id TEXT REFERENCES forum_comments(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    read_at TEXT
);
CREATE INDEX activity_notification_recipient ON atproto_activity_notifications(recipient_account_id,created_at DESC);
CREATE TRIGGER activity_post_insert AFTER INSERT ON forum_posts
WHEN NEW.status='published' AND NEW.author_account_id IS NOT NULL
BEGIN
    INSERT INTO atproto_activity_notifications(id,recipient_account_id,actor_account_id,post_id)
    SELECT lower(hex(randomblob(16))), s.account_id, NEW.author_account_id, NEW.id
    FROM atproto_activity_subscriptions s
    JOIN forum_follows f ON f.follower_account_id=s.account_id AND f.followed_account_id=s.subject_id
    WHERE s.subject_id=NEW.author_account_id AND s.posts=1
    AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE
      (b.actor_account_id=s.account_id AND b.target_account_id=s.subject_id) OR
      (b.actor_account_id=s.subject_id AND b.target_account_id=s.account_id));
END;
CREATE TRIGGER activity_reply_insert AFTER INSERT ON forum_comments
WHEN NEW.status='published' AND NEW.author_account_id IS NOT NULL
BEGIN
    INSERT INTO atproto_activity_notifications(id,recipient_account_id,actor_account_id,comment_id)
    SELECT lower(hex(randomblob(16))), s.account_id, NEW.author_account_id, NEW.id
    FROM atproto_activity_subscriptions s
    JOIN forum_follows f ON f.follower_account_id=s.account_id AND f.followed_account_id=s.subject_id
    WHERE s.subject_id=NEW.author_account_id AND s.replies=1
    AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE
      (b.actor_account_id=s.account_id AND b.target_account_id=s.subject_id) OR
      (b.actor_account_id=s.subject_id AND b.target_account_id=s.account_id));
END;
DROP VIEW atproto_visible_notifications;
CREATE VIEW atproto_visible_notifications AS
SELECT n.* FROM (
    SELECT * FROM forum_notifications
    UNION ALL
    SELECT * FROM atproto_activity_notifications
) n
WHERE NOT EXISTS (
    SELECT 1 FROM atproto_thread_mutes m
    WHERE m.account_id=n.recipient_account_id
      AND m.post_id=COALESCE(n.post_id,(SELECT c.post_id FROM forum_comments c WHERE c.id=n.comment_id))
);

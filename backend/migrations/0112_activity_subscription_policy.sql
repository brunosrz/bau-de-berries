-- Respeita a declaração atual do autor em cada entrega de atividade.
DROP TRIGGER activity_post_insert;
DROP TRIGGER activity_reply_insert;
CREATE TRIGGER activity_post_insert AFTER INSERT ON forum_posts
WHEN NEW.status='published' AND NEW.author_account_id IS NOT NULL
BEGIN
    INSERT INTO atproto_activity_notifications(id,recipient_account_id,actor_account_id,post_id)
    SELECT lower(hex(randomblob(16))), s.account_id, NEW.author_account_id, NEW.id
    FROM atproto_activity_subscriptions s
    JOIN forum_follows f ON f.follower_account_id=s.account_id AND f.followed_account_id=s.subject_id
    WHERE s.subject_id=NEW.author_account_id AND s.posts=1
    AND NOT EXISTS (
      SELECT 1 FROM atproto_visible_repo_records d
      WHERE d.account_id=s.subject_id AND d.collection='app.bsky.notification.declaration' AND d.rkey='self'
      AND (json_extract(d.value_json,'$.allowSubscriptions')='none'
        OR (json_extract(d.value_json,'$.allowSubscriptions')='mutuals'
          AND NOT EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=s.subject_id AND f.followed_account_id=s.account_id)))
    )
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
    AND NOT EXISTS (
      SELECT 1 FROM atproto_visible_repo_records d
      WHERE d.account_id=s.subject_id AND d.collection='app.bsky.notification.declaration' AND d.rkey='self'
      AND (json_extract(d.value_json,'$.allowSubscriptions')='none'
        OR (json_extract(d.value_json,'$.allowSubscriptions')='mutuals'
          AND NOT EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=s.subject_id AND f.followed_account_id=s.account_id)))
    )
    AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE
      (b.actor_account_id=s.account_id AND b.target_account_id=s.subject_id) OR
      (b.actor_account_id=s.subject_id AND b.target_account_id=s.account_id));
END;

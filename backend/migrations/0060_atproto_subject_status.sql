-- Moderation state is separate from signed repository data.
CREATE TABLE atproto_subject_status (
    subject_key TEXT PRIMARY KEY,
    subject_json TEXT NOT NULL,
    takedown INTEGER NOT NULL DEFAULT 0 CHECK (takedown IN (0,1)),
    takedown_ref TEXT,
    deactivated INTEGER NOT NULL DEFAULT 0 CHECK (deactivated IN (0,1)),
    deactivated_ref TEXT,
    updated_by TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE VIEW atproto_visible_repo_records AS
SELECT r.* FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE NOT EXISTS (
  SELECT 1 FROM atproto_subject_status s
  WHERE s.takedown=1 AND (
    s.subject_key='at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey
    OR s.subject_key=a.atproto_did
    OR EXISTS (SELECT 1 FROM atproto_record_blobs b WHERE b.account_id=r.account_id
      AND b.collection=r.collection AND b.rkey=r.rkey
      AND s.subject_key=a.atproto_did || '#' || b.cid)
  )
);
-- Track only visibility changes made by protocol moderation so reversal
-- cannot resurrect content independently hidden or deleted by site moderation.
CREATE TABLE atproto_moderation_visibility (
    subject_key TEXT NOT NULL,
    resource_kind TEXT NOT NULL CHECK(resource_kind IN ('post','comment','account')),
    resource_id TEXT NOT NULL,
    previous_status TEXT NOT NULL,
    PRIMARY KEY(subject_key,resource_kind,resource_id)
);
CREATE VIEW atproto_hidden_native_targets AS
SELECT 'post' AS kind,n.post_id AS id FROM atproto_native_posts n
JOIN atproto_repo_records r ON r.account_id=n.account_id AND r.collection='app.bsky.feed.post' AND r.rkey=n.rkey
WHERE NOT EXISTS(SELECT 1 FROM atproto_visible_repo_records v WHERE v.account_id=r.account_id AND v.collection=r.collection AND v.rkey=r.rkey)
UNION ALL
SELECT 'comment',n.comment_id FROM atproto_native_comments n
JOIN atproto_repo_records r ON r.account_id=n.account_id AND r.collection='app.bsky.feed.post' AND r.rkey=n.rkey
WHERE NOT EXISTS(SELECT 1 FROM atproto_visible_repo_records v WHERE v.account_id=r.account_id AND v.collection=r.collection AND v.rkey=r.rkey);
-- A subject may be hidden by several independent moderation decisions.
CREATE TRIGGER atproto_status_visibility_update AFTER UPDATE ON atproto_subject_status BEGIN
  INSERT OR IGNORE INTO atproto_moderation_visibility
  SELECT 'native-visibility','post',p.id,p.status FROM forum_posts p JOIN atproto_hidden_native_targets t ON t.kind='post' AND t.id=p.id WHERE p.status='published';
  INSERT OR IGNORE INTO atproto_moderation_visibility
  SELECT 'native-visibility','comment',c.id,c.status FROM forum_comments c JOIN atproto_hidden_native_targets t ON t.kind='comment' AND t.id=c.id WHERE c.status='published';
  UPDATE forum_posts SET status='hidden' WHERE status='published' AND id IN (SELECT id FROM atproto_hidden_native_targets WHERE kind='post');
  UPDATE forum_comments SET status='hidden' WHERE status='published' AND id IN (SELECT id FROM atproto_hidden_native_targets WHERE kind='comment');
  UPDATE forum_posts SET status='published' WHERE status='hidden' AND id IN (SELECT resource_id FROM atproto_moderation_visibility WHERE subject_key='native-visibility' AND resource_kind='post') AND id NOT IN (SELECT id FROM atproto_hidden_native_targets WHERE kind='post');
  UPDATE forum_comments SET status='published' WHERE status='hidden' AND id IN (SELECT resource_id FROM atproto_moderation_visibility WHERE subject_key='native-visibility' AND resource_kind='comment') AND id NOT IN (SELECT id FROM atproto_hidden_native_targets WHERE kind='comment');
  DELETE FROM atproto_moderation_visibility WHERE subject_key='native-visibility' AND NOT EXISTS(SELECT 1 FROM atproto_hidden_native_targets t WHERE t.kind=resource_kind AND t.id=resource_id);
END;
CREATE TRIGGER atproto_status_visibility_insert AFTER INSERT ON atproto_subject_status BEGIN
  UPDATE atproto_subject_status SET updated_at=updated_at WHERE subject_key=NEW.subject_key;
END;

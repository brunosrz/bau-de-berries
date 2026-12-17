-- Curated references only; profiles and feeds remain in the shared repositories.
CREATE TABLE atproto_tagged_suggestions (
  tag TEXT NOT NULL,
  subject_type TEXT NOT NULL CHECK(subject_type IN ('actor','feed')),
  subject TEXT NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY(tag,subject_type,subject)
);
CREATE VIEW atproto_public_feed_generators AS
SELECT 'at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey AS uri
FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE r.collection='app.bsky.feed.generator' AND a.status='active'
UNION ALL
SELECT 'at://' || r.did || '/' || r.collection || '/' || r.rkey AS uri
FROM atproto_federated_records r
WHERE r.collection='app.bsky.feed.generator'
AND NOT EXISTS(SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did)
AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE s.takedown=1
  AND (s.subject_key=r.did OR s.subject_key='at://' || r.did || '/' || r.collection || '/' || r.rkey));

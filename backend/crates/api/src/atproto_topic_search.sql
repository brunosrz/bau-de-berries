WITH posts AS (
 SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || r.rkey AS uri,
        r.value_json AS value_json, p.published_at AS indexed_at
 FROM atproto_visible_repo_records r
 JOIN atproto_native_posts n ON n.account_id=r.account_id AND n.rkey=r.rkey
 JOIN forum_posts p ON p.id=n.post_id
 JOIN forum_accounts a ON a.id=r.account_id
 WHERE r.collection='app.bsky.feed.post' AND p.status='published' AND a.status='active'
 AND (?1='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b
   WHERE (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.target_account_id=?1 AND b.actor_account_id=a.id)))
 AND (?1='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?1 AND m.target_account_id=a.id))
 UNION ALL
 SELECT 'at://' || r.did || '/app.bsky.feed.post/' || r.rkey, r.value_json, p.indexed_at
 FROM atproto_federated_records r JOIN atproto_federated_repos p ON p.did=r.did
 WHERE r.collection='app.bsky.feed.post'
 AND NOT EXISTS(SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did)
 AND NOT EXISTS(SELECT 1 FROM atproto_subject_status s WHERE s.takedown=1 AND
   (s.subject_key=r.did OR s.subject_key='at://' || r.did || '/' || r.collection || '/' || r.rkey))
 AND (?1='' OR NOT EXISTS(SELECT 1 FROM atproto_public_blocks b JOIN forum_accounts a ON a.id=?1
   WHERE (b.actor_did=a.atproto_did AND b.target_did=r.did) OR (b.target_did=a.atproto_did AND b.actor_did=r.did)))
), tags AS (
 SELECT p.uri,lower(trim(t.value)) AS tag,p.indexed_at FROM posts p,json_each(p.value_json,'$.tags') t WHERE t.type='text'
 UNION
 SELECT p.uri,lower(trim(json_extract(f.value,'$.tag'))),p.indexed_at
 FROM posts p,json_each(p.value_json,'$.facets') facet,json_each(facet.value,'$.features') f
 WHERE json_extract(f.value,'$.$type')='app.bsky.richtext.facet#tag'
)
SELECT tag AS value,COUNT(DISTINCT uri) AS post_count,
 COUNT(DISTINCT CASE WHEN julianday(indexed_at)>=julianday('now','-48 hours') THEN uri END) AS window_count
FROM tags WHERE length(tag) BETWEEN 1 AND 100 AND substr(tag,1,length(?2))=lower(?2)
GROUP BY tag ORDER BY window_count DESC,post_count DESC,tag LIMIT ?3

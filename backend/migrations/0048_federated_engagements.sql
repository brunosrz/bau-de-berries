-- Both local and verified remote records contribute to public engagement views.
CREATE VIEW atproto_public_engagements AS
SELECT a.atproto_did AS actor_did,r.collection,r.rkey,
       json_extract(r.value_json,'$.subject.uri') AS subject_uri,
       json_extract(r.value_json,'$.subject.cid') AS subject_cid,
       COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),
                strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at)) AS created_at
FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE a.status='active' AND r.collection IN ('app.bsky.feed.like','app.bsky.feed.repost')
UNION ALL
SELECT r.did,r.collection,r.rkey,json_extract(r.value_json,'$.subject.uri'),
       json_extract(r.value_json,'$.subject.cid'),
       COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),p.indexed_at)
FROM atproto_federated_records r JOIN atproto_federated_repos p ON p.did=r.did
WHERE r.collection IN ('app.bsky.feed.like','app.bsky.feed.repost');

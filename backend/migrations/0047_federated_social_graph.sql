-- Public graph projections share the local account and verified remote repository stores.
CREATE INDEX atproto_local_graph_subject ON atproto_repo_records(collection, json_extract(value_json,'$.subject'));
CREATE INDEX atproto_remote_graph_subject ON atproto_federated_records(collection, json_extract(value_json,'$.subject'));

CREATE VIEW atproto_public_actors AS
SELECT a.id,a.atproto_did AS did,a.handle || '.social.baudeberries.com' AS handle,
       a.display_name,a.avatar_url,a.bio,
       strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at) AS created_at,
       NULL AS pds,NULL AS avatar_cid
FROM forum_accounts a WHERE a.status='active'
UNION ALL
SELECT r.did,r.did,'handle.invalid',COALESCE(json_extract(p.value_json,'$.displayName'),''),
       NULL,COALESCE(json_extract(p.value_json,'$.description'),''),r.indexed_at,
       r.pds,json_extract(p.value_json,'$.avatar.ref.$link')
FROM atproto_federated_repos r
LEFT JOIN atproto_federated_records p ON p.did=r.did AND p.collection='app.bsky.actor.profile' AND p.rkey='self'
WHERE NOT EXISTS (SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did);

CREATE VIEW atproto_public_follows AS
SELECT follower_did,target_did,MAX(created_at) AS created_at FROM (
  SELECT a.atproto_did AS follower_did,b.atproto_did AS target_did,
         strftime('%Y-%m-%dT%H:%M:%fZ',f.created_at) AS created_at
  FROM forum_follows f JOIN forum_accounts a ON a.id=f.follower_account_id
  JOIN forum_accounts b ON b.id=f.followed_account_id
  UNION ALL
  SELECT a.atproto_did,json_extract(r.value_json,'$.subject'),
         COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),'')
  FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
  WHERE r.collection='app.bsky.graph.follow'
  UNION ALL
  SELECT did,json_extract(value_json,'$.subject'),
         COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(value_json,'$.createdAt')),'')
  FROM atproto_federated_records WHERE collection='app.bsky.graph.follow'
) WHERE follower_did<>target_did AND target_did LIKE 'did:%'
GROUP BY follower_did,target_did;

CREATE VIEW atproto_public_blocks AS
SELECT a.atproto_did AS actor_did,b.atproto_did AS target_did
FROM atproto_effective_blocks x JOIN forum_accounts a ON a.id=x.actor_account_id
JOIN forum_accounts b ON b.id=x.target_account_id
UNION
SELECT a.atproto_did,json_extract(r.value_json,'$.subject')
FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE r.collection='app.bsky.graph.block'
UNION
SELECT did,json_extract(value_json,'$.subject') FROM atproto_federated_records
WHERE collection='app.bsky.graph.block';

CREATE VIEW atproto_public_graph_records AS
SELECT a.atproto_did AS actor_did,json_extract(r.value_json,'$.subject') AS target_did,
       r.collection,'at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey AS uri
FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE a.status='active' AND r.collection IN ('app.bsky.graph.follow','app.bsky.graph.block')
UNION ALL
SELECT did,json_extract(value_json,'$.subject'),collection,'at://' || did || '/' || collection || '/' || rkey
FROM atproto_federated_records WHERE collection IN ('app.bsky.graph.follow','app.bsky.graph.block');

ALTER TABLE atproto_federated_repos ADD COLUMN verified_handle TEXT;
CREATE UNIQUE INDEX atproto_federated_verified_handle ON atproto_federated_repos(verified_handle) WHERE verified_handle IS NOT NULL;
DROP VIEW atproto_public_actors;
CREATE VIEW atproto_public_actors AS
SELECT a.id,a.atproto_did AS did,a.handle || '.social.baudeberries.com' AS handle,
       a.display_name,a.avatar_url,a.bio,
       strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at) AS created_at,
       NULL AS pds,NULL AS avatar_cid
FROM forum_accounts a WHERE a.status='active'
UNION ALL
SELECT r.did,r.did,COALESCE(r.verified_handle,'handle.invalid'),COALESCE(json_extract(p.value_json,'$.displayName'),''),
       NULL,COALESCE(json_extract(p.value_json,'$.description'),''),r.indexed_at,
       r.pds,json_extract(p.value_json,'$.avatar.ref.$link')
FROM atproto_federated_repos r
LEFT JOIN atproto_federated_records p ON p.did=r.did AND p.collection='app.bsky.actor.profile' AND p.rkey='self'
WHERE NOT EXISTS (SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did);

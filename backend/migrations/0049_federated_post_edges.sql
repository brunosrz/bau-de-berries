-- Shared post relationships include local records and verified remote snapshots.
CREATE INDEX atproto_local_reply_parent ON atproto_repo_records(collection, json_extract(value_json,'$.reply.parent.uri'));
CREATE INDEX atproto_local_quote ON atproto_repo_records(collection, json_extract(value_json,'$.embed.record.uri'));
CREATE INDEX atproto_local_quote_media ON atproto_repo_records(collection, json_extract(value_json,'$.embed.record.record.uri'));
CREATE VIEW atproto_public_post_edges AS
SELECT a.atproto_did AS actor_did,json_extract(r.value_json,'$.reply.parent.uri') AS subject_uri,'reply' AS kind
FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE a.status='active' AND r.collection='app.bsky.feed.post' AND json_extract(r.value_json,'$.reply.parent.uri') IS NOT NULL
UNION ALL
SELECT a.atproto_did,COALESCE(json_extract(r.value_json,'$.embed.record.uri'),json_extract(r.value_json,'$.embed.record.record.uri')),'quote'
FROM atproto_repo_records r JOIN forum_accounts a ON a.id=r.account_id
WHERE a.status='active' AND r.collection='app.bsky.feed.post' AND COALESCE(json_extract(r.value_json,'$.embed.record.uri'),json_extract(r.value_json,'$.embed.record.record.uri')) IS NOT NULL
UNION ALL
SELECT did,json_extract(value_json,'$.reply.parent.uri'),'reply' FROM atproto_federated_records
WHERE collection='app.bsky.feed.post' AND json_extract(value_json,'$.reply.parent.uri') IS NOT NULL
UNION ALL
SELECT did,COALESCE(json_extract(value_json,'$.embed.record.uri'),json_extract(value_json,'$.embed.record.record.uri')),'quote'
FROM atproto_federated_records WHERE collection='app.bsky.feed.post'
AND COALESCE(json_extract(value_json,'$.embed.record.uri'),json_extract(value_json,'$.embed.record.record.uri')) IS NOT NULL;

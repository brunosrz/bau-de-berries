CREATE TABLE atproto_list_mutes (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    list_uri TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(account_id,list_uri)
);
CREATE INDEX atproto_listitem_subject ON atproto_repo_records(collection, json_extract(value_json,'$.subject'));
CREATE INDEX atproto_listitem_list ON atproto_repo_records(collection, json_extract(value_json,'$.list'));
-- Resolve list membership dynamically so edits immediately affect moderation.
CREATE VIEW atproto_effective_blocks AS
SELECT actor_account_id,target_account_id,created_at FROM forum_blocks
UNION
SELECT b.account_id, target.id, COALESCE(json_extract(b.value_json,'$.createdAt'),'')
FROM atproto_repo_records b
JOIN atproto_repo_records l ON l.collection='app.bsky.graph.list'
JOIN forum_accounts owner ON owner.id=l.account_id
JOIN atproto_repo_records i ON i.account_id=l.account_id AND i.collection='app.bsky.graph.listitem'
JOIN forum_accounts target ON target.atproto_did=json_extract(i.value_json,'$.subject')
WHERE b.collection='app.bsky.graph.listblock'
  AND json_extract(b.value_json,'$.subject')='at://' || owner.atproto_did || '/app.bsky.graph.list/' || l.rkey
  AND json_extract(i.value_json,'$.list')=json_extract(b.value_json,'$.subject')
  AND json_extract(l.value_json,'$.purpose')='app.bsky.graph.defs#modlist'
  AND b.account_id<>target.id;
CREATE VIEW atproto_effective_mutes AS
SELECT actor_account_id,target_account_id,created_at FROM forum_mutes
UNION
SELECT m.account_id,target.id,m.created_at
FROM atproto_list_mutes m
JOIN atproto_repo_records l ON l.collection='app.bsky.graph.list'
JOIN forum_accounts owner ON owner.id=l.account_id
JOIN atproto_repo_records i ON i.account_id=l.account_id AND i.collection='app.bsky.graph.listitem'
JOIN forum_accounts target ON target.atproto_did=json_extract(i.value_json,'$.subject')
WHERE m.list_uri='at://' || owner.atproto_did || '/app.bsky.graph.list/' || l.rkey
  AND json_extract(i.value_json,'$.list')=m.list_uri
  AND json_extract(l.value_json,'$.purpose')='app.bsky.graph.defs#modlist'
  AND m.account_id<>target.id;

-- Private mutes are keyed by stable DID, including federated actors.
CREATE TABLE atproto_actor_mutes (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    target_did TEXT NOT NULL,
    only_reposts INTEGER NOT NULL DEFAULT 0 CHECK(only_reposts IN (0,1)),
    only_quoteposts INTEGER NOT NULL DEFAULT 0 CHECK(only_quoteposts IN (0,1)),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(account_id,target_did)
);
INSERT INTO atproto_actor_mutes(account_id,target_did,created_at)
SELECT m.actor_account_id,a.atproto_did,m.created_at
FROM forum_mutes m JOIN forum_accounts a ON a.id=m.target_account_id
WHERE a.atproto_did IS NOT NULL;
DROP VIEW atproto_effective_mutes;
CREATE VIEW atproto_effective_mutes AS
SELECT m.account_id AS actor_account_id,a.id AS target_account_id,m.created_at
FROM atproto_actor_mutes m JOIN forum_accounts a ON a.atproto_did=m.target_did
WHERE m.only_reposts=0 AND m.only_quoteposts=0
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
DROP TABLE forum_mutes;

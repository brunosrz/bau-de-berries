ALTER TABLE atproto_federated_repos ADD COLUMN last_attempt_at TEXT;
CREATE INDEX atproto_federated_refresh ON atproto_federated_repos(last_attempt_at,did);

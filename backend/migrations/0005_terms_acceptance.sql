ALTER TABLE forum_accounts ADD COLUMN terms_version TEXT;
ALTER TABLE forum_accounts ADD COLUMN terms_accepted_at TEXT;

ALTER TABLE forum_oauth_states ADD COLUMN terms_version TEXT;

ALTER TABLE forum_oauth_states ADD COLUMN return_path TEXT NOT NULL DEFAULT '/';

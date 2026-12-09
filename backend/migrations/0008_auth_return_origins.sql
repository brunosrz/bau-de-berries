ALTER TABLE forum_email_tokens ADD COLUMN return_origin TEXT NOT NULL DEFAULT 'https://www.baudeberries.com';
ALTER TABLE forum_oauth_states ADD COLUMN return_origin TEXT NOT NULL DEFAULT 'https://www.baudeberries.com';

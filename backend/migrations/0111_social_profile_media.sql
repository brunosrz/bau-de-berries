ALTER TABLE forum_accounts ADD COLUMN banner_url TEXT
    CHECK (banner_url IS NULL OR banner_url LIKE 'https://%');
ALTER TABLE forum_accounts ADD COLUMN pronouns TEXT NOT NULL DEFAULT ''
    CHECK (length(pronouns) <= 80);
ALTER TABLE forum_accounts ADD COLUMN profile_links TEXT NOT NULL DEFAULT '[]'
    CHECK (json_valid(profile_links));

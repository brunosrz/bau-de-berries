ALTER TABLE forum_accounts
    ADD COLUMN role TEXT NOT NULL DEFAULT 'member'
    CHECK (role IN ('member', 'admin'));
CREATE INDEX IF NOT EXISTS forum_accounts_role_created_at
    ON forum_accounts (role, created_at);

CREATE TABLE account_oauth_identities (
    provider TEXT NOT NULL CHECK (provider IN ('google', 'github')),
    subject TEXT NOT NULL,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (provider, subject),
    UNIQUE (account_id, provider)
);
INSERT INTO account_oauth_identities (provider, subject, account_id)
SELECT provider, provider_subject, id FROM forum_accounts
WHERE provider IN ('google', 'github');
ALTER TABLE forum_oauth_states ADD COLUMN link_account_id TEXT REFERENCES forum_accounts(id) ON DELETE CASCADE;

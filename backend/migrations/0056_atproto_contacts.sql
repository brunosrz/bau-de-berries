-- Store keyed phone hashes only. Contact discovery requires mutual imports.
CREATE TABLE atproto_contact_challenges (
 account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
 phone_hash TEXT NOT NULL, expires_at INTEGER NOT NULL, attempts INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE atproto_contact_tokens (
 token_hash TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 phone_hash TEXT NOT NULL, expires_at INTEGER NOT NULL
);
CREATE TABLE atproto_contact_phones (
 account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
 phone_hash TEXT NOT NULL UNIQUE, synced_at TEXT NOT NULL
);
CREATE TABLE atproto_contact_imports (
 account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 phone_hash TEXT NOT NULL, PRIMARY KEY(account_id,phone_hash)
);
CREATE INDEX atproto_contact_imports_phone ON atproto_contact_imports(phone_hash,account_id);
CREATE TABLE atproto_contact_dismissals (
 account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 target_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 PRIMARY KEY(account_id,target_id)
);

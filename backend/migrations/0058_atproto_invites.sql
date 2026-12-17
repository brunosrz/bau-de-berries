CREATE TABLE atproto_invite_codes (
    code TEXT PRIMARY KEY,
    for_account TEXT NOT NULL,
    created_by TEXT NOT NULL,
    use_count INTEGER NOT NULL CHECK(use_count BETWEEN 1 AND 1000),
    disabled INTEGER NOT NULL DEFAULT 0 CHECK(disabled IN (0,1)),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX atproto_invites_created ON atproto_invite_codes(created_at, code);
CREATE TABLE atproto_invite_uses (
    code TEXT NOT NULL REFERENCES atproto_invite_codes(code) ON DELETE CASCADE,
    used_by TEXT NOT NULL UNIQUE,
    used_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(code, used_by)
);
-- Enforce capacity inside the transaction, including concurrent signups.
CREATE TRIGGER atproto_invite_capacity BEFORE INSERT ON atproto_invite_uses
WHEN NOT EXISTS (
    SELECT 1 FROM atproto_invite_codes c WHERE c.code=NEW.code AND c.disabled=0
      AND (SELECT COUNT(*) FROM atproto_invite_uses u WHERE u.code=c.code)<c.use_count
)
BEGIN SELECT RAISE(ABORT, 'InvalidInviteCode'); END;
ALTER TABLE forum_accounts ADD COLUMN atproto_invites_disabled INTEGER NOT NULL DEFAULT 0 CHECK(atproto_invites_disabled IN (0,1));

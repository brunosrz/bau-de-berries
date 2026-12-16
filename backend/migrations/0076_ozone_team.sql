CREATE TABLE ozone_team_members (
  account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK(role IN ('admin','moderator','triage','verifier')),
  disabled INTEGER NOT NULL DEFAULT 0 CHECK(disabled IN (0,1)),
  deleted INTEGER NOT NULL DEFAULT 0 CHECK(deleted IN (0,1)),
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_by TEXT
);
CREATE TABLE ozone_team_audit (
  id TEXT PRIMARY KEY,
  actor_did TEXT NOT NULL,
  target_did TEXT NOT NULL,
  action TEXT NOT NULL,
  role TEXT,
  disabled INTEGER,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE ozone_team_activity (
  account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
  last_active TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE VIEW ozone_effective_team AS
SELECT a.id account_id,a.atproto_did did,
 CASE WHEN EXISTS(SELECT 1 FROM site_account_roles r WHERE r.account_id=a.id AND r.role_key='site_admin' AND (r.expires_at IS NULL OR r.expires_at>CURRENT_TIMESTAMP))
 THEN 'admin' ELSE COALESCE(t.role,'moderator') END role,
 CASE WHEN EXISTS(SELECT 1 FROM site_account_roles r WHERE r.account_id=a.id AND r.role_key='site_admin' AND (r.expires_at IS NULL OR r.expires_at>CURRENT_TIMESTAMP))
 THEN 0 ELSE COALESCE(t.disabled,0) END disabled,
 CASE WHEN EXISTS(SELECT 1 FROM site_account_roles r WHERE r.account_id=a.id AND r.role_key='site_admin' AND (r.expires_at IS NULL OR r.expires_at>CURRENT_TIMESTAMP))
 THEN 0 ELSE COALESCE(t.deleted,0) END deleted,
 t.created_at,t.updated_at,t.updated_by
FROM forum_accounts a LEFT JOIN ozone_team_members t ON t.account_id=a.id
WHERE a.status='active' AND (t.account_id IS NOT NULL OR EXISTS(
 SELECT 1 FROM site_account_roles r WHERE r.account_id=a.id AND r.role_key IN ('site_admin','moderator')
 AND (r.expires_at IS NULL OR r.expires_at>CURRENT_TIMESTAMP)));

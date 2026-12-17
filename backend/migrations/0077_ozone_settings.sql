CREATE TABLE ozone_settings (
 scope TEXT NOT NULL CHECK(scope IN ('instance','personal')),
 owner_did TEXT NOT NULL,
 key TEXT NOT NULL,
 value_json TEXT NOT NULL CHECK(json_valid(value_json)),
 description TEXT,
 manager_role TEXT CHECK(manager_role IN ('admin','moderator','triage','verifier')),
 created_by TEXT NOT NULL,
 updated_by TEXT NOT NULL,
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 PRIMARY KEY(scope,owner_did,key)
);
CREATE TABLE ozone_setting_audit (
 id TEXT PRIMARY KEY,
 scope TEXT NOT NULL,
 owner_did TEXT NOT NULL,
 key TEXT NOT NULL,
 actor_did TEXT NOT NULL,
 action TEXT NOT NULL CHECK(action IN ('upsert','remove')),
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

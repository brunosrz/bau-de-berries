ALTER TABLE atproto_oauth_requests ADD COLUMN effective_scope TEXT;
ALTER TABLE atproto_oauth_sessions ADD COLUMN effective_scope TEXT;
CREATE TABLE atproto_permission_set_cache (
 nsid TEXT PRIMARY KEY,
 schema_json TEXT NOT NULL CHECK(json_valid(schema_json)),
 resolved_at INTEGER NOT NULL
);

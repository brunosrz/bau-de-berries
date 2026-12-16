CREATE TABLE atproto_reserved_handles (
 handle TEXT PRIMARY KEY NOT NULL,
 reserved_by TEXT NOT NULL,
 created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE ozone_report_stat_snapshots (
 day TEXT NOT NULL,
 queue_id INTEGER NOT NULL DEFAULT 0,
 moderator TEXT NOT NULL DEFAULT '',
 types_json TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(types_json)),
 metrics_json TEXT NOT NULL CHECK(json_valid(metrics_json)),
 computed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 PRIMARY KEY(day,queue_id,moderator,types_json)
);

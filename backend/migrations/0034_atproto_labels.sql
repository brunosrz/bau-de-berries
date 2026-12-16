CREATE TABLE atproto_label_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    uri TEXT NOT NULL,
    val TEXT NOT NULL,
    label_json TEXT NOT NULL CHECK(json_valid(label_json)),
    created_at TEXT NOT NULL
);
CREATE INDEX atproto_label_events_subject ON atproto_label_events(uri,val,seq DESC);

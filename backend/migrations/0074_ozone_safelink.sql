CREATE TABLE ozone_safelink_rules (
    url TEXT NOT NULL,
    pattern TEXT NOT NULL CHECK(pattern IN ('domain','url')),
    action TEXT NOT NULL CHECK(action IN ('block','warn','whitelist')),
    reason TEXT NOT NULL CHECK(reason IN ('csam','spam','phishing','none')),
    source TEXT NOT NULL,
    comment TEXT,
    created_by TEXT NOT NULL,
    updated_by TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY(url,pattern)
);
CREATE TABLE ozone_safelink_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    event_type TEXT NOT NULL,
    url TEXT NOT NULL,
    pattern TEXT NOT NULL,
    action TEXT NOT NULL,
    reason TEXT NOT NULL,
    source TEXT NOT NULL,
    comment TEXT,
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TRIGGER ozone_safelink_added AFTER INSERT ON ozone_safelink_rules BEGIN
    INSERT INTO ozone_safelink_events(event_type,url,pattern,action,reason,source,comment,created_by)
    VALUES ('addRule',NEW.url,NEW.pattern,NEW.action,NEW.reason,NEW.source,NEW.comment,NEW.created_by);
END;
CREATE TRIGGER ozone_safelink_updated AFTER UPDATE ON ozone_safelink_rules BEGIN
    INSERT INTO ozone_safelink_events(event_type,url,pattern,action,reason,source,comment,created_by)
    VALUES ('updateRule',NEW.url,NEW.pattern,NEW.action,NEW.reason,NEW.source,NEW.comment,NEW.updated_by);
END;
CREATE INDEX ozone_safelink_events_url ON ozone_safelink_events(url,pattern,id);

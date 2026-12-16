CREATE TABLE ozone_subject_index (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  subject_key TEXT NOT NULL UNIQUE,
  subject_json TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
INSERT OR IGNORE INTO ozone_subject_index(subject_key,subject_json,created_at,updated_at)
SELECT subject_key,subject_json,created_at,created_at FROM ozone_moderation_events WHERE state='applied' ORDER BY id;
INSERT OR IGNORE INTO ozone_subject_index(subject_key,subject_json,created_at,updated_at)
SELECT coalesce(json_extract(subject_json,'$.uri'),json_extract(subject_json,'$.did')),subject_json,created_at,created_at
FROM forum_reports WHERE coalesce(json_extract(subject_json,'$.uri'),json_extract(subject_json,'$.did')) IS NOT NULL;
CREATE TRIGGER ozone_subject_event_index AFTER UPDATE OF state ON ozone_moderation_events
WHEN NEW.state='applied' BEGIN
  INSERT INTO ozone_subject_index(subject_key,subject_json,created_at,updated_at)
  VALUES(NEW.subject_key,NEW.subject_json,NEW.created_at,CURRENT_TIMESTAMP)
  ON CONFLICT(subject_key) DO UPDATE SET subject_json=excluded.subject_json,updated_at=CURRENT_TIMESTAMP;
END;
CREATE TRIGGER ozone_subject_report_index AFTER INSERT ON forum_reports
WHEN coalesce(json_extract(NEW.subject_json,'$.uri'),json_extract(NEW.subject_json,'$.did')) IS NOT NULL BEGIN
  INSERT INTO ozone_subject_index(subject_key,subject_json,created_at,updated_at)
  VALUES(coalesce(json_extract(NEW.subject_json,'$.uri'),json_extract(NEW.subject_json,'$.did')),NEW.subject_json,NEW.created_at,CURRENT_TIMESTAMP)
  ON CONFLICT(subject_key) DO UPDATE SET updated_at=CURRENT_TIMESTAMP;
END;
CREATE TRIGGER ozone_subject_report_update AFTER UPDATE OF status,is_escalated ON forum_reports
WHEN coalesce(json_extract(NEW.subject_json,'$.uri'),json_extract(NEW.subject_json,'$.did')) IS NOT NULL BEGIN
  UPDATE ozone_subject_index SET updated_at=CURRENT_TIMESTAMP
  WHERE subject_key=coalesce(json_extract(NEW.subject_json,'$.uri'),json_extract(NEW.subject_json,'$.did'));
END;

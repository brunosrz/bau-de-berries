CREATE TABLE atproto_push_registrations (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  service_did TEXT NOT NULL,
  token TEXT NOT NULL,
  platform TEXT NOT NULL CHECK(platform IN ('ios','android','web')),
  app_id TEXT NOT NULL,
  age_restricted INTEGER NOT NULL DEFAULT 0 CHECK(age_restricted IN (0,1)),
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  UNIQUE(service_did,token,app_id)
);
CREATE INDEX atproto_push_account ON atproto_push_registrations(account_id);
CREATE TABLE atproto_push_outbox (
  registration_id TEXT NOT NULL REFERENCES atproto_push_registrations(id) ON DELETE CASCADE,
  notification_id TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  available_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  lease_until TEXT,
  lease_id TEXT,
  PRIMARY KEY(registration_id,notification_id)
);
CREATE INDEX atproto_push_ready ON atproto_push_outbox(available_at,lease_until);
CREATE TRIGGER atproto_push_notification AFTER INSERT ON forum_notifications
BEGIN
  INSERT OR IGNORE INTO atproto_push_outbox(registration_id,notification_id)
    SELECT id,NEW.id FROM atproto_push_registrations WHERE account_id=NEW.recipient_account_id;
END;

CREATE TRIGGER atproto_push_activity AFTER INSERT ON atproto_activity_notifications
BEGIN
  INSERT OR IGNORE INTO atproto_push_outbox(registration_id,notification_id)
    SELECT id,NEW.id FROM atproto_push_registrations WHERE account_id=NEW.recipient_account_id;
END;
CREATE TRIGGER atproto_push_notification_delete AFTER DELETE ON forum_notifications
BEGIN
  DELETE FROM atproto_push_outbox WHERE notification_id=OLD.id;
END;
CREATE TRIGGER atproto_push_activity_delete AFTER DELETE ON atproto_activity_notifications
BEGIN
  DELETE FROM atproto_push_outbox WHERE notification_id=OLD.id;
END;

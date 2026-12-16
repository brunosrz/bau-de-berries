-- Keep terminal delivery failures without storing device tokens or message bodies.
CREATE TABLE atproto_push_delivery_failures (
  registration_id TEXT NOT NULL REFERENCES atproto_push_registrations(id) ON DELETE CASCADE,
  notification_id TEXT NOT NULL,
  attempts INTEGER NOT NULL,
  reason TEXT NOT NULL,
  failed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY(registration_id, notification_id)
);
CREATE INDEX atproto_push_failures_time ON atproto_push_delivery_failures(failed_at);
CREATE TRIGGER atproto_push_failure_notification_delete AFTER DELETE ON forum_notifications
BEGIN
  DELETE FROM atproto_push_delivery_failures WHERE notification_id=OLD.id;
END;
CREATE TRIGGER atproto_push_failure_activity_delete AFTER DELETE ON atproto_activity_notifications
BEGIN
  DELETE FROM atproto_push_delivery_failures WHERE notification_id=OLD.id;
END;
CREATE TRIGGER atproto_push_failure_ozone_delete AFTER DELETE ON ozone_inbox_notifications
BEGIN
  DELETE FROM atproto_push_delivery_failures WHERE notification_id='ozone:' || OLD.id;
END;

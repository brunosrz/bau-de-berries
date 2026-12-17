ALTER TABLE ozone_inbox_notifications ADD COLUMN push_state TEXT NOT NULL DEFAULT 'pending'
 CHECK(push_state IN ('pending','handedOff','expired','suppressed'));
ALTER TABLE ozone_inbox_notifications ADD COLUMN lease_token TEXT;
ALTER TABLE ozone_inbox_notifications ADD COLUMN lease_until TEXT;
CREATE INDEX ozone_push_pending ON ozone_inbox_notifications(push_state,lease_until,id);

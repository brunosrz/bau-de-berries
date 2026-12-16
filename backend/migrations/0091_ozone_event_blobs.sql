ALTER TABLE ozone_moderation_events ADD COLUMN subject_blob_cids TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(subject_blob_cids));
CREATE TABLE ozone_record_blob_takedowns (
    event_id INTEGER NOT NULL REFERENCES ozone_moderation_events(id),
    record_uri TEXT NOT NULL,
    blob_key TEXT NOT NULL,
    subject_json TEXT NOT NULL CHECK(json_valid(subject_json)),
    active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
    PRIMARY KEY(event_id,blob_key)
);
CREATE INDEX ozone_active_blob_takedowns ON ozone_record_blob_takedowns(blob_key,active);
CREATE TRIGGER ozone_blob_claim_insert AFTER INSERT ON ozone_record_blob_takedowns BEGIN
  INSERT INTO atproto_subject_status(subject_key,subject_json,takedown,takedown_ref,updated_by)
  SELECT NEW.blob_key,NEW.subject_json,1,'ozone-blob',actor_account_id FROM ozone_moderation_events WHERE id=NEW.event_id
  ON CONFLICT(subject_key) DO UPDATE SET takedown=1,takedown_ref='ozone-blob',updated_by=excluded.updated_by,updated_at=CURRENT_TIMESTAMP
  WHERE atproto_subject_status.takedown=0;
END;
CREATE TRIGGER ozone_blob_claim_release AFTER UPDATE OF active ON ozone_record_blob_takedowns
WHEN OLD.active=1 AND NEW.active=0 BEGIN
  UPDATE atproto_subject_status SET takedown=0,takedown_ref=NULL,updated_at=CURRENT_TIMESTAMP
  WHERE subject_key=NEW.blob_key AND takedown_ref='ozone-blob'
    AND NOT EXISTS(SELECT 1 FROM ozone_record_blob_takedowns c WHERE c.blob_key=NEW.blob_key AND c.active=1);
END;

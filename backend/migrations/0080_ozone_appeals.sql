ALTER TABLE forum_reports ADD COLUMN appealed_event_id INTEGER REFERENCES ozone_moderation_events(id);
CREATE UNIQUE INDEX ozone_one_appeal_per_event ON forum_reports(appealed_event_id) WHERE appealed_event_id IS NOT NULL;

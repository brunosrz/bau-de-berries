-- One routing predicate for incoming reports and administrative rerouting.
DROP TRIGGER moderation_route_report;
CREATE VIEW moderation_report_routes AS
SELECT r.report_number, (
    SELECT q.id FROM moderation_queues q WHERE q.enabled=1 AND q.deleted_at IS NULL
    AND (coalesce(json_array_length(q.config_json,'$.subjectTypes'),0)>0 OR coalesce(json_array_length(q.config_json,'$.reportTypes'),0)>0)
    AND (coalesce(json_array_length(q.config_json,'$.subjectTypes'),0)=0 OR
      (json_extract(r.subject_json,'$.uri') IS NOT NULL AND EXISTS(SELECT 1 FROM json_each(q.config_json,'$.subjectTypes') WHERE value='record')) OR
      (json_extract(r.subject_json,'$.did') IS NOT NULL AND EXISTS(SELECT 1 FROM json_each(q.config_json,'$.subjectTypes') WHERE value='account')))
    AND (json_extract(q.config_json,'$.collection') IS NULL OR instr(json_extract(r.subject_json,'$.uri'),'/' || json_extract(q.config_json,'$.collection') || '/')>0)
    AND (coalesce(json_array_length(q.config_json,'$.reportTypes'),0)=0 OR r.reason_type IN (SELECT value FROM json_each(q.config_json,'$.reportTypes')))
    AND (coalesce(json_array_length(q.config_json,'$.reporterTags'),0)=0 OR EXISTS(
      SELECT 1 FROM ozone_subject_tags t JOIN forum_accounts a ON a.atproto_did=t.subject_key
      WHERE a.id=r.reporter_account_id AND t.tag IN (SELECT value FROM json_each(q.config_json,'$.reporterTags'))
      AND (t.expires_at IS NULL OR t.expires_at>CURRENT_TIMESTAMP)))
    AND (coalesce(json_array_length(q.config_json,'$.accountTags'),0)=0 OR EXISTS(
      SELECT 1 FROM ozone_subject_tags t WHERE t.subject_key=coalesce(json_extract(r.subject_json,'$.did'),
        substr(json_extract(r.subject_json,'$.uri'),6,instr(substr(json_extract(r.subject_json,'$.uri'),6),'/')-1))
      AND t.tag IN (SELECT value FROM json_each(q.config_json,'$.accountTags'))
      AND (t.expires_at IS NULL OR t.expires_at>CURRENT_TIMESTAMP)))
    ORDER BY q.id LIMIT 1
) AS queue_id FROM forum_reports r;
CREATE TRIGGER moderation_route_report AFTER INSERT ON forum_reports BEGIN
  UPDATE forum_reports SET queue_id=(SELECT queue_id FROM moderation_report_routes WHERE report_number=NEW.report_number)
  WHERE report_number=NEW.report_number;
END;

CREATE TABLE ozone_inbox_notifications (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 section TEXT NOT NULL CHECK(section IN ('reports','subjects','accountStatus')),
 category TEXT NOT NULL CHECK(category IN ('reports','account','labels')),
 reason TEXT NOT NULL,
 target_json TEXT NOT NULL CHECK(json_valid(target_json)),
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX ozone_inbox_account ON ozone_inbox_notifications(account_id,section,id DESC);
CREATE TABLE ozone_inbox_seen (
 account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 section TEXT NOT NULL CHECK(section IN ('reports','subjects','accountStatus')),
 seen_at TEXT NOT NULL,
 PRIMARY KEY(account_id,section)
);
CREATE TABLE ozone_inbox_preferences (
 account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
 reports INTEGER NOT NULL DEFAULT 1 CHECK(reports IN (0,1)),
 account INTEGER NOT NULL DEFAULT 1 CHECK(account IN (0,1)),
 labels INTEGER NOT NULL DEFAULT 1 CHECK(labels IN (0,1))
);
CREATE TRIGGER ozone_inbox_report AFTER UPDATE OF status ON forum_reports
WHEN (OLD.status IN ('resolved','dismissed')) != (NEW.status IN ('resolved','dismissed'))
AND NEW.reporter_account_id IS NOT NULL BEGIN
 INSERT INTO ozone_inbox_notifications(account_id,section,category,reason,target_json)
 VALUES(NEW.reporter_account_id,'reports','reports',
 CASE WHEN NEW.status IN ('resolved','dismissed') THEN 'reportResolved' ELSE 'reportReopened' END,
 json_object('$type','tools.ozone.inbox.defs#reportRef','reportId',NEW.report_number,
 'subject',json(NEW.subject_json),'status',CASE WHEN NEW.status IN ('resolved','dismissed') THEN 'resolved' ELSE 'pending' END));
END;
CREATE TRIGGER ozone_inbox_action AFTER UPDATE OF state ON ozone_moderation_events
WHEN OLD.state='pending' AND NEW.state='applied' AND NEW.event_type IN
 ('modEventTakedown','modEventReverseTakedown','modEventLabel','modEventResolveAppeal') BEGIN
 INSERT INTO ozone_inbox_notifications(account_id,section,category,reason,target_json)
 SELECT a.id,'subjects',CASE WHEN NEW.event_type='modEventLabel' THEN 'labels' ELSE 'account' END,
 CASE NEW.event_type WHEN 'modEventReverseTakedown' THEN 'actionReversed'
 WHEN 'modEventResolveAppeal' THEN 'appealResolved' ELSE 'actionTaken' END,
 json_object('$type','tools.ozone.inbox.defs#subjectRef','subject',json(NEW.subject_json),
 'actionType',NEW.event_type,'actionId',NEW.id)
 FROM forum_accounts a WHERE a.atproto_did=CASE WHEN substr(NEW.subject_key,1,5)='at://'
 THEN substr(substr(NEW.subject_key,6),1,instr(substr(NEW.subject_key,6),'/')-1) ELSE NEW.subject_key END
 AND a.id<>NEW.actor_account_id;
END;
CREATE TRIGGER ozone_inbox_push AFTER INSERT ON ozone_inbox_notifications BEGIN
 INSERT OR IGNORE INTO atproto_push_outbox(registration_id,notification_id)
 SELECT r.id,'ozone:' || NEW.id FROM atproto_push_registrations r
 LEFT JOIN ozone_inbox_preferences p ON p.account_id=NEW.account_id
 WHERE r.account_id=NEW.account_id AND CASE NEW.category
 WHEN 'reports' THEN coalesce(p.reports,1) WHEN 'labels' THEN coalesce(p.labels,1)
 ELSE coalesce(p.account,1) END=1;
END;
CREATE TRIGGER ozone_inbox_delete AFTER DELETE ON ozone_inbox_notifications BEGIN
 DELETE FROM atproto_push_outbox WHERE notification_id='ozone:' || OLD.id;
END;

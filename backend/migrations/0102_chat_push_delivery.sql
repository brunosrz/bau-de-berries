-- Resolve eligibility at enqueue and again at delivery so preference, block
-- and mute changes take effect while a notification is waiting.
CREATE VIEW atproto_chat_push_eligible AS
SELECT msg.id AS message_id, member.account_id
FROM atproto_chat_messages msg
JOIN atproto_chat_members member ON member.convo_id=msg.convo_id
JOIN forum_accounts recipient ON recipient.id=member.account_id AND recipient.status='active'
JOIN forum_accounts sender ON sender.id=msg.sender_id
JOIN atproto_chat_notification_preferences pref ON pref.account_id=member.account_id
WHERE member.account_id<>msg.sender_id AND member.status IN ('accepted','request') AND member.muted=0
  AND json_extract(CASE member.status WHEN 'request' THEN pref.chat_request_json ELSE pref.chat_json END,'$.push')=1
  AND (json_extract(CASE member.status WHEN 'request' THEN pref.chat_request_json ELSE pref.chat_json END,'$.include')='all'
       OR EXISTS(SELECT 1 FROM atproto_public_follows f WHERE f.follower_did=recipient.atproto_did AND f.target_did=sender.atproto_did))
  AND NOT EXISTS(SELECT 1 FROM atproto_public_blocks b WHERE
    (b.actor_did=recipient.atproto_did AND b.target_did=sender.atproto_did) OR
    (b.actor_did=sender.atproto_did AND b.target_did=recipient.atproto_did));
CREATE TRIGGER atproto_chat_push_enqueue AFTER INSERT ON atproto_chat_messages
BEGIN
  INSERT OR IGNORE INTO atproto_push_outbox(registration_id,notification_id)
  SELECT r.id,'chat:' || NEW.id FROM atproto_chat_push_eligible e
  JOIN atproto_push_registrations r ON r.account_id=e.account_id WHERE e.message_id=NEW.id;
END;
CREATE TRIGGER atproto_chat_push_delete AFTER DELETE ON atproto_chat_messages
BEGIN
  DELETE FROM atproto_push_outbox WHERE notification_id='chat:' || OLD.id;
  DELETE FROM atproto_push_delivery_failures WHERE notification_id='chat:' || OLD.id;
END;

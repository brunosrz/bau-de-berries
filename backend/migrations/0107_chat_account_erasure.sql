ALTER TABLE atproto_chat_messages ADD COLUMN deleted_at TEXT;

-- Retain the message identifier and sender for deletion events while erasing
-- the content. Other participants' messages and the shared account remain.
CREATE TRIGGER atproto_chat_message_erased AFTER UPDATE OF deleted_at ON atproto_chat_messages
WHEN OLD.deleted_at IS NULL AND NEW.deleted_at IS NOT NULL
BEGIN
  INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
  SELECT account_id,NEW.convo_id,'logDeleteMessage',json_object('messageId',NEW.id)
  FROM atproto_chat_members WHERE convo_id=NEW.convo_id AND status<>'left';
  DELETE FROM atproto_chat_reactions WHERE message_id=NEW.id;
  DELETE FROM atproto_push_outbox WHERE notification_id='chat:' || NEW.id;
  DELETE FROM atproto_push_delivery_failures WHERE notification_id='chat:' || NEW.id;
END;

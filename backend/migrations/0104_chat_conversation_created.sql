ALTER TABLE atproto_chat_convos ADD COLUMN created_at TEXT;
UPDATE atproto_chat_convos SET created_at=COALESCE(
    (SELECT MIN(sent_at) FROM atproto_chat_messages WHERE convo_id=atproto_chat_convos.id),
    updated_at
);
CREATE TRIGGER atproto_chat_convo_created_at AFTER INSERT ON atproto_chat_convos
WHEN NEW.created_at IS NULL
BEGIN
    UPDATE atproto_chat_convos SET created_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=NEW.id;
END;

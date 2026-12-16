-- Locked group conversations cannot receive new reactions, even through concurrent requests.
CREATE TRIGGER atproto_chat_reaction_lock_guard
BEFORE INSERT ON atproto_chat_reactions
WHEN EXISTS (
    SELECT 1 FROM atproto_chat_messages m JOIN atproto_chat_convos c ON c.id=m.convo_id
    WHERE m.id=NEW.message_id AND c.locked=1
)
BEGIN
    SELECT RAISE(ABORT,'conversation locked');
END;

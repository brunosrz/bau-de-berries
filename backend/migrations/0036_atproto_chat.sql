CREATE TABLE atproto_chat_convos (
    id TEXT PRIMARY KEY,
    pair_key TEXT NOT NULL UNIQUE,
    created_by TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    locked INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE atproto_chat_members (
    convo_id TEXT NOT NULL REFERENCES atproto_chat_convos(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK(status IN ('request','accepted','left')),
    muted INTEGER NOT NULL DEFAULT 0,
    read_seq INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(convo_id,account_id)
);
CREATE INDEX atproto_chat_members_account ON atproto_chat_members(account_id,convo_id);
CREATE TABLE atproto_chat_messages (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    convo_id TEXT NOT NULL REFERENCES atproto_chat_convos(id) ON DELETE CASCADE,
    sender_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    input_json TEXT NOT NULL CHECK(json_valid(input_json)),
    sent_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX atproto_chat_messages_convo ON atproto_chat_messages(convo_id,seq);
CREATE TABLE atproto_chat_hidden (
    message_id TEXT NOT NULL REFERENCES atproto_chat_messages(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    PRIMARY KEY(message_id,account_id)
);
CREATE TABLE atproto_chat_reactions (
    message_id TEXT NOT NULL REFERENCES atproto_chat_messages(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    value TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY(message_id,account_id,value)
);
CREATE TABLE atproto_chat_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    convo_id TEXT NOT NULL REFERENCES atproto_chat_convos(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    payload_json TEXT NOT NULL CHECK(json_valid(payload_json))
);
CREATE INDEX atproto_chat_events_account ON atproto_chat_events(account_id,seq);
CREATE TRIGGER atproto_chat_member_begin AFTER INSERT ON atproto_chat_members
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    VALUES (NEW.account_id,NEW.convo_id,'logBeginConvo','{}');
END;
CREATE TRIGGER atproto_chat_message_created AFTER INSERT ON atproto_chat_messages
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    SELECT account_id,NEW.convo_id,'logCreateMessage',json_object('messageId',NEW.id)
    FROM atproto_chat_members WHERE convo_id=NEW.convo_id AND status <> 'left';
    UPDATE atproto_chat_convos SET updated_at=NEW.sent_at WHERE id=NEW.convo_id;
END;
CREATE TRIGGER atproto_chat_send_guard
BEFORE INSERT ON atproto_chat_messages
WHEN NOT EXISTS (
    SELECT 1 FROM atproto_chat_members m JOIN atproto_chat_convos c ON c.id=m.convo_id
    WHERE m.convo_id=NEW.convo_id AND m.account_id=NEW.sender_id AND m.status<>'left' AND c.locked=0
) OR EXISTS (
    SELECT 1 FROM atproto_chat_members m JOIN atproto_effective_blocks b
      ON (b.actor_account_id=NEW.sender_id AND b.target_account_id=m.account_id)
      OR (b.target_account_id=NEW.sender_id AND b.actor_account_id=m.account_id)
    WHERE m.convo_id=NEW.convo_id AND m.account_id<>NEW.sender_id AND m.status<>'left'
)
BEGIN
    SELECT RAISE(ABORT,'conversation unavailable');
END;
CREATE TRIGGER atproto_chat_member_muted AFTER UPDATE OF muted ON atproto_chat_members
WHEN NEW.muted<>OLD.muted
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    VALUES(NEW.account_id,NEW.convo_id,CASE WHEN NEW.muted=1 THEN 'logMuteConvo' ELSE 'logUnmuteConvo' END,'{}');
END;
CREATE TRIGGER atproto_chat_member_status AFTER UPDATE OF status ON atproto_chat_members
WHEN NEW.status<>OLD.status
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    VALUES(NEW.account_id,NEW.convo_id,CASE WHEN NEW.status='left' THEN 'logLeaveConvo' ELSE 'logAcceptConvo' END,'{}');
END;
CREATE TRIGGER atproto_chat_member_read AFTER UPDATE OF read_seq ON atproto_chat_members
WHEN NEW.read_seq>OLD.read_seq
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    SELECT NEW.account_id,NEW.convo_id,'logReadConvo',json_object('messageId',id)
    FROM atproto_chat_messages WHERE convo_id=NEW.convo_id AND seq=NEW.read_seq;
END;
CREATE TRIGGER atproto_chat_message_hidden AFTER INSERT ON atproto_chat_hidden
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    SELECT NEW.account_id,convo_id,'logDeleteMessage',json_object('messageId',NEW.message_id)
    FROM atproto_chat_messages WHERE id=NEW.message_id;
END;
CREATE TRIGGER atproto_chat_reaction_added AFTER INSERT ON atproto_chat_reactions
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    SELECT m.account_id,x.convo_id,'logAddReaction',
      json_object('messageId',NEW.message_id,'value',NEW.value,'actor',NEW.account_id,'createdAt',NEW.created_at)
    FROM atproto_chat_messages x JOIN atproto_chat_members m ON m.convo_id=x.convo_id
    WHERE x.id=NEW.message_id AND m.status<>'left';
END;
CREATE TRIGGER atproto_chat_reaction_removed AFTER DELETE ON atproto_chat_reactions
BEGIN
    INSERT INTO atproto_chat_events(account_id,convo_id,kind,payload_json)
    SELECT m.account_id,x.convo_id,'logRemoveReaction',
      json_object('messageId',OLD.message_id,'value',OLD.value,'actor',OLD.account_id,'createdAt',OLD.created_at)
    FROM atproto_chat_messages x JOIN atproto_chat_members m ON m.convo_id=x.convo_id
    WHERE x.id=OLD.message_id AND m.status<>'left';
END;

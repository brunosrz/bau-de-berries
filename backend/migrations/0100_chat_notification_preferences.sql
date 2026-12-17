CREATE TABLE atproto_chat_notification_preferences (
    account_id TEXT PRIMARY KEY REFERENCES forum_accounts(id) ON DELETE CASCADE,
    chat_json TEXT NOT NULL CHECK(json_valid(chat_json)),
    chat_request_json TEXT NOT NULL CHECK(json_valid(chat_request_json))
);

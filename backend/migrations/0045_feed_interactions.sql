CREATE TABLE atproto_feed_interactions (
  account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
  feed TEXT NOT NULL,
  item TEXT NOT NULL,
  event TEXT NOT NULL,
  count INTEGER NOT NULL DEFAULT 1,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY(account_id,feed,item,event)
);
CREATE INDEX atproto_feed_interactions_expiry ON atproto_feed_interactions(updated_at);

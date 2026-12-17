CREATE TABLE atproto_video_jobs (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    did TEXT NOT NULL,
    provider_uid TEXT,
    state TEXT NOT NULL CHECK(state IN ('created','processing','completed','failed')),
    input_size INTEGER NOT NULL CHECK(input_size > 0),
    blob_json TEXT,
    lease_until INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX atproto_video_jobs_account_date ON atproto_video_jobs(account_id,created_at);
CREATE INDEX atproto_video_jobs_pending ON atproto_video_jobs(state,updated_at);

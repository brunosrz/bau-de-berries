CREATE TABLE atproto_crawl_hosts (
    hostname TEXT PRIMARY KEY,
    cursor TEXT NOT NULL DEFAULT '',
    next_attempt_at INTEGER NOT NULL DEFAULT 0,
    lease_until INTEGER NOT NULL DEFAULT 0,
    failures INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX atproto_crawl_ready ON atproto_crawl_hosts(next_attempt_at, lease_until);

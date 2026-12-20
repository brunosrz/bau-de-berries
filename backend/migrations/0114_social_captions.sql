-- Legendas WebVTT vinculadas aos vídeos da rede social.
CREATE TABLE forum_media_with_captions (
    id TEXT PRIMARY KEY NOT NULL,
    owner_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    object_key TEXT NOT NULL UNIQUE,
    original_name TEXT NOT NULL CHECK (length(original_name) BETWEEN 1 AND 120),
    content_type TEXT NOT NULL CHECK (content_type IN ('image/png','image/jpeg','image/webp','image/avif','video/mp4','video/webm','text/vtt')),
    byte_size INTEGER NOT NULL CHECK (byte_size BETWEEN 1 AND 52428800),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    published_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK ((content_type LIKE 'video/%' OR byte_size <= 5242880) AND (content_type <> 'text/vtt' OR byte_size <= 262144))
);
INSERT INTO forum_media_with_captions SELECT * FROM forum_media;
DROP TABLE forum_media;
ALTER TABLE forum_media_with_captions RENAME TO forum_media;
CREATE INDEX forum_media_owner_created_at ON forum_media(owner_account_id, created_at DESC);

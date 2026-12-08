CREATE TABLE IF NOT EXISTS forum_posts (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    body_markdown TEXT NOT NULL CHECK (length(body_markdown) BETWEEN 1 AND 10000),
    author_display_name TEXT NOT NULL CHECK (length(author_display_name) BETWEEN 1 AND 80),
    author_avatar_url TEXT CHECK (author_avatar_url IS NULL OR author_avatar_url LIKE 'https://%'),
    project_url TEXT CHECK (project_url IS NULL OR project_url LIKE 'https://%'),
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'published', 'hidden', 'deleted')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    published_at TEXT,
    CHECK (status != 'published' OR published_at IS NOT NULL)
);

CREATE INDEX IF NOT EXISTS forum_posts_publication_order
    ON forum_posts (status, published_at DESC, id DESC);

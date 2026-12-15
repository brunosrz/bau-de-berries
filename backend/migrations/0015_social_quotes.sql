ALTER TABLE forum_posts
    ADD COLUMN quote_post_id TEXT REFERENCES forum_posts(id) ON DELETE SET NULL;

CREATE INDEX forum_posts_quote_post_id
    ON forum_posts (quote_post_id)
    WHERE quote_post_id IS NOT NULL;

-- A quote must not keep exposing a post after its author or a moderator hides it.
CREATE TRIGGER forum_posts_clear_quotes_when_unpublished
AFTER UPDATE OF status ON forum_posts
WHEN NEW.status <> 'published' AND OLD.status = 'published'
BEGIN
    UPDATE forum_posts
    SET quote_post_id = NULL
    WHERE quote_post_id = NEW.id;
END;

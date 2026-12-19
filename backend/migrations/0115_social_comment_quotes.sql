-- Respostas podem citar uma publicação visível da comunidade.
ALTER TABLE forum_comments ADD COLUMN quote_post_id TEXT REFERENCES forum_posts(id) ON DELETE SET NULL;
CREATE INDEX forum_comments_quote_post_id ON forum_comments(quote_post_id) WHERE quote_post_id IS NOT NULL;

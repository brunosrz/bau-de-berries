ALTER TABLE forum_accounts ADD COLUMN handle TEXT;
ALTER TABLE forum_accounts ADD COLUMN bio TEXT NOT NULL DEFAULT '' CHECK (length(bio) <= 500);
ALTER TABLE forum_accounts ADD COLUMN location TEXT NOT NULL DEFAULT '' CHECK (length(location) <= 120);
ALTER TABLE forum_accounts ADD COLUMN website_url TEXT;
ALTER TABLE forum_posts ADD COLUMN post_type TEXT NOT NULL DEFAULT 'project'
    CHECK (post_type IN ('project', 'insight', 'question', 'discussion'));
ALTER TABLE forum_posts ADD COLUMN topic TEXT NOT NULL DEFAULT 'games'
    CHECK (length(topic) BETWEEN 1 AND 40);

UPDATE forum_accounts
SET handle = 'member-' || substr(replace(id, '-', ''), -12)
WHERE handle IS NULL;

CREATE UNIQUE INDEX forum_accounts_handle_unique ON forum_accounts(handle);

CREATE TABLE forum_follows (
    follower_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    followed_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (follower_account_id, followed_account_id),
    CHECK (follower_account_id <> followed_account_id)
);

CREATE INDEX forum_follows_followed_created_at
    ON forum_follows (followed_account_id, created_at DESC, follower_account_id);

CREATE TABLE forum_blocks (
    actor_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    target_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (actor_account_id, target_account_id),
    CHECK (actor_account_id <> target_account_id)
);

CREATE TABLE forum_mutes (
    actor_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    target_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (actor_account_id, target_account_id),
    CHECK (actor_account_id <> target_account_id)
);

CREATE TABLE forum_reactions (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    reaction TEXT NOT NULL CHECK (reaction IN ('like', 'love', 'insightful')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (account_id, post_id)
);

CREATE INDEX forum_reactions_post_created_at
    ON forum_reactions (post_id, created_at DESC);

CREATE TABLE forum_bookmarks (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (account_id, post_id)
);

CREATE TABLE forum_reposts (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    post_id TEXT NOT NULL REFERENCES forum_posts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (account_id, post_id)
);

CREATE TABLE forum_notifications (
    id TEXT PRIMARY KEY NOT NULL,
    recipient_account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    actor_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    kind TEXT NOT NULL CHECK (kind IN ('follow', 'comment', 'reaction', 'repost', 'mention', 'moderation')),
    post_id TEXT REFERENCES forum_posts(id) ON DELETE CASCADE,
    comment_id TEXT REFERENCES forum_comments(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    read_at TEXT,
    CHECK (actor_account_id IS NULL OR actor_account_id <> recipient_account_id)
);

CREATE INDEX forum_notifications_recipient_order
    ON forum_notifications (recipient_account_id, created_at DESC, id DESC);

CREATE TABLE forum_notification_preferences (
    account_id TEXT PRIMARY KEY NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    follows_enabled INTEGER NOT NULL DEFAULT 1 CHECK (follows_enabled IN (0, 1)),
    comments_enabled INTEGER NOT NULL DEFAULT 1 CHECK (comments_enabled IN (0, 1)),
    reactions_enabled INTEGER NOT NULL DEFAULT 1 CHECK (reactions_enabled IN (0, 1)),
    reposts_enabled INTEGER NOT NULL DEFAULT 1 CHECK (reposts_enabled IN (0, 1)),
    mentions_enabled INTEGER NOT NULL DEFAULT 1 CHECK (mentions_enabled IN (0, 1)),
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

ALTER TABLE forum_comments ADD COLUMN parent_comment_id TEXT REFERENCES forum_comments(id) ON DELETE CASCADE;

INSERT INTO site_permissions (permission_key, description) VALUES
    ('forum.profile.update.own', 'Editar perfil próprio'),
    ('forum.follows.manage', 'Seguir e deixar de seguir contas'),
    ('forum.reactions.manage', 'Reagir e remover reação de publicações'),
    ('forum.bookmarks.manage', 'Salvar e remover publicações salvas'),
    ('forum.reposts.manage', 'Republicar e remover republicações'),
    ('forum.relationships.manage', 'Bloquear, silenciar e reverter controles'),
    ('forum.notifications.read.own', 'Ler notificações próprias'),
    ('forum.notifications.manage.own', 'Atualizar estado e preferências das notificações');

INSERT INTO site_role_permissions (role_key, permission_key) VALUES
    ('member', 'forum.profile.update.own'),
    ('member', 'forum.follows.manage'),
    ('member', 'forum.reactions.manage'),
    ('member', 'forum.bookmarks.manage'),
    ('member', 'forum.reposts.manage'),
    ('member', 'forum.relationships.manage'),
    ('member', 'forum.notifications.read.own'),
    ('member', 'forum.notifications.manage.own');

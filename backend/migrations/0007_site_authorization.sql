ALTER TABLE forum_accounts
    ADD COLUMN status TEXT NOT NULL DEFAULT 'active'
    CHECK (status IN ('active', 'suspended', 'closed'));

CREATE TABLE site_roles (
    role_key TEXT PRIMARY KEY,
    description TEXT NOT NULL,
    is_assignable INTEGER NOT NULL DEFAULT 1 CHECK (is_assignable IN (0, 1))
);

CREATE TABLE site_permissions (
    permission_key TEXT PRIMARY KEY,
    description TEXT NOT NULL
);

CREATE TABLE site_role_inheritance (
    role_key TEXT NOT NULL REFERENCES site_roles(role_key) ON DELETE CASCADE,
    inherited_role_key TEXT NOT NULL REFERENCES site_roles(role_key) ON DELETE CASCADE,
    PRIMARY KEY (role_key, inherited_role_key),
    CHECK (role_key != inherited_role_key)
);

CREATE TABLE site_role_permissions (
    role_key TEXT NOT NULL REFERENCES site_roles(role_key) ON DELETE CASCADE,
    permission_key TEXT NOT NULL REFERENCES site_permissions(permission_key) ON DELETE CASCADE,
    PRIMARY KEY (role_key, permission_key)
);

CREATE TABLE site_account_roles (
    account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
    role_key TEXT NOT NULL REFERENCES site_roles(role_key) ON DELETE RESTRICT,
    granted_by_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    grant_source TEXT NOT NULL CHECK (grant_source IN ('system', 'bootstrap_secret', 'site_admin')),
    granted_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TEXT,
    PRIMARY KEY (account_id, role_key)
);

CREATE TABLE site_role_assignment_audit (
    id TEXT PRIMARY KEY,
    actor_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    target_account_id TEXT REFERENCES forum_accounts(id) ON DELETE SET NULL,
    role_key TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('grant', 'revoke')),
    grant_source TEXT NOT NULL CHECK (grant_source IN ('system', 'bootstrap_secret', 'site_admin')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

INSERT INTO site_roles (role_key, description, is_assignable) VALUES
    ('member', 'Conta padrão da plataforma', 0),
    ('moderator', 'Moderação de conteúdo público', 1),
    ('site_admin', 'Administração global da plataforma', 1);

INSERT INTO site_permissions (permission_key, description) VALUES
    ('forum.posts.create', 'Criar publicações públicas'),
    ('forum.posts.delete.own', 'Excluir publicações próprias'),
    ('forum.posts.delete.any', 'Moderar publicações públicas'),
    ('forum.comments.create', 'Criar comentários públicos'),
    ('forum.reports.create', 'Denunciar conteúdo público'),
    ('forum.reports.manage', 'Revisar denúncias de conteúdo'),
    ('forum.media.upload', 'Enviar mídia para publicações'),
    ('forum.media.read.own', 'Consultar mídia privada própria'),
    ('site.accounts.read', 'Consultar contas da plataforma'),
    ('site.accounts.delete', 'Excluir contas da plataforma'),
    ('site.roles.manage', 'Conceder e revogar papéis da plataforma'),
    ('site.settings.manage', 'Administrar configurações globais');

INSERT INTO site_role_inheritance (role_key, inherited_role_key) VALUES
    ('moderator', 'member'),
    ('site_admin', 'moderator');

INSERT INTO site_role_permissions (role_key, permission_key) VALUES
    ('member', 'forum.posts.create'),
    ('member', 'forum.posts.delete.own'),
    ('member', 'forum.comments.create'),
    ('member', 'forum.reports.create'),
    ('member', 'forum.media.upload'),
    ('member', 'forum.media.read.own'),
    ('moderator', 'forum.posts.delete.any'),
    ('moderator', 'forum.reports.manage'),
    ('site_admin', 'site.accounts.read'),
    ('site_admin', 'site.accounts.delete'),
    ('site_admin', 'site.roles.manage'),
    ('site_admin', 'site.settings.manage');

INSERT INTO site_account_roles (account_id, role_key, grant_source)
SELECT id, CASE role WHEN 'admin' THEN 'site_admin' ELSE 'member' END, 'system'
FROM forum_accounts;

DROP INDEX forum_accounts_role_created_at;
ALTER TABLE forum_accounts DROP COLUMN role;

CREATE INDEX site_account_roles_account_expiry
    ON site_account_roles (account_id, expires_at);
CREATE INDEX site_account_roles_role_expiry
    ON site_account_roles (role_key, expires_at);
CREATE INDEX site_role_assignment_audit_target_time
    ON site_role_assignment_audit (target_account_id, created_at);

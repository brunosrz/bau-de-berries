INSERT INTO site_permissions (permission_key, description)
VALUES ('forum.posts.update.own', 'Editar publicações próprias');

INSERT INTO site_role_permissions (role_key, permission_key)
VALUES ('member', 'forum.posts.update.own');

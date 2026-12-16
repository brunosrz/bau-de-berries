CREATE TABLE atproto_revoked_space_credentials (
 space_uri TEXT NOT NULL,
 audience TEXT NOT NULL,
 jti TEXT NOT NULL,
 expires_at INTEGER NOT NULL,
 PRIMARY KEY(space_uri,audience,jti)
);
CREATE INDEX atproto_revoked_space_credentials_expiry ON atproto_revoked_space_credentials(expires_at);

-- Delegation tokens are single-use at the space host.
CREATE TABLE atproto_space_delegations_used (
 issuer TEXT NOT NULL,
 jti TEXT NOT NULL,
 expires_at INTEGER NOT NULL,
 PRIMARY KEY(issuer,jti)
);
CREATE INDEX atproto_space_delegations_expiry ON atproto_space_delegations_used(expires_at);

CREATE TABLE atproto_phone_verification_cooldowns (
 phone_hash TEXT PRIMARY KEY,
 expires_at INTEGER NOT NULL
);

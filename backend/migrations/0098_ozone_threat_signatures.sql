-- Keyed, pseudonymous risk signals; raw IP addresses are never stored.
CREATE TABLE ozone_threat_signatures (
 account_id TEXT NOT NULL REFERENCES forum_accounts(id) ON DELETE CASCADE,
 property TEXT NOT NULL,
 value TEXT NOT NULL,
 observed_at INTEGER NOT NULL DEFAULT (unixepoch()),
 PRIMARY KEY(account_id,property,value)
);
CREATE INDEX ozone_threat_signature_lookup ON ozone_threat_signatures(value,property,account_id);
CREATE INDEX ozone_threat_signature_expiry ON ozone_threat_signatures(observed_at);

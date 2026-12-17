CREATE TABLE ozone_sets (
  name TEXT PRIMARY KEY,
  description TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE ozone_set_values (
  set_name TEXT NOT NULL REFERENCES ozone_sets(name) ON DELETE CASCADE,
  value TEXT NOT NULL,
  PRIMARY KEY(set_name,value)
);

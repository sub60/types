CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  referrer INTEGER,
  name_length INTEGER NOT NULL AS (length(name))
);

CREATE TABLE events (
  id INTEGER PRIMARY KEY,
  type TEXT NOT NULL,
  note TEXT
);

CREATE VIRTUAL TABLE users_fts USING fts5 (
  name,
  content = users,
  content_rowid = id
);

CREATE VIEW names AS SELECT id, name FROM users;

CREATE VIEW referrals AS
SELECT u.name, r.name AS referrer, u.id + 1 AS next_id
FROM users AS u LEFT JOIN users AS r ON r.id = u.referrer;

-- Without row numbers, so that nobody can see in which order messages came in.
CREATE TABLE messages (
  -- The random number of this one message, so that it isn't counted twice.
  once TEXT PRIMARY KEY,
  -- The week it came in, such as 2027-W01. Nothing here is more exact than that.
  week TEXT NOT NULL,
  kind TEXT NOT NULL,
  -- The whole message, as it was sent.
  body TEXT NOT NULL,
  -- 1 as long as a crash still has to go to Sentry.
  waits INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE INDEX by_week ON messages (week, kind);
CREATE INDEX waiting ON messages (waits) WHERE waits = 1;

-- What stays after three months, and what everybody can see.
CREATE TABLE sums (
  week TEXT NOT NULL,
  what TEXT NOT NULL,
  value TEXT NOT NULL,
  count INTEGER NOT NULL,
  PRIMARY KEY (week, what, value)
) STRICT, WITHOUT ROWID;

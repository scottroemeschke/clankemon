-- Bug reports and wishes that somebody wrote in the program and sent with a click. Nothing here comes by itself.
CREATE TABLE reports (
  -- The random number of this one report, so that it isn't saved twice.
  once TEXT PRIMARY KEY,
  -- Such as 2027-01-31. Nothing here is more exact than that.
  day TEXT NOT NULL,
  kind TEXT NOT NULL,
  version TEXT NOT NULL,
  build TEXT NOT NULL,
  system TEXT NOT NULL,
  text TEXT NOT NULL,
  -- The end of the log, if they left it in.
  details TEXT
) STRICT, WITHOUT ROWID;

CREATE INDEX by_day ON reports (day);

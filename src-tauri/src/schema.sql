CREATE TABLE jobs(
  id TEXT PRIMARY KEY,
  doc TEXT NOT NULL,
  plan TEXT,
  -- Cuts ticked off, by sheet.
  progress TEXT NOT NULL DEFAULT '{}',
  -- What finishing the job did to the stock room, so that it can be undone.
  finish TEXT,
  created TEXT NOT NULL,
  updated TEXT NOT NULL,
  deleted_at TEXT
);
CREATE TABLE things(
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  pos INTEGER NOT NULL,
  doc TEXT NOT NULL,
  deleted_at TEXT,
  PRIMARY KEY(kind, id)
);
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);

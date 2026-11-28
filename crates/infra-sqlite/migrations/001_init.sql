CREATE TABLE IF NOT EXISTS mistakes (
  id              TEXT PRIMARY KEY,
  subject         TEXT NOT NULL,
  title           TEXT NOT NULL,
  stem            TEXT NOT NULL,
  my_answer       TEXT NOT NULL DEFAULT '',
  correct_answer  TEXT NOT NULL DEFAULT '',
  analysis        TEXT NOT NULL DEFAULT '',
  error_kind      TEXT NOT NULL,
  difficulty      INTEGER NOT NULL CHECK (difficulty BETWEEN 1 AND 5),
  starred         INTEGER NOT NULL DEFAULT 0,
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tags (
  mistake_id TEXT NOT NULL REFERENCES mistakes(id) ON DELETE CASCADE,
  tag        TEXT NOT NULL,
  PRIMARY KEY (mistake_id, tag)
);

CREATE TABLE IF NOT EXISTS attachments (
  id         TEXT PRIMARY KEY,
  mistake_id TEXT NOT NULL REFERENCES mistakes(id) ON DELETE CASCADE,
  rel_path   TEXT NOT NULL,
  mime       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS review_state (
  mistake_id       TEXT PRIMARY KEY REFERENCES mistakes(id) ON DELETE CASCADE,
  phase            TEXT NOT NULL,
  ease_factor      REAL NOT NULL,
  interval_days    INTEGER NOT NULL,
  repetitions      INTEGER NOT NULL,
  lapses           INTEGER NOT NULL,
  due_at           TEXT NOT NULL,
  last_reviewed_at TEXT
);

CREATE TABLE IF NOT EXISTS review_logs (
  id          TEXT PRIMARY KEY,
  mistake_id  TEXT NOT NULL REFERENCES mistakes(id) ON DELETE CASCADE,
  graded_at   TEXT NOT NULL,
  grade       TEXT NOT NULL,
  correct     INTEGER NOT NULL,
  elapsed_ms  INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_review_due   ON review_state(due_at);
CREATE INDEX IF NOT EXISTS idx_logs_mistake ON review_logs(mistake_id, graded_at);
CREATE INDEX IF NOT EXISTS idx_tags_tag     ON tags(tag);

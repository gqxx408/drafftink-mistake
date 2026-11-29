-- OCR 增量：只追加，不改 mistakes 主表。raw_text 可能含姓名/学号，禁止写日志。
CREATE TABLE IF NOT EXISTS ocr_runs (
  id            TEXT PRIMARY KEY,
  attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
  engine        TEXT NOT NULL,
  lang          TEXT NOT NULL,
  raw_text      TEXT NOT NULL,
  blocks_json   TEXT NOT NULL,
  confidence    REAL NOT NULL,
  draft_json    TEXT,
  created_at    TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ocr_runs_attachment ON ocr_runs(attachment_id, created_at);

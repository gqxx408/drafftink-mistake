-- 账号与学期：数据归属维度。001 已有数据归入默认账号与默认学期。
CREATE TABLE IF NOT EXISTS accounts (
  id           TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS terms (
  id         TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  name       TEXT NOT NULL,
  start_date TEXT NOT NULL,
  end_date   TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

ALTER TABLE mistakes ADD COLUMN account_id TEXT NOT NULL DEFAULT '';
ALTER TABLE mistakes ADD COLUMN term_id    TEXT NOT NULL DEFAULT '';

-- 默认档案：迁移 001 阶段的历史数据，保留用户已有错题。
INSERT OR IGNORE INTO accounts (id, display_name, created_at)
VALUES ('00000000-0000-0000-0000-000000000001', '我的错题本', '2026-01-01T00:00:00Z');

INSERT OR IGNORE INTO terms (id, account_id, name, start_date, end_date, created_at)
VALUES ('00000000-0000-0000-0000-000000000002',
        '00000000-0000-0000-0000-000000000001',
        '2026 秋季学期', '2026-09-01', '2027-01-31', '2026-01-01T00:00:00Z');

UPDATE mistakes
   SET account_id = '00000000-0000-0000-0000-000000000001',
       term_id    = '00000000-0000-0000-0000-000000000002'
 WHERE account_id = '' OR term_id = '';

INSERT OR IGNORE INTO meta (key, value) VALUES
  ('active_account_id', '00000000-0000-0000-0000-000000000001'),
  ('active_term_id',    '00000000-0000-0000-0000-000000000002');

CREATE INDEX IF NOT EXISTS idx_mistakes_scope ON mistakes(account_id, term_id, created_at);
CREATE INDEX IF NOT EXISTS idx_terms_account  ON terms(account_id);

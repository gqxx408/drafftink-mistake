-- M2 知识点树：按账号/学期隔离；旧平铺 tag 自动迁移为根知识点并关联原错题。
CREATE TABLE IF NOT EXISTS knowledge_points (
  id          TEXT PRIMARY KEY,
  account_id  TEXT NOT NULL,
  term_id     TEXT NOT NULL,
  name        TEXT NOT NULL,
  parent_id   TEXT REFERENCES knowledge_points(id) ON DELETE CASCADE,
  sort_order  INTEGER NOT NULL DEFAULT 0
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_kp_scope_name_parent
  ON knowledge_points(account_id, term_id, name, COALESCE(parent_id, ''));
CREATE INDEX IF NOT EXISTS idx_kp_scope ON knowledge_points(account_id, term_id, sort_order, name);

CREATE TABLE IF NOT EXISTS mistake_knowledge_points (
  mistake_id TEXT NOT NULL REFERENCES mistakes(id) ON DELETE CASCADE,
  point_id   TEXT NOT NULL REFERENCES knowledge_points(id) ON DELETE CASCADE,
  PRIMARY KEY (mistake_id, point_id)
);
CREATE INDEX IF NOT EXISTS idx_mkp_point ON mistake_knowledge_points(point_id);

-- 旧 tag → 根知识点（幂等：唯一索引保证重复执行只保留一份）。
INSERT OR IGNORE INTO knowledge_points (id, account_id, term_id, name, parent_id, sort_order)
SELECT
  lower(printf('%s-%s-%s-%s-%s',
         substr(hex(randomblob(16)), 1, 8),
         substr(hex(randomblob(16)), 9, 4),
         substr(hex(randomblob(16)), 13, 4),
         substr(hex(randomblob(16)), 17, 4),
         substr(hex(randomblob(16)), 21, 12))),
  src.account_id, src.term_id, src.tag, NULL, 0
FROM (SELECT DISTINCT m.account_id, m.term_id, t.tag
      FROM tags t JOIN mistakes m ON m.id = t.mistake_id
      WHERE trim(t.tag) <> '' AND length(t.tag) <= 64) AS src;

INSERT OR IGNORE INTO mistake_knowledge_points (mistake_id, point_id)
SELECT m.id, kp.id
FROM tags t
JOIN mistakes m ON m.id = t.mistake_id
JOIN knowledge_points kp
  ON kp.account_id = m.account_id
 AND kp.term_id = m.term_id
 AND kp.name = t.tag
 AND kp.parent_id IS NULL;

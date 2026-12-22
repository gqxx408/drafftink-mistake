-- M1 客观判分：记录每条复习日志的判分来源。
-- 历史行默认 self，保持向后兼容。
ALTER TABLE review_logs ADD COLUMN grade_source TEXT NOT NULL DEFAULT 'self';

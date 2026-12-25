-- M5 FSRS-like 影子状态：不替换默认 SM-2 排期，仅持久化影子模型参数。
ALTER TABLE review_state ADD COLUMN fsrs_stability REAL NOT NULL DEFAULT 0;
ALTER TABLE review_state ADD COLUMN fsrs_difficulty REAL NOT NULL DEFAULT 5;
ALTER TABLE review_state ADD COLUMN fsrs_retrievability REAL NOT NULL DEFAULT 0;
ALTER TABLE review_state ADD COLUMN fsrs_interval_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE review_state ADD COLUMN fsrs_repetitions INTEGER NOT NULL DEFAULT 0;
ALTER TABLE review_state ADD COLUMN fsrs_lapses INTEGER NOT NULL DEFAULT 0;

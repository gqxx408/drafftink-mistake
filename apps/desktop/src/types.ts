// 与 Rust core 的 serde 字段一一对应；枚举值为 snake_case。

export type Subject = 'math' | 'chinese' | 'english' | 'physics' | 'chemistry' | 'biology' | 'other'
export type ErrorKind = 'careless' | 'concept_gap' | 'calculation' | 'misread' | 'unknown'
export type Phase = 'new' | 'learning' | 'reviewing' | 'mastered' | 'lapsed'
export type Grade = 'again' | 'hard' | 'good' | 'easy'
export type GradeSource = 'self' | 'objective' | 'overridden'

export interface AnswerVerdictDto {
  correct: boolean
  confidence: number
  reason: string
  kind: 'auto' | 'numeric' | 'latex' | 'text'
  normalized_expected: string
  normalized_actual: string
}

export interface Account {
  id: string
  display_name: string
  created_at: string
}

export interface Term {
  id: string
  account_id: string
  name: string
  start_date: string
  end_date: string
  created_at: string
}

export interface AccountContext {
  account: Account
  term: Term
  terms: Term[]
  accounts: Account[]
}

export interface TermInput {
  name: string
  start_date: string
  end_date: string
}

export interface Attachment {
  id: string
  rel_path: string
  mime: string
}

export interface Mistake {
  id: string
  subject: Subject
  title: string
  stem: string
  my_answer: string
  correct_answer: string
  analysis: string
  error_kind: ErrorKind
  difficulty: number
  tags: string[]
  knowledge_point_ids?: string[]
  attachments: Attachment[]
  starred: boolean
  created_at: string
  updated_at: string
}

export interface ShadowCompareDto {
  reviews: number
  calibrated_reviews: number
  fsrs_brier: number
  fsrs_calibrated_accuracy: number
  actual_accuracy: number
  target_retention: number
  recommendation: string
}

export interface PersonalReportDto {
  account_name: string
  term_name: string
  generated_at: string
  total_mistakes: number
  new_mistakes: number
  mastered: number
  due_today: number
  review_count: number
  correct_count: number
  accuracy: number
  by_subject: CountItemDto[]
  by_error_kind: CountItemDto[]
  weak_knowledge_points: KnowledgePointStatDto[]
  weekly: MasteryPoint[]
  suggestions: string[]
}

export interface CountItemDto {
  key: string
  label: string
  count: number
}

export interface KnowledgePointDto {
  id: string
  name: string
  parent_id: string | null
  sort_order: number
}

export interface KnowledgePointStatDto {
  point: KnowledgePointDto
  count: number
  mastered: number
  rate: number
}

export interface MistakeInput {
  subject: Subject
  title: string
  stem: string
  my_answer: string
  correct_answer: string
  analysis: string
  error_kind: ErrorKind
  difficulty: number
  tags: string[]
  knowledge_point_ids?: string[]
}

export interface PendingImage {
  mime: string
  bytes: number[]
}

export interface DraftFieldDto {
  value: string
  source: 'ocr' | 'user' | 'empty'
  confidence: number
  needs_review: boolean
}

export interface OcrDraftDto {
  attachment_id: string
  title: DraftFieldDto
  stem: DraftFieldDto
  my_answer: DraftFieldDto
  correct_answer: DraftFieldDto
  analysis: DraftFieldDto
  subject_hint: string | null
  tag_hints: string[]
  formula_slots: { block_index: number; snippet: string; placeholder: string }[]
  overall_confidence: number
  warnings: string[]
}

export interface MistakeFilter {
  subject: Subject | null
  tag: string | null
  knowledge_point_id?: string | null
  starred_only: boolean
  keyword: string | null
}

export interface ReviewState {
  mistake_id: string
  phase: Phase
  ease_factor: number
  interval_days: number
  repetitions: number
  lapses: number
  due_at: string
  last_reviewed_at: string | null
}

export interface ReviewLog {
  id: string
  mistake_id: string
  graded_at: string
  grade: Grade
  correct: boolean
  elapsed_ms: number
}

export interface MistakeBrief {
  mistake: Mistake
  state: ReviewState
}

export interface MistakeDetail {
  mistake: Mistake
  state: ReviewState
  history: ReviewLog[]
}

export interface CountItem {
  key: string
  label: string
  count: number
}

export interface TagStat {
  tag: string
  count: number
  mastered: number
  rate: number
}

export interface MasteryPoint {
  week: string
  reviews: number
  correct: number
  rate: number
}

export interface StatsDto {
  total: number
  due_today: number
  mastered: number
  by_subject: CountItem[]
  by_error_kind: CountItem[]
  weak_tags_top10: TagStat[]
  mastery_series: MasteryPoint[]
}

export interface StatsRange {
  from: string
  to: string
}

export interface AppFailure {
  code: 'NOT_FOUND' | 'VALIDATION' | 'DATABASE' | 'IO' | string
  message: string
}

export const SUBJECTS: { k: Subject; n: string; color: string }[] = [
  { k: 'math', n: '数学', color: '#5b5bd6' },
  { k: 'chinese', n: '语文', color: '#e05c5c' },
  { k: 'english', n: '英语', color: '#3b8fd9' },
  { k: 'physics', n: '物理', color: '#16a97a' },
  { k: 'chemistry', n: '化学', color: '#e39b32' },
  { k: 'biology', n: '生物', color: '#9b6fd6' },
  { k: 'other', n: '其他', color: '#9aa3b5' },
]

export const KINDS: { k: ErrorKind; n: string }[] = [
  { k: 'careless', n: '粗心' },
  { k: 'concept_gap', n: '概念不清' },
  { k: 'calculation', n: '计算错误' },
  { k: 'misread', n: '审题失误' },
  { k: 'unknown', n: '未归类' },
]

export const PHASES: { k: Phase; n: string }[] = [
  { k: 'new', n: '新题' },
  { k: 'learning', n: '学习中' },
  { k: 'reviewing', n: '复习中' },
  { k: 'mastered', n: '已掌握' },
  { k: 'lapsed', n: '已遗忘' },
]

export const GRADES: { key: Grade; label: string; interval: string }[] = [
  { key: 'again', label: '又错了', interval: '10 分钟后' },
  { key: 'hard', label: '有点难', interval: '1 天后' },
  { key: 'good', label: '掌握了', interval: '3 天后' },
  { key: 'easy', label: '太简单', interval: '7 天后' },
]

export const SUBJECT_LABELS: Record<Subject, string> = Object.fromEntries(
  SUBJECTS.map((s) => [s.k, s.n]),
) as Record<Subject, string>

export const ERROR_LABELS: Record<ErrorKind, string> = Object.fromEntries(
  KINDS.map((k) => [k.k, k.n]),
) as Record<ErrorKind, string>

export const PHASE_LABELS: Record<Phase, string> = Object.fromEntries(
  PHASES.map((p) => [p.k, p.n]),
) as Record<Phase, string>

export const GRADE_LABELS: Record<Grade, string> = Object.fromEntries(
  GRADES.map((g) => [g.key, g.label]),
) as Record<Grade, string>

export function subjectColor(key: string): string {
  return SUBJECTS.find((s) => s.k === key)?.color ?? '#9aa3b5'
}

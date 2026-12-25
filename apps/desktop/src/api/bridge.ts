import { invoke } from '@tauri-apps/api/core'
import type {
  Account, AccountContext, AppFailure, Grade, GradeSource, KnowledgePointDto, KnowledgePointStatDto,
  Mistake, MistakeBrief, MistakeDetail, PersonalReportDto, ShadowCompareDto,
  MistakeFilter, MistakeInput, PendingImage, ReviewState, StatsDto, StatsRange, Term, TermInput,
} from '../types'

function normalize(error: unknown): AppFailure {
  if (error && typeof error === 'object' && 'code' in error) {
    return error as AppFailure
  }
  if (error instanceof Error) return { code: 'IO', message: error.message }
  return { code: 'IO', message: String(error) }
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (error) {
    throw normalize(error)
  }
}

export const api = {
  // 账号与学期
  context: () => call<AccountContext>('get_context'),
  createAccount: (name: string) => call<Account>('create_account', { name }),
  renameAccount: (id: string, name: string) => call<void>('rename_account', { id, name }),
  deleteAccount: (id: string) => call<void>('delete_account', { id }),
  listAccountTerms: (accountId: string) => call<Term[]>('list_account_terms', { accountId }),
  createTerm: (input: TermInput) => call<Term>('create_term', { input }),
  updateTerm: (id: string, input: TermInput) => call<Term>('update_term', { id, input }),
  deleteTerm: (id: string) => call<void>('delete_term', { id }),
  switchContext: (accountId: string, termId: string) =>
    call<AccountContext>('switch_context', { accountId, termId }),

  due: () => call<Mistake[]>('list_due'),
  list: () => call<Mistake[]>('list_mistakes'),
  briefs: (filter: MistakeFilter) => call<MistakeBrief[]>('list_briefs', { filter }),
  detail: (id: string) => call<MistakeDetail>('get_detail', { id }),
  create: (input: MistakeInput, images: PendingImage[] = []) =>
    call<Mistake>('create_mistake', { input, images }),
  update: (id: string, input: MistakeInput) => call<Mistake>('update_mistake', { id, input }),
  remove: (id: string) => call<void>('delete_mistake', { id }),
  star: (id: string, starred: boolean) => call<void>('set_starred', { id, starred }),
  reviewState: (id: string) => call<ReviewState>('get_review_state', { id }),
  review: (mistakeId: string, grade: Grade, elapsedMs: number) =>
    call<ReviewState>('submit_review', { mistakeId, grade, elapsedMs }),
  reviewWithSource: (mistakeId: string, grade: Grade, elapsedMs: number, source: GradeSource) =>
    call<ReviewState>('submit_review_with_source', { mistakeId, grade, elapsedMs, source }),
  judgeAnswer: (expected: string, actual: string) =>
    call<string>('judge_answer', { expected, actual }),
  stats: (range: StatsRange) => call<StatsDto>('get_stats', { range }),
  exportData: (format: 'json' | 'csv') => call<string>('export_data', { format }),
  exportTo: (format: 'json' | 'csv', target: string) =>
    call<void>('export_to', { format, target }),
  readAttachment: (relPath: string) => call<number[]>('read_attachment', { relPath }),
  addImages: (id: string, images: PendingImage[]) =>
    call<Mistake>('add_images', { id, images }),
  backup: (target: string) => call<void>('backup_db', { target }),

  /** PP-FormulaNet-S 配套 LaTeX 归一化（与 Python v3 版逐条对齐）。 */
  normalizeLatex: (latex: string) => call<string>('normalize_latex', { latex }),
}

/** OCR 增量：识别引擎在宿主，core 只解析与记录。 */
export interface ImportPreviewDto {
  total: number
  new_count: number
  duplicate_count: number
  exact_count: number
  likely_count: number
  candidates: {
    existing_id: string
    existing_title: string
    incoming_title: string
    kind: 'exact' | 'likely'
    similarity: number
  }[]
}

export interface ImportResultDto {
  inserted: number
  updated: number
  skipped: number
  knowledge_points_added: number
  duplicates: ImportPreviewDto['candidates']
}

export const reportApi = {
  personal: () =>
    call<string>('personal_report').then((s) => JSON.parse(s) as PersonalReportDto),
  exportPdf: (target: string) => call<void>('export_report_pdf', { target }),
  shadowCompare: () =>
    call<string>('shadow_compare').then((s) => JSON.parse(s) as ShadowCompareDto),
}

export const importApi = {
  preview: (content: string, format: 'json' | 'csv') =>
    call<string>('import_preview', { content, format }).then((s) => JSON.parse(s) as ImportPreviewDto),
  apply: (content: string, format: 'json' | 'csv', policy: 'skip' | 'merge' | 'replace') =>
    call<string>('apply_import', { content, format, policy }).then((s) => JSON.parse(s) as ImportResultDto),
}

export const knowledgeApi = {
  list: () => call<string>('list_knowledge_points').then((s) => JSON.parse(s) as KnowledgePointDto[]),
  stats: () =>
    call<string>('knowledge_point_stats').then((s) => JSON.parse(s) as KnowledgePointStatDto[]),
  create: (input: { name: string; parent_id: string | null; sort_order?: number }) =>
    call<string>('create_knowledge_point', { inputJson: JSON.stringify(input) }).then(
      (s) => JSON.parse(s) as KnowledgePointDto,
    ),
  update: (id: string, input: { name: string; parent_id: string | null; sort_order?: number }) =>
    call<string>('update_knowledge_point', { id, inputJson: JSON.stringify(input) }).then(
      (s) => JSON.parse(s) as KnowledgePointDto,
    ),
  remove: (id: string) => call<void>('delete_knowledge_point', { id }),
  setMistakePoints: (id: string, pointIds: string[]) =>
    call<void>('set_mistake_knowledge_points', { id, pointIds }),
}

export const ocrApi = {
  selfCheck: () => call<void>('ocr_self_check'),
  parse: (payloadJson: string) => call<string>('parse_ocr_draft', { payloadJson }),
  appendRun: (runJson: string) => call<void>('append_ocr_run', { runJson }),
  recognize: (attachmentId: string, lang?: string) =>
    call<string>('ocr_image', { attachmentId, lang: lang ?? 'chi_sim+eng' }),
  recognizePending: (image: PendingImage, lang?: string) =>
    call<string>('ocr_pending_image', { image, lang: lang ?? 'chi_sim+eng' }),
  rerun: (attachmentId: string, lang?: string) =>
    call<string>('rerun_ocr', { attachmentId, lang: lang ?? 'chi_sim+eng' }),
}

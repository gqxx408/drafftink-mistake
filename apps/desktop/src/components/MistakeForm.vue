<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import FormulaEditor from './FormulaEditor.vue'
import FormulaKeyboard from './FormulaKeyboard.vue'
import KnowledgePointTree from './KnowledgePointTree.vue'
import type { AppFailure, KnowledgePointDto, Mistake, MistakeInput, OcrDraftDto, PendingImage } from '../types'
import { KINDS, SUBJECTS } from '../types'
import { knowledgeApi, ocrApi } from '../api/bridge'
import { insertMathSnippet, nextPlaceholder } from '../utils/mathKeyboard'
import { renderRichText } from '../utils/markdown'

const props = defineProps<{ initial?: Mistake | null; submitting?: boolean }>()
const emit = defineEmits<{
  submit: [input: MistakeInput, images: PendingImage[]]
  inputChange: [input: MistakeInput]
}>()

function blank(): MistakeInput {
  return {
    subject: 'math', title: '', stem: '', my_answer: '', correct_answer: '',
    analysis: '', error_kind: 'unknown', difficulty: 3, tags: [], knowledge_point_ids: [],
  }
}

const form = reactive<MistakeInput>(blank())
const tagDraft = ref('')
const images = ref<PendingImage[]>([])
const previews = ref<string[]>([])
const knowledgePoints = ref<KnowledgePointDto[]>([])
type OcrPhase = 'idle' | 'recognizing' | 'review' | 'failed'
const ocrPhase = ref<OcrPhase>('idle')
const ocrDraft = ref<OcrDraftDto | null>(null)
const ocrRawText = ref('')
const ocrError = ref('')
let ocrRequestId = 0

type MathField = 'title' | 'stem' | 'my_answer' | 'correct_answer' | 'analysis'
const mathFields: { key: MathField; label: string }[] = [
  { key: 'title', label: '题目名称' },
  { key: 'stem', label: '题干' },
  { key: 'my_answer', label: '我的答案' },
  { key: 'correct_answer', label: '正确答案' },
  { key: 'analysis', label: '解析 / 反思' },
]
const activeMathField = ref<MathField>('stem')
const formulaMode = ref<'visual' | 'source'>('visual')
const structuredEditor = ref<{ insertTemplate: (template: string) => void } | null>(null)
const fieldEls: Record<MathField, HTMLInputElement | HTMLTextAreaElement | null> = {
  title: null, stem: null, my_answer: null, correct_answer: null, analysis: null,
}
const mathPreview = computed(() => renderRichText(form[activeMathField.value] || '公式预览…', true))
const stemPreview = computed(() => renderRichText(form.stem || '题干渲染预览…', true))

watch(() => props.initial, (m) => {
  Object.assign(form, m ? {
    subject: m.subject, title: m.title, stem: m.stem, my_answer: m.my_answer,
    correct_answer: m.correct_answer,     analysis: m.analysis, error_kind: m.error_kind,
    difficulty: m.difficulty, tags: [...m.tags],
    knowledge_point_ids: [...(m.knowledge_point_ids ?? [])],
  } : blank())
  tagDraft.value = ''
  images.value = []
  previews.value = []
  clearOcr()
}, { immediate: true })

watch(form, () => emit('inputChange', { ...form }), { deep: true })

async function reloadKnowledge() {
  try { knowledgePoints.value = await knowledgeApi.list() } catch { knowledgePoints.value = [] }
}
reloadKnowledge()

async function createKnowledge(name: string, parentId: string | null) {
  try { await knowledgeApi.create({ name, parent_id: parentId }); await reloadKnowledge() } catch { /* 忽略重复或非法父节点 */ }
}
async function removeKnowledge(id: string) {
  try { await knowledgeApi.remove(id); form.knowledge_point_ids = form.knowledge_point_ids?.filter((x) => x !== id) ?? []; await reloadKnowledge() } catch { /* 忽略 */ }
}
async function renameKnowledge(id: string, name: string) {
  const node = knowledgePoints.value.find((n) => n.id === id)
  if (!node) return
  try { await knowledgeApi.update(id, { name, parent_id: node.parent_id, sort_order: node.sort_order }); await reloadKnowledge() } catch { /* 忽略 */ }
}


function addTag() {
  const t = tagDraft.value.trim()
  if (t && !form.tags.includes(t)) form.tags.push(t)
  tagDraft.value = ''
}
function insertFormula(text: string) { form.stem += text }

function setFieldRef(key: MathField) {
  return (el: unknown) => {
    fieldEls[key] = (el as HTMLInputElement | HTMLTextAreaElement | null)
  }
}
function focusField(key: MathField) { activeMathField.value = key }
async function applyInsertion(key: MathField, result: { text: string; selectionStart: number; selectionEnd: number }) {
  form[key] = result.text
  await nextTick()
  const el = fieldEls[key]
  if (el) {
    el.focus()
    el.setSelectionRange(result.selectionStart, result.selectionEnd)
  }
}
function onMathInsert(template: string) {
  const key = activeMathField.value
  if (key === 'stem' && formulaMode.value === 'visual') {
    structuredEditor.value?.insertTemplate(template)
    return
  }
  const el = fieldEls[key]
  const text = form[key] || ''
  const start = el?.selectionStart ?? text.length
  const end = el?.selectionEnd ?? start
  applyInsertion(key, insertMathSnippet(text, start, end, template))
}
function onNextPlaceholder() {
  const key = activeMathField.value
  const el = fieldEls[key]
  const text = form[key] || ''
  const caret = el?.selectionEnd ?? text.length
  const result = nextPlaceholder(text, caret)
  if (result) applyInsertion(key, result)
}
function clearOcr() {
  ocrRequestId += 1
  ocrPhase.value = 'idle'
  ocrDraft.value = null
  ocrRawText.value = ''
  ocrError.value = ''
}

function ocrNeedsReview(key: 'title' | 'stem' | 'analysis'): boolean {
  return ocrDraft.value?.[key]?.needs_review ?? false
}

function ocrConfidence(key: 'title' | 'stem' | 'analysis'): number | null {
  const field = ocrDraft.value?.[key]
  if (!field || field.source !== 'ocr') return null
  return field.confidence
}

function applyOcrDraft(draft: OcrDraftDto, rawText: string) {
  ocrDraft.value = draft
  ocrRawText.value = rawText
  ocrError.value = ''
  if (draft.title.value) form.title = draft.title.value
  if (draft.stem.value) form.stem = draft.stem.value
  if (draft.analysis.value) form.analysis = draft.analysis.value
  const low = draft.overall_confidence < 0.6 || draft.warnings.includes('low_confidence')
  ocrPhase.value = low ? 'failed' : 'review'
  if (low) ocrError.value = '识别置信度较低，已保留原文供对照。请核对原图后手动填写，或重拍一张。'
}

function ocrFailureMessage(e: unknown): string {
  const code = e && typeof e === 'object' && 'code' in e
    ? String((e as AppFailure).code)
    : ''
  const detail = e && typeof e === 'object' && 'message' in e
    ? String((e as AppFailure).message)
    : ''
  if (code === 'OCR_ENGINE_UNAVAILABLE') {
    return '当前桌面包未包含 OCR 引擎。请安装带 OCR 的发布包，或运行 npm run tauri:build:ocr 后重试。原图仍可手动录入。'
  }
  if (code === 'OCR_MODEL_NOT_PACKED') {
    return `OCR 模型未打包：${detail}。请先运行 bash scripts/download-ocr-models.sh，再重新构建桌面端。`
  }
  if (code === 'VALIDATION') return `图片数据无效：${detail}`
  return `识别未完成：${detail || '请稍后重试或手动录入。'}`
}

async function runOcr() {
  const image = images.value[0]
  if (!image) {
    ocrPhase.value = 'failed'
    ocrError.value = '请先选择一张题目图片。'
    return
  }
  const requestId = ++ocrRequestId
  ocrPhase.value = 'recognizing'
  ocrError.value = ''
  try {
    await ocrApi.selfCheck()
    if (requestId !== ocrRequestId) return
    const payloadJson = await ocrApi.recognizePending(image)
    if (requestId !== ocrRequestId) return
    const draftJson = await ocrApi.parse(payloadJson)
    if (requestId !== ocrRequestId) return
    const payload = JSON.parse(payloadJson) as { raw_text?: string }
    applyOcrDraft(JSON.parse(draftJson) as OcrDraftDto, payload.raw_text ?? '')
  } catch (e) {
    if (requestId !== ocrRequestId) return
    ocrPhase.value = 'failed'
    ocrDraft.value = null
    ocrError.value = ocrFailureMessage(e)
  }
}

function reset() {
  Object.assign(form, blank())
  images.value = []
  previews.value = []
  tagDraft.value = ''
  clearOcr()
}

async function onFiles(event: Event) {
  const input = event.target as HTMLInputElement
  for (const file of Array.from(input.files ?? [])) {
    const bytes = Array.from(new Uint8Array(await file.arrayBuffer()))
    images.value.push({ mime: file.type || 'image/png', bytes })
    previews.value.push(URL.createObjectURL(file))
  }
  input.value = ''
}

function submit() { emit('submit', { ...form }, images.value) }
</script>

<template>
  <div class="card form-card">
    <div class="form-title"><AppIcon name="i-plus" /> 新建错题</div>
    <div class="fgrid">
      <div class="fitem">
        <label>学科<span class="req">*</span></label>
        <select v-model="form.subject" class="inp">
          <option v-for="s in SUBJECTS" :key="s.k" :value="s.k">{{ s.n }}</option>
        </select>
      </div>
      <div class="fitem">
        <label>错因类型<span class="req">*</span></label>
        <select v-model="form.error_kind" class="inp">
          <option v-for="k in KINDS" :key="k.k" :value="k.k">{{ k.n }}</option>
        </select>
      </div>
      <div class="fitem full">
        <label>题目名称<span class="req">*</span></label>
        <input :ref="setFieldRef('title')" v-model="form.title" class="inp" :class="{ 'ocr-review-field': ocrNeedsReview('title') }" placeholder="例：一元一次方程去分母" maxlength="80" @focus="focusField('title')">
      </div>
      <div class="fitem full">
        <label>
          题干<span class="req">*</span>
          <span class="formula-mode-switch">
            <button :class="{ on: formulaMode === 'visual' }" @click="formulaMode = 'visual'">二维编辑</button>
            <button :class="{ on: formulaMode === 'source' }" @click="formulaMode = 'source'">LaTeX 源码</button>
          </span>
        </label>
        <FormulaEditor
          v-if="formulaMode === 'visual'"
          ref="structuredEditor"
          :model-value="form.stem"
          :class="{ 'ocr-review-field': ocrNeedsReview('stem') }"
          placeholder="输入题干，点击“分式/根式”插入二维公式…"
          @update:model-value="form.stem = $event"
          @focus="focusField('stem')"
        />
        <textarea
          v-else
          :ref="setFieldRef('stem')"
          v-model="form.stem"
          class="inp"
          placeholder="粘贴或输入 LaTeX 源码，使用 $...$ 包裹公式…"
          @focus="focusField('stem')"
        />
        <div class="stem-render-preview">
          <span class="preview-tag">学生看到的效果</span>
          <div class="stem-render-body" v-html="stemPreview" />
        </div>
        <div style="display: flex; gap: 6px; margin-top: 2px">
          <button class="btn btn-outline sm" @click="insertFormula('$x^2$')">插入公式</button>
          <button class="btn btn-outline sm" @click="insertFormula('◆')">插入图形标记</button>
          <button class="btn btn-outline sm" @click="form.stem = ''">清空</button>
        </div>
      </div>
      <div class="fitem"><label>我的答案</label><input :ref="setFieldRef('my_answer')" v-model="form.my_answer" class="inp" placeholder="当时写错的答案" @focus="focusField('my_answer')"></div>
      <div class="fitem"><label>正确答案</label><input :ref="setFieldRef('correct_answer')" v-model="form.correct_answer" class="inp" placeholder="标准答案" @focus="focusField('correct_answer')"></div>
      <div class="fitem full">
        <label>解析 / 反思</label>
        <textarea :ref="setFieldRef('analysis')" v-model="form.analysis" class="inp" :class="{ 'ocr-review-field': ocrNeedsReview('analysis') }" style="min-height: 70px" placeholder="错在哪一步？下次注意什么？" @focus="focusField('analysis')" />
      </div>
      <div class="fitem full">
        <label>公式输入</label>
        <FormulaKeyboard @insert="onMathInsert" @next="onNextPlaceholder" />
        <div class="math-preview-line">
          <span>当前字段：{{ mathFields.find((f) => f.key === activeMathField)?.label }}</span>
          <span class="math-preview" v-html="mathPreview" />
        </div>
      </div>
      <div class="fitem">
        <label>难度</label>
        <div class="star-pick">
          <button v-for="n in 5" :key="n" :class="{ on: n <= form.difficulty }"
            @click="form.difficulty = n">
            <AppIcon name="i-star" />
          </button>
          <span class="hintline" style="margin-left: 6px">{{ form.difficulty }} / 5</span>
        </div>
      </div>
      <div class="fitem">
        <label>错因快捷标记</label>
        <div class="seg">
          <button v-for="k in KINDS.slice(0, 4)" :key="k.k" class="seg-btn"
            :class="{ on: form.error_kind === k.k }" @click="form.error_kind = k.k">{{ k.n }}</button>
        </div>
      </div>
      <div class="fitem full">
        <label>知识点标签</label>
        <div class="tag-input-wrap">
          <span v-for="(t, i) in form.tags" :key="t" class="tag-pill">
            {{ t }}<button @click="form.tags.splice(i, 1)"><AppIcon name="i-x" size="sm" /></button>
          </span>
          <input v-model="tagDraft" placeholder="输入后回车添加" @keyup.enter="addTag">
        </div>
        <span class="hintline">回车添加多个标签，用于薄弱知识点统计</span>
      </div>
      <div class="fitem full">
        <label>知识点树</label>
        <KnowledgePointTree :nodes="knowledgePoints" :model-value="form.knowledge_point_ids ?? []"
          manageable compact
          @update="form.knowledge_point_ids = $event"
          @refresh="reloadKnowledge"
          @create="createKnowledge"
          @remove="removeKnowledge"
          @rename="renameKnowledge" />
      </div>
      <div class="fitem full">
        <label>图片附件 · OCR 预填</label>
        <label class="dropzone">
          <input type="file" accept="image/*" multiple hidden @change="onFiles">
          <AppIcon name="i-image" />
          <div>点击选择题目截图</div>
          <div style="font-size: 10.5px; margin-top: 3px">文件存于 app_data_dir/blobs/，DB 仅存相对路径</div>
        </label>
        <div v-if="previews.length" style="display: flex; gap: 8px; margin-top: 8px; flex-wrap: wrap">
          <img v-for="(src, i) in previews" :key="i" :src="src" alt="附件预览"
            style="width: 64px; height: 64px; object-fit: cover; border-radius: 8px">
        </div>
        <div class="ocr-bar">
          <button class="btn btn-outline sm" :disabled="ocrPhase === 'recognizing' || images.length === 0" @click="runOcr">
            {{ ocrPhase === 'recognizing' ? '识别中…（可取消）' : '识别第一张并预填' }}
          </button>
          <span class="hintline">只预填题干与解析；我的答案 / 正确答案永远留空</span>
        </div>

        <div v-if="ocrPhase === 'recognizing'" class="ocr-card">
          <span class="ocr-dot" /> 正在本机识别…可取消，结果不会直接写库。
          <button class="btn btn-ghost sm" style="margin-left: 8px" @click="clearOcr">取消识别</button>
        </div>

        <div v-else-if="ocrPhase === 'review' && ocrDraft" class="ocr-card review">
          <div class="ocr-head">
            <span class="ocr-tag">校对态</span>
            <span>整体置信度 {{ Math.round(ocrDraft.overall_confidence * 100) }}%</span>
            <span v-if="ocrDraft.warnings.includes('formula_detected')" class="ocr-warn">检测到公式 · 用下方二维编辑器补全 $□$</span>
            <span v-if="ocrDraft.warnings.includes('multi_question_suspected')" class="ocr-warn">疑似整页多题 · 一次只录一道</span>
          </div>
          <div class="ocr-fields">
            <span v-for="key in ['title', 'stem', 'analysis'] as const" :key="key">
              {{ { title: '题目名称', stem: '题干', analysis: '解析' }[key] }}
              <b v-if="ocrConfidence(key) !== null">{{ Math.round((ocrConfidence(key) ?? 0) * 100) }}%</b>
              <em v-if="ocrNeedsReview(key)">请重点核对</em>
            </span>
          </div>
          <div v-if="ocrRawText" class="ocr-raw"><b>OCR 原文</b><pre>{{ ocrRawText }}</pre></div>
          <button class="btn btn-ghost sm" @click="clearOcr">清除预填结果</button>
        </div>

        <div v-else-if="ocrPhase === 'failed'" class="ocr-card failed">
          <div>{{ ocrError }}</div>
          <pre v-if="ocrRawText">{{ ocrRawText }}</pre>
          <button class="btn btn-ghost sm" @click="clearOcr">改用手动录入</button>
        </div>
      </div>
    </div>
    <div class="form-foot">
      <button class="btn btn-primary" :disabled="submitting" @click="submit">
        <AppIcon name="i-check" size="sm" /> 保存并加入复习队列
      </button>
      <button class="btn btn-ghost" @click="reset">重置</button>
    </div>
  </div>
</template>

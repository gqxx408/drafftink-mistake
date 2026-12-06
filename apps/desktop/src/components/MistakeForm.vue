<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import FormulaEditor from './FormulaEditor.vue'
import FormulaKeyboard from './FormulaKeyboard.vue'
import type { Mistake, MistakeInput, PendingImage } from '../types'
import { KINDS, SUBJECTS } from '../types'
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
    analysis: '', error_kind: 'unknown', difficulty: 3, tags: [],
  }
}

const form = reactive<MistakeInput>(blank())
const tagDraft = ref('')
const images = ref<PendingImage[]>([])
const previews = ref<string[]>([])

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
    correct_answer: m.correct_answer, analysis: m.analysis, error_kind: m.error_kind,
    difficulty: m.difficulty, tags: [...m.tags],
  } : blank())
  tagDraft.value = ''
  images.value = []
  previews.value = []
}, { immediate: true })

watch(form, () => emit('inputChange', { ...form }), { deep: true })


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
function reset() {
  Object.assign(form, blank())
  images.value = []
  previews.value = []
  tagDraft.value = ''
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
        <input :ref="setFieldRef('title')" v-model="form.title" class="inp" placeholder="例：一元一次方程去分母" maxlength="80" @focus="focusField('title')">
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
        <textarea :ref="setFieldRef('analysis')" v-model="form.analysis" class="inp" style="min-height: 70px" placeholder="错在哪一步？下次注意什么？" @focus="focusField('analysis')" />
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
        <label>图片附件</label>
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

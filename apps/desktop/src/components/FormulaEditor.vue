<script setup lang="ts">
import { ref, watch } from 'vue'
import FormulaNodeEditor from './FormulaNodeEditor.vue'
import {
  bigOpNode,
  delimNode,
  fracNode,
  matrixNode,
  nodeFromTemplate,
  parseDocument,
  scriptNode,
  serializeDocument,
  sqrtNode,
  textNode,
  type DelimKind,
  type DocumentSegment,
  type FormulaNode,
} from '../utils/formulaAst'

const props = defineProps<{ modelValue: string; placeholder?: string }>()
const emit = defineEmits<{
  'update:modelValue': [value: string]
  focus: []
}>()

const segments = ref<DocumentSegment[]>(parseDocument(props.modelValue))
const activeTextIndex = ref(-1)
const caret = ref(0)
const textEls: Record<string, HTMLTextAreaElement | null> = {}

watch(() => props.modelValue, (value) => {
  if (serializeDocument(segments.value) !== value) {
    segments.value = parseDocument(value)
  }
})

function setTextRef(id: string) {
  return (el: unknown) => {
    if (el) textEls[id] = el as HTMLTextAreaElement
    else delete textEls[id]
  }
}

function syncCaret(index: number, event: Event) {
  const el = event.target as HTMLTextAreaElement
  activeTextIndex.value = index
  caret.value = el.selectionStart ?? el.value.length
  emit('focus')
}

function commit() {
  emit('update:modelValue', serializeDocument(segments.value))
}

function updateText(index: number, value: string) {
  const segment = segments.value[index]
  if (segment?.kind !== 'text') return
  segment.value = value
  commit()
}

function rows(value: string): number {
  return Math.max(1, Math.min(value.split('\n').length, 6))
}

function textWidth(value: string): string {
  const chars = Math.max(8, Math.min(value.length + 2, 70))
  return `${chars}ch`
}

function insertMathNodes(nodes: FormulaNode[]) {
  let index = activeTextIndex.value
  if (index < 0 || segments.value[index]?.kind !== 'text') {
    index = segments.value.map((s) => s.kind).lastIndexOf('text')
  }
  if (index < 0) {
    segments.value.push({ id: `t-${Date.now()}`, kind: 'text', value: '' })
    index = segments.value.length - 1
  }
  const segment = segments.value[index] as Extract<DocumentSegment, { kind: 'text' }>
  const pos = Math.min(caret.value, segment.value.length)
  const before = segment.value.slice(0, pos)
  const after = segment.value.slice(pos)
  const next: DocumentSegment[] = [...segments.value]
  next.splice(index, 1,
    { id: `t-b-${Date.now()}`, kind: 'text', value: before },
    { id: `m-${Date.now()}`, kind: 'math', nodes },
    { id: `t-a-${Date.now()}`, kind: 'text', value: after },
  )
  segments.value = next
  commit()
  caret.value = 0
  activeTextIndex.value = index + 2
}

function insertFormula(kind: string) {
  const nodes: FormulaNode[] = kind === 'frac'
    ? [fracNode()]
    : kind === 'sqrt'
      ? [sqrtNode()]
      : kind === 'sqrt-index'
        ? [sqrtNode(true)]
        : kind === 'sup' || kind === 'sub'
          ? [scriptNode(kind)]
          : kind === 'paren' || kind === 'bracket' || kind === 'brace' || kind === 'bar'
            ? [delimNode(kind as DelimKind)]
            : kind === 'matrix'
              ? [matrixNode()]
              : kind === 'sum' || kind === 'int' || kind === 'lim'
                ? [bigOpNode(kind)]
                : [textNode()]
  insertMathNodes(nodes)
}

function insertTemplate(template: string) {
  insertMathNodes(nodeFromTemplate(template))
}

function updateMath(index: number, nodes: FormulaNode[]) {
  const segment = segments.value[index]
  if (segment?.kind !== 'math') return
  segment.nodes = nodes
  commit()
}

function addNodeToMath(index: number, kind: string) {
  const segment = segments.value[index]
  if (segment?.kind !== 'math') return
  const created: FormulaNode = kind === 'frac'
    ? fracNode()
    : kind === 'sqrt'
      ? sqrtNode()
      : kind === 'sqrt-index'
        ? sqrtNode(true)
        : kind === 'sup' || kind === 'sub'
          ? scriptNode(kind)
          : kind === 'paren' || kind === 'bracket' || kind === 'brace' || kind === 'bar'
            ? delimNode(kind as DelimKind)
            : kind === 'matrix'
              ? matrixNode()
              : kind === 'sum' || kind === 'int' || kind === 'lim'
                ? bigOpNode(kind)
                : textNode()
  updateMath(index, [...segment.nodes, created])
}

function removeMath(index: number) {
  segments.value = segments.value.filter((_, i) => i !== index)
  commit()
}

defineExpose({ insertTemplate })
</script>

<template>
  <div class="formula-editor">
    <div class="formula-editor-toolbar">
      <span class="formula-editor-label">二维公式</span>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('frac')">分式</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('sqrt')">根式</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('sqrt-index')">n 次根</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('sup')">上标</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('sub')">下标</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('paren')">( )</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('brace')">{ }</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('matrix')">矩阵</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('sum')">∑</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('int')">∫</button>
      <button class="formula-tool" @mousedown.prevent @click="insertFormula('lim')">lim</button>
      <span class="formula-editor-hint">点击文本位置后插入，所有槽位都可直接编辑</span>
    </div>

    <div class="formula-editor-canvas" @focusin="emit('focus')">
      <template v-for="(segment, index) in segments" :key="segment.id">
        <textarea
          v-if="segment.kind === 'text'"
          :ref="setTextRef(segment.id)"
          class="formula-text-segment"
          :value="segment.value"
          :rows="rows(segment.value)"
          :style="{ width: textWidth(segment.value) }"
          :placeholder="index === 0 ? (placeholder ?? '输入题干，点击“分式/根式”插入公式…') : ''"
          @input="updateText(index, ($event.target as HTMLTextAreaElement).value)"
          @click="syncCaret(index, $event)"
          @keyup="syncCaret(index, $event)"
          @select="syncCaret(index, $event)"
        />
        <span v-else class="formula-math-segment">
          <span class="formula-math-tools">
            <button class="formula-tool sm" title="在公式末尾加分式" @mousedown.prevent @click="addNodeToMath(index, 'frac')">分式</button>
            <button class="formula-tool sm" title="在公式末尾加根式" @mousedown.prevent @click="addNodeToMath(index, 'sqrt')">根式</button>
            <button class="formula-tool sm" title="删除公式" @mousedown.prevent @click="removeMath(index)">×</button>
          </span>
          <span class="formula-math-body">
            <FormulaNodeEditor
              v-for="node in segment.nodes" :key="node.id"
              :node="node"
              @update:node="updateMath(index, segment.nodes.map((n) => n.id === node.id ? $event : n))"
              @remove="updateMath(index, segment.nodes.filter((n) => n.id !== node.id))"
            />
          </span>
        </span>
      </template>
    </div>
  </div>
</template>

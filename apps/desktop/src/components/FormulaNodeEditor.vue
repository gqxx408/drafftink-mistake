<script setup lang="ts">
import {
  fracNode,
  scriptNode,
  sqrtNode,
  textNode,
  type BigOpKind,
  type DelimKind,
  type FormulaNode,
} from '../utils/formulaAst'

const props = defineProps<{ node: FormulaNode; slotLabel?: string }>()
const emit = defineEmits<{
  'update:node': [node: FormulaNode]
  remove: []
}>()

type ChildKey = 'numerator' | 'denominator' | 'radicand' | 'index' | 'base' | 'sup' | 'sub' | 'inner'

const BIG_OP_LABEL: Record<BigOpKind, string> = { sum: '∑', int: '∫', lim: 'lim' }
const DELIM_LABEL: Record<DelimKind, [string, string]> = {
  paren: ['(', ')'],
  bracket: ['[', ']'],
  brace: ['{', '}'],
  bar: ['|', '|'],
}

function children(key: ChildKey): FormulaNode[] {
  const holder = props.node as unknown as Record<string, FormulaNode[] | null>
  return holder[key] ?? []
}

function setChildren(key: ChildKey, nodes: FormulaNode[]) {
  emit('update:node', { ...props.node, [key]: nodes } as FormulaNode)
}

function updateChild(key: ChildKey, index: number, updated: FormulaNode) {
  const next = [...children(key)]
  next[index] = updated
  setChildren(key, next)
}

function removeChild(key: ChildKey, index: number) {
  const next = children(key).filter((_, i) => i !== index)
  setChildren(key, next.length ? next : [textNode()])
}

function addChild(key: ChildKey, kind: 'text' | 'frac' | 'sqrt' | 'sup' | 'sub') {
  const created = kind === 'frac'
    ? fracNode()
    : kind === 'sqrt'
      ? sqrtNode()
      : kind === 'sup' || kind === 'sub'
        ? scriptNode(kind)
        : textNode()
  setChildren(key, [...children(key), created])
}

function updateMatrixCell(row: number, col: number, nodes: FormulaNode[]) {
  if (props.node.kind !== 'matrix') return
  const rows = props.node.rows.map((cells, r) => r === row
    ? cells.map((cell, c) => c === col ? nodes : cell)
    : cells)
  emit('update:node', { ...props.node, rows })
}

function addMatrixRow() {
  if (props.node.kind !== 'matrix') return
  const cols = props.node.rows[0]?.length ?? 2
  emit('update:node', {
    ...props.node,
    rows: [...props.node.rows, Array.from({ length: cols }, () => [textNode()])],
  })
}

function addMatrixCol() {
  if (props.node.kind !== 'matrix') return
  emit('update:node', {
    ...props.node,
    rows: props.node.rows.map((row) => [...row, [textNode()]]),
  })
}

function inputSize(value: string): number {
  return Math.max(1, Math.min(value.length + 1, 28))
}
</script>

<template>
  <span v-if="node.kind === 'text'" class="formula-leaf-wrap">
    <input
      class="formula-leaf"
      :value="node.value"
      :size="inputSize(node.value)"
      :aria-label="slotLabel ?? '公式文本'"
      placeholder="输入"
      @input="emit('update:node', { ...node, value: ($event.target as HTMLInputElement).value })"
    >
  </span>

  <span v-else-if="node.kind === 'frac'" class="formula-node formula-frac">
    <span class="formula-node-actions">
      <button class="formula-mini" title="删除分式" @click="emit('remove')">×</button>
    </span>
    <span class="formula-slot">
      <FormulaNodeEditor
        v-for="(child, i) in children('numerator')" :key="child.id"
        :node="child" slot-label="分子"
        @update:node="updateChild('numerator', i, $event)"
        @remove="removeChild('numerator', i)"
      />
      <button class="formula-add" title="添加分子内容" @click="addChild('numerator', 'text')">＋</button>
    </span>
    <span class="formula-frac-line" />
    <span class="formula-slot">
      <FormulaNodeEditor
        v-for="(child, i) in children('denominator')" :key="child.id"
        :node="child" slot-label="分母"
        @update:node="updateChild('denominator', i, $event)"
        @remove="removeChild('denominator', i)"
      />
      <button class="formula-add" title="添加分母内容" @click="addChild('denominator', 'text')">＋</button>
    </span>
  </span>

  <span v-else-if="node.kind === 'sqrt'" class="formula-node formula-sqrt">
    <span class="formula-node-actions">
      <button class="formula-mini" title="删除根式" @click="emit('remove')">×</button>
    </span>
    <span v-if="node.index !== null" class="formula-sqrt-index">
      <FormulaNodeEditor
        v-for="(child, i) in children('index')" :key="child.id"
        :node="child" slot-label="根指数"
        @update:node="updateChild('index', i, $event)"
        @remove="removeChild('index', i)"
      />
    </span>
    <span class="formula-radical">√</span>
    <span class="formula-sqrt-body">
      <FormulaNodeEditor
        v-for="(child, i) in children('radicand')" :key="child.id"
        :node="child" slot-label="被开方数"
        @update:node="updateChild('radicand', i, $event)"
        @remove="removeChild('radicand', i)"
      />
      <button class="formula-add" title="添加被开方数" @click="addChild('radicand', 'text')">＋</button>
    </span>
  </span>

  <span v-else-if="node.kind === 'script'" class="formula-node formula-script">
    <span class="formula-node-actions">
      <button class="formula-mini" title="删除上下标" @click="emit('remove')">×</button>
    </span>
    <span class="formula-script-base">
      <FormulaNodeEditor
        v-for="(child, i) in children('base')" :key="child.id"
        :node="child" slot-label="底数"
        @update:node="updateChild('base', i, $event)"
        @remove="removeChild('base', i)"
      />
      <button class="formula-add" title="添加底数" @click="addChild('base', 'text')">＋</button>
    </span>
    <span v-if="node.sup !== null" class="formula-script-mark sup">
      <FormulaNodeEditor
        v-for="(child, i) in children('sup')" :key="child.id"
        :node="child" slot-label="上标"
        @update:node="updateChild('sup', i, $event)"
        @remove="removeChild('sup', i)"
      />
    </span>
    <span v-if="node.sub !== null" class="formula-script-mark sub">
      <FormulaNodeEditor
        v-for="(child, i) in children('sub')" :key="child.id"
        :node="child" slot-label="下标"
        @update:node="updateChild('sub', i, $event)"
        @remove="removeChild('sub', i)"
      />
    </span>
  </span>

  <span v-else-if="node.kind === 'delim'" class="formula-node formula-delim">
    <span class="formula-node-actions">
      <button class="formula-mini" title="删除括号" @click="emit('remove')">×</button>
    </span>
    <span class="formula-delim-mark">{{ DELIM_LABEL[node.delim][0] }}</span>
    <span class="formula-slot">
      <FormulaNodeEditor
        v-for="(child, i) in children('inner')" :key="child.id"
        :node="child" slot-label="括号内"
        @update:node="updateChild('inner', i, $event)"
        @remove="removeChild('inner', i)"
      />
      <button class="formula-add" title="添加括号内内容" @click="addChild('inner', 'text')">＋</button>
    </span>
    <span class="formula-delim-mark">{{ DELIM_LABEL[node.delim][1] }}</span>
  </span>

  <span v-else-if="node.kind === 'matrix'" class="formula-node formula-matrix">
    <span class="formula-node-actions">
      <button class="formula-mini" title="删除矩阵" @click="emit('remove')">×</button>
    </span>
    <span class="formula-matrix-bracket left" />
    <span class="formula-matrix-grid">
      <span v-for="(row, r) in node.rows" :key="r" class="formula-matrix-row">
        <span v-for="(cell, c) in row" :key="c" class="formula-matrix-cell">
          <FormulaNodeEditor
            v-for="child in cell" :key="child.id"
            :node="child" slot-label="矩阵元素"
            @update:node="updateMatrixCell(r, c, cell.map((n) => n.id === child.id ? $event : n))"
            @remove="updateMatrixCell(r, c, cell.filter((n) => n.id !== child.id))"
          />
          <button class="formula-add" title="添加元素内容" @click="updateMatrixCell(r, c, [...cell, textNode()])">＋</button>
        </span>
      </span>
    </span>
    <span class="formula-matrix-bracket right" />
    <span class="formula-matrix-controls">
      <button class="formula-add" title="增加一行" @click="addMatrixRow">＋行</button>
      <button class="formula-add" title="增加一列" @click="addMatrixCol">＋列</button>
    </span>
  </span>

  <span v-else class="formula-node formula-bigop">
    <span class="formula-node-actions">
      <button class="formula-mini" title="删除运算符" @click="emit('remove')">×</button>
    </span>
    <span class="formula-bigop-symbol">{{ BIG_OP_LABEL[node.op] }}</span>
    <span class="formula-bigop-scripts">
      <span v-if="node.sup !== null" class="formula-bigop-sup">
        <FormulaNodeEditor
          v-for="(child, i) in children('sup')" :key="child.id"
          :node="child" slot-label="上限"
          @update:node="updateChild('sup', i, $event)"
          @remove="removeChild('sup', i)"
        />
      </span>
      <span v-if="node.sub !== null" class="formula-bigop-sub">
        <FormulaNodeEditor
          v-for="(child, i) in children('sub')" :key="child.id"
          :node="child" slot-label="下限"
          @update:node="updateChild('sub', i, $event)"
          @remove="removeChild('sub', i)"
        />
      </span>
    </span>
  </span>
</template>

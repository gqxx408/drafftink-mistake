<script setup lang="ts">
import { ref } from 'vue'

export interface MathSnippet {
  label: string
  template: string
  title: string
}

const GROUPS: { name: string; items: MathSnippet[] }[] = [
  {
    name: '常用',
    items: [
      { label: '√', template: '\\sqrt{□}', title: '平方根' },
      { label: 'ⁿ√', template: '\\sqrt[□]{□}', title: 'n 次方根' },
      { label: 'a/b', template: '\\frac{□}{□}', title: '分式' },
      { label: 'xⁿ', template: '^{□}', title: '上标' },
      { label: 'xₙ', template: '_{□}', title: '下标' },
      { label: '( )', template: '\\left(□\\right)', title: '自动缩放括号' },
      { label: '[ ]', template: '\\left[□\\right]', title: '自动缩放方括号' },
      { label: '{ }', template: '\\left\\{□\\right\\}', title: '自动缩放花括号' },
      { label: '| |', template: '\\left|□\\right|', title: '绝对值' },
      { label: '⎛⎞', template: '\\begin{pmatrix}□ & □ \\\\ □ & □\\end{pmatrix}', title: '矩阵' },
      { label: '∑', template: '\\sum_{□}^{□}', title: '求和' },
      { label: '∫', template: '\\int_{□}^{□}', title: '积分' },
      { label: 'lim', template: '\\lim_{□ \\to □}', title: '极限' },
    ],
  },
  {
    name: '关系',
    items: [
      { label: '≤', template: '\\leq ', title: '小于等于' },
      { label: '≥', template: '\\geq ', title: '大于等于' },
      { label: '≠', template: '\\neq ', title: '不等于' },
      { label: '≈', template: '\\approx ', title: '约等于' },
      { label: '±', template: '\\pm ', title: '正负号' },
      { label: '∞', template: '\\infty ', title: '无穷' },
      { label: '→', template: '\\to ', title: '推出/趋于' },
      { label: '∈', template: '\\in ', title: '属于' },
      { label: '⊂', template: '\\subset ', title: '子集' },
      { label: '⊥', template: '\\perp ', title: '垂直' },
      { label: '∥', template: '\\parallel ', title: '平行' },
    ],
  },
  {
    name: '希腊',
    items: [
      { label: 'α', template: '\\alpha ', title: 'alpha' },
      { label: 'β', template: '\\beta ', title: 'beta' },
      { label: 'γ', template: '\\gamma ', title: 'gamma' },
      { label: 'Δ', template: '\\Delta ', title: 'Delta' },
      { label: 'θ', template: '\\theta ', title: 'theta' },
      { label: 'λ', template: '\\lambda ', title: 'lambda' },
      { label: 'μ', template: '\\mu ', title: 'mu' },
      { label: 'π', template: '\\pi ', title: 'pi' },
      { label: 'σ', template: '\\sigma ', title: 'sigma' },
      { label: 'φ', template: '\\varphi ', title: 'varphi' },
      { label: 'Ω', template: '\\Omega ', title: 'Omega' },
    ],
  },
]

const emit = defineEmits<{
  insert: [template: string]
  next: []
}>()

const group = ref(0)
</script>

<template>
  <div class="math-keyboard">
    <div class="math-kb-head">
      <span class="math-kb-title">公式软键盘</span>
      <div class="math-tabs">
        <button v-for="(g, i) in GROUPS" :key="g.name" class="math-tab"
          :class="{ on: group === i }" @mousedown.prevent @click="group = i">{{ g.name }}</button>
      </div>
      <button class="btn btn-outline sm" title="跳到下一个 □ 占位符" @mousedown.prevent @click="emit('next')">
        下一个空位
      </button>
    </div>
    <div class="math-grid">
      <button v-for="item in GROUPS[group].items" :key="item.label" class="math-key"
        :title="`${item.title} · ${item.template}`" @mousedown.prevent @click="emit('insert', item.template)">
        {{ item.label }}
      </button>
    </div>
    <div class="math-kb-tip">先点需要编辑的输入框，再点按键；插入后会自动选中第一个 □，直接输入即可替换。</div>
  </div>
</template>

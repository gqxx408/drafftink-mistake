<script setup lang="ts">
import { ref } from 'vue'
import AppIcon from '../components/AppIcon.vue'
import MistakeForm from '../components/MistakeForm.vue'
import { useMistakeStore } from '../stores/mistake'
import { useUiStore } from '../stores/ui'
import { ERROR_LABELS, SUBJECT_LABELS } from '../types'
import type { MistakeInput, PendingImage } from '../types'
import { renderRichText } from '../utils/markdown'

const store = useMistakeStore()
const ui = useUiStore()
const submitting = ref(false)
const draft = ref<MistakeInput>({
  subject: 'math', title: '', stem: '', my_answer: '', correct_answer: '',
  analysis: '', error_kind: 'unknown', difficulty: 3, tags: [],
})

async function onSubmit(input: MistakeInput, images: PendingImage[]) {
  submitting.value = true
  try {
    const created = await store.create(input, images)
    ui.toast(`已录入《${created.title}》，今天就会出现在复习队列`)
  } catch (e) {
    ui.toast(e instanceof Error ? e.message : '保存失败', true)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <section>
    <div class="form-grid">
      <MistakeForm :submitting="submitting" @submit="onSubmit" @input-change="draft = $event" />

      <div class="preview-sticky">
        <div class="preview-head"><AppIcon name="i-eye" size="sm" /> 实时预览 · 复习卡样式</div>
        <div class="card preview-card">
          <div class="qcard-top">
            <span class="chip subject">{{ SUBJECT_LABELS[draft.subject] }}</span>
            <span class="chip kind">{{ ERROR_LABELS[draft.error_kind] }}</span>
            <span class="spacer" />
            <span class="stars">
              <AppIcon v-for="n in draft.difficulty" :key="n" name="i-star" size="sm" />
            </span>
          </div>
          <div class="qcard-title" style="font-size: 16px; margin: 14px 0 9px">
            {{ draft.title || '题目名称会显示在这里' }}
          </div>
          <div v-if="draft.stem" class="qstem" v-html="renderRichText(draft.stem, true)" />
          <div v-else class="qstem preview-empty">题干预览…</div>
          <div class="divider" />
          <div style="font-size: 11.5px; color: var(--text-3); line-height: 1.9">
            <div>我的答案：<span class="muted">{{ draft.my_answer || '—' }}</span></div>
            <div>正确答案：<span class="muted">{{ draft.correct_answer || '—' }}</span></div>
            <div>
              知识点：<span v-for="t in draft.tags" :key="t" class="chip tag" style="margin-right: 4px">{{ t }}</span>
              <span v-if="!draft.tags.length" class="muted">—</span>
            </div>
          </div>
        </div>
        <div class="card" style="margin-top: 14px; padding: 15px 17px">
          <div style="font-size: 11.5px; font-weight: 700; margin-bottom: 7px; color: var(--text-2)">
            <AppIcon name="i-spark" size="sm" /> 保存后会发生什么
          </div>
          <div style="font-size: 11.5px; color: var(--text-3); line-height: 1.9">
            Rust core 在单事务内写入 mistakes / tags / attachments / review_state，初始状态
            <b>New</b>，今天进入今日复习队列。
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppIcon from '../components/AppIcon.vue'
import { api, knowledgeApi } from '../api/bridge'
import { useMistakeStore } from '../stores/mistake'
import { useUiStore } from '../stores/ui'
import {
  ERROR_LABELS, GRADE_LABELS, KINDS, PHASES, PHASE_LABELS, SUBJECTS, SUBJECT_LABELS,
} from '../types'
import type { ErrorKind, KnowledgePointDto, MistakeBrief, MistakeDetail, Phase, Subject } from '../types'
import { renderRichText } from '../utils/markdown'

const router = useRouter()
const store = useMistakeStore()
const ui = useUiStore()

const subject = ref<Subject | ''>('')
const kind = ref<ErrorKind | ''>('')
const phase = ref<Phase | ''>('')
const sort = ref('due')
const tag = ref('')
const knowledgePointId = ref('')
const knowledgePoints = ref<KnowledgePointDto[]>([])
const page = ref(1)
const pageSize = 12
const detail = ref<MistakeDetail | null>(null)

const allTags = computed(() => {
  const set = new Set<string>()
  store.briefs.forEach((b) => b.mistake.tags.forEach((t) => set.add(t)))
  return [...set].slice(0, 12)
})

const filtered = computed(() => {
  let rows = store.briefs.filter((b) => {
    const m = b.mistake
    if (subject.value && m.subject !== subject.value) return false
    if (kind.value && m.error_kind !== kind.value) return false
    if (phase.value && b.state.phase !== phase.value) return false
    if (tag.value && !m.tags.includes(tag.value)) return false
    if (knowledgePointId.value && !(m.knowledge_point_ids ?? []).includes(knowledgePointId.value)) return false
    const kw = ui.globalSearch.trim().toLowerCase()
    if (kw && ![m.title, m.stem, m.analysis, ...m.tags].join(' ').toLowerCase().includes(kw)) return false
    return true
  })
  rows = [...rows].sort((a, b) => {
    if (sort.value === 'difficulty') return b.mistake.difficulty - a.mistake.difficulty
    if (sort.value === 'created') return b.mistake.created_at.localeCompare(a.mistake.created_at)
    return a.state.due_at.localeCompare(b.state.due_at)
  })
  return rows
})

const paged = computed(() => filtered.value.slice((page.value - 1) * pageSize, page.value * pageSize))
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize)))

watch([subject, kind, phase, tag, knowledgePointId, sort, () => ui.globalSearch], () => { page.value = 1 })

async function refresh() {
  try {
    await store.refreshBook({
      subject: subject.value || null, tag: tag.value || null,
      knowledge_point_id: knowledgePointId.value || null,
      starred_only: false, keyword: null,
    })
  } catch { ui.toast('加载错题本失败', true) }
}
async function refreshKnowledge() {
  try { knowledgePoints.value = await knowledgeApi.list() } catch { knowledgePoints.value = [] }
}
onMounted(() => { refresh(); refreshKnowledge() })

function starHtml(n: number): string {
  return Array.from({ length: 5 }, (_, i) =>
    `<svg class="ico${i < n ? '' : ' off'}" style="width:12px;height:12px;fill:currentColor;stroke:none"><use href="#i-star"/></svg>`,
  ).join('')
}

function fmtDate(iso: string | null): string {
  if (!iso) return '—'
  return new Date(iso).toLocaleDateString('zh-CN', { month: '2-digit', day: '2-digit' })
}

function dueLabel(iso: string): string {
  const d = new Date(iso)
  if (d.getTime() <= Date.now() + 86400_000) return '今天'
  return d.toLocaleDateString('zh-CN', { month: 'numeric', day: 'numeric' })
}

async function openDetail(b: MistakeBrief) {
  try { detail.value = await api.detail(b.mistake.id) }
  catch { ui.toast('读取详情失败', true) }
}

async function toggleStar(b: MistakeBrief) {
  try { await store.star(b.mistake.id, !b.mistake.starred) } catch { ui.toast('收藏失败', true) }
}

function removeMistake(b: MistakeBrief) {
  ui.toast(`删除《${b.mistake.title}》请到编辑页确认`, true)
}

function printSelfTest() {
  document.body.classList.add('print-self-test')
  window.print()
  document.body.classList.remove('print-self-test')
}
</script>

<template>
  <section>
    <div class="card filter-bar">
      <AppIcon name="i-filter" style="color: var(--primary)" />
      <div class="field"><span>学科</span>
        <select v-model="subject"><option value="">全部</option>
          <option v-for="s in SUBJECTS" :key="s.k" :value="s.k">{{ s.n }}</option>
        </select>
      </div>
      <div class="field"><span>错因</span>
        <select v-model="kind"><option value="">全部</option>
          <option v-for="k in KINDS" :key="k.k" :value="k.k">{{ k.n }}</option>
        </select>
      </div>
      <div class="field"><span>状态</span>
        <select v-model="phase"><option value="">全部</option>
          <option v-for="p in PHASES" :key="p.k" :value="p.k">{{ p.n }}</option>
        </select>
      </div>
      <div class="field"><span>排序</span>
        <select v-model="sort">
          <option value="due">下次复习</option><option value="created">录入时间</option>
          <option value="difficulty">难度</option>
        </select>
      </div>
      <input v-model="ui.globalSearch" class="inp" placeholder="搜索标题 / 知识点">
      <span style="flex: 1" />
      <button class="btn btn-primary sm" @click="router.push('/inbox')">
        <AppIcon name="i-plus" size="sm" /> 录入错题
      </button>
      <button class="btn btn-outline sm" @click="printSelfTest">
        <AppIcon name="i-printer" size="sm" /> 打印
      </button>
    </div>

    <div class="tag-filters">
      <span style="font-size: 11.5px; color: var(--text-3); margin-right: 4px">
        <AppIcon name="i-tag" size="sm" /> 知识点
      </span>
      <button v-for="t in allTags" :key="t" class="tag-toggle" :class="{ on: tag === t }"
        @click="tag = tag === t ? '' : t">{{ t }}</button>
      <select v-model="knowledgePointId" class="inp" style="width: 180px; margin-left: 8px">
        <option value="">按知识点树筛选</option>
        <option v-for="p in knowledgePoints" :key="p.id" :value="p.id">
          {{ p.parent_id ? '　└ ' : '' }}{{ p.name }}
        </option>
      </select>
    </div>

    <div class="card table-wrap">
      <table>
        <thead><tr>
          <th style="width: 32%">题目 / 知识点</th><th>学科</th><th>错因</th><th>难度</th>
          <th>状态</th><th>上次复习</th><th>下次复习</th><th style="width: 96px">操作</th>
        </tr></thead>
        <tbody>
          <tr v-for="b in paged" :key="b.mistake.id" @click="openDetail(b)">
            <td>
              <div class="cell-title">{{ b.mistake.title }}</div>
              <div class="cell-sub">
                <span v-for="t in b.mistake.tags" :key="t" class="chip tag">{{ t }}</span>
              </div>
            </td>
            <td><span class="chip subject">{{ SUBJECT_LABELS[b.mistake.subject] }}</span></td>
            <td><span class="muted">{{ ERROR_LABELS[b.mistake.error_kind] }}</span></td>
            <td><span class="stars" v-html="starHtml(b.mistake.difficulty)" /></td>
            <td><span class="chip" :class="'phase-' + b.state.phase">{{ PHASE_LABELS[b.state.phase] }}</span></td>
            <td class="muted">{{ fmtDate(b.state.last_reviewed_at) }}</td>
            <td>
              <span :style="dueLabel(b.state.due_at) === '今天' ? { color: 'var(--danger)', fontWeight: 700 } : {}">
                {{ dueLabel(b.state.due_at) }}
              </span>
            </td>
            <td>
              <div class="row-actions" @click.stop>
                <button class="mini-btn" :class="{ on: b.mistake.starred }" title="收藏" @click="toggleStar(b)">
                  <AppIcon name="i-star" size="sm" />
                </button>
                <button class="mini-btn" title="详情" @click="openDetail(b)"><AppIcon name="i-eye" size="sm" /></button>
                <button class="mini-btn del" title="删除" @click="removeMistake(b)"><AppIcon name="i-trash" size="sm" /></button>
              </div>
            </td>
          </tr>
        </tbody>
      </table>
      <div v-if="!paged.length" class="empty">
        <AppIcon name="i-search" /><div>没有符合条件的错题，换个筛选试试</div>
      </div>
      <div class="table-foot">
        <span class="muted" style="font-size: 11.5px">共 {{ filtered.length }} 条 · 本地 SQLite</span>
        <div class="pager">
          <button v-for="p in pageCount" :key="p" class="pg" :class="{ on: page === p }" @click="page = p">{{ p }}</button>
        </div>
      </div>
    </div>

    <div v-if="detail" class="mask" @click="detail = null" />
    <aside v-if="detail" class="drawer">
      <div class="drawer-head">
        <AppIcon name="i-book" style="color: var(--primary)" />
        <h3>错题详情</h3>
        <button class="icon-btn" @click="detail = null"><AppIcon name="i-x" /></button>
      </div>
      <div class="drawer-body">
        <div class="qcard-top" style="margin-bottom: 12px">
          <span class="chip subject">{{ SUBJECT_LABELS[detail.mistake.subject] }}</span>
          <span class="chip kind">{{ ERROR_LABELS[detail.mistake.error_kind] }}</span>
          <span class="chip" :class="'phase-' + detail.state.phase">{{ PHASE_LABELS[detail.state.phase] }}</span>
          <span class="spacer" />
          <span class="stars" v-html="starHtml(detail.mistake.difficulty)" />
        </div>
        <div style="font-size: 17px; font-weight: 700; margin-bottom: 12px">{{ detail.mistake.title }}</div>
        <div class="qstem" v-html="renderRichText(detail.mistake.stem, true)" style="font-size: 14px" />
        <div class="d-section" style="margin-top: 20px">
          <div class="d-label">知识点标签</div>
          <span v-for="t in detail.mistake.tags" :key="t" class="chip tag solid" style="margin-right: 6px">{{ t }}</span>
        </div>
        <div class="d-section">
          <div class="d-label">答案对照</div>
          <div class="d-answer wrong">
            <div class="t">我的答案</div><span v-html="renderRichText(detail.mistake.my_answer || '—', true)" />
          </div>
          <div class="d-answer right">
            <div class="t">正确答案</div><span v-html="renderRichText(detail.mistake.correct_answer || '—', true)" />
          </div>
          <div class="analysis" style="font-size: 12.5px">
            <b>解析 · </b><span v-html="renderRichText(detail.mistake.analysis || '暂无', true)" />
          </div>
        </div>
        <div class="d-section">
          <div class="d-label">复习状态</div>
          <div class="about-line"><span>当前阶段</span><span>{{ PHASE_LABELS[detail.state.phase] }}</span></div>
          <div class="about-line"><span>复习次数</span><span>{{ detail.state.repetitions }} 次</span></div>
          <div class="about-line"><span>间隔 / 难度系数</span><span>{{ detail.state.interval_days }} 天 / EF {{ detail.state.ease_factor.toFixed(2) }}</span></div>
          <div class="about-line"><span>下次复习</span><span>{{ new Date(detail.state.due_at).toLocaleString('zh-CN') }}</span></div>
        </div>
        <div class="d-section">
          <div class="d-label">重做历史</div>
          <div class="timeline">
            <div v-for="h in detail.history" :key="h.id" class="tl-item">
              <div class="tl-t">{{ GRADE_LABELS[h.grade] }} · {{ h.correct ? '正确' : '答错' }}</div>
              <div class="tl-d">{{ new Date(h.graded_at).toLocaleString('zh-CN') }} · 用时 {{ Math.round(h.elapsed_ms / 1000) }}s</div>
            </div>
            <div class="tl-item">
              <div class="tl-t">录入错题</div>
              <div class="tl-d">{{ new Date(detail.mistake.created_at).toLocaleString('zh-CN') }} · 加入复习队列</div>
            </div>
          </div>
        </div>
      </div>
      <div class="drawer-foot">
        <button class="btn btn-primary" style="flex: 1" @click="detail = null; router.push('/today')">
          <AppIcon name="i-today" size="sm" /> 去今日复习
        </button>
        <button class="btn btn-outline" @click="ui.toast('编辑请在录入页使用同一表单', true)">
          <AppIcon name="i-edit" size="sm" /> 编辑
        </button>
      </div>
    </aside>
  </section>
</template>

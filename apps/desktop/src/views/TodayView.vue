<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import AppIcon from '../components/AppIcon.vue'
import { api } from '../api/bridge'
import { useMistakeStore } from '../stores/mistake'
import { useUiStore } from '../stores/ui'
import { GRADES, ERROR_LABELS, GRADE_LABELS, SUBJECT_LABELS } from '../types'
import type { AnswerVerdictDto, Grade, GradeSource, Mistake } from '../types'
import { renderRichText } from '../utils/markdown'

const store = useMistakeStore()
const ui = useUiStore()
const index = ref(0)
const revealed = ref(false)
const startedAt = ref(Date.now())
const doneIds = ref<string[]>([])
const attachmentUrls = ref<Record<string, string>>({})
const verdict = ref<AnswerVerdictDto | null>(null)
const judging = ref(false)

const current = computed(() => store.due[index.value] ?? null)
const fullQueue = computed(() => [...doneIds.value.map((id) => store.due.find((m) => m.id === id)).filter(Boolean), ...store.due] as Mistake[])
const todayPct = computed(() => {
  const total = store.dueCount + doneIds.value.length
  return total ? Math.round(doneIds.value.length / total * 100) : 100
})
const accuracy = computed(() => {
  const series = store.stats?.mastery_series ?? []
  const reviews = series.reduce((sum, p) => sum + p.reviews, 0)
  const correct = series.reduce((sum, p) => sum + p.correct, 0)
  return reviews ? Math.round(correct / reviews * 100) : 0
})

watch(current, async (m) => {
  revealed.value = false
  verdict.value = null
  judging.value = false
  startedAt.value = Date.now()
  if (!m) return
  const urls: Record<string, string> = {}
  for (const a of m.attachments) {
    try {
      const bytes = await api.readAttachment(a.rel_path)
      urls[a.id] = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: a.mime }))
    } catch { /* 附件缺失不阻断复习 */ }
  }
  attachmentUrls.value = urls
}, { immediate: true })

watch(() => store.due.length, (n) => { if (index.value >= n) index.value = 0 })

function peek(m: Mistake) {
  const i = store.due.findIndex((x) => x.id === m.id)
  if (i >= 0) { index.value = i; revealed.value = false }
  else ui.toast('这道题今天已完成', true)
}

function starHtml(n: number): string {
  return Array.from({ length: 5 }, (_, i) =>
    `<svg class="ico${i < n ? '' : ' off'}" style="width:12px;height:12px;fill:currentColor;stroke:none"><use href="#i-star"/></svg>`,
  ).join('')
}

function dueLabel(dueAt: string): string {
  const d = new Date(dueAt)
  const today = new Date()
  if (d <= new Date(today.getTime() + 86400_000)) return '今天'
  return d.toLocaleDateString('zh-CN', { month: 'numeric', day: 'numeric' })
}

async function revealAnswer() {
  revealed.value = true
  if (!current.value || verdict.value || judging.value) return
  const expected = current.value.correct_answer || ''
  const actual = current.value.my_answer || ''
  if (!expected.trim() || !actual.trim()) return
  judging.value = true
  try {
    verdict.value = JSON.parse(await api.judgeAnswer(expected, actual)) as AnswerVerdictDto
  } catch {
    verdict.value = null
  } finally {
    judging.value = false
  }
}

function gradeSource(g: Grade): GradeSource {
  if (!verdict.value) return 'self'
  const userCorrect = g === 'good' || g === 'easy'
  return userCorrect === verdict.value.correct ? 'objective' : 'overridden'
}

async function submitGrade(g: Grade) {
  if (!current.value) return
  const id = current.value.id
  const elapsed = Math.min(Date.now() - startedAt.value, 3_600_000)
  try {
    const next = await store.grade(id, g, elapsed, gradeSource(g))
    if (!doneIds.value.includes(id)) doneIds.value.push(id)
    ui.toast(`${GRADE_LABELS[g]} · 下次 ${new Date(next.due_at).toLocaleString('zh-CN')}`)
    if (index.value >= store.due.length) index.value = 0
  } catch (e) {
    ui.toast(e instanceof Error ? e.message : '判分失败', true)
  }
}

async function toggleStar(m: Mistake) {
  try { await store.star(m.id, !m.starred) } catch { ui.toast('收藏失败', true) }
}

async function resetToday() {
  doneIds.value = []
  await store.refreshDue()
  index.value = 0
  ui.toast('已重新载入今日队列')
}
</script>

<template>
  <section>
    <div class="kpi-row">
      <div class="card kpi">
        <div class="kpi-ico p"><AppIcon name="i-today" size="lg" /></div>
        <div>
          <div class="kpi-val">{{ store.dueCount + doneIds.length }}<small>题</small></div>
          <div class="kpi-label">今日待复习</div>
          <div class="kpi-trend">已完成 {{ doneIds.length }} 题</div>
        </div>
      </div>
      <div class="card kpi">
        <div class="kpi-ico g"><AppIcon name="i-check" size="lg" /></div>
        <div>
          <div class="kpi-val">{{ store.masteredCount }}<small>题</small></div>
          <div class="kpi-label">已掌握</div>
          <div class="kpi-trend">进入长期记忆</div>
        </div>
      </div>
      <div class="card kpi">
        <div class="kpi-ico o"><AppIcon name="i-flame" size="lg" /></div>
        <div>
          <div class="kpi-val">{{ store.totalCount }}<small>题</small></div>
          <div class="kpi-label">累计错题</div>
          <div class="kpi-trend">全部来自本地题库</div>
        </div>
      </div>
      <div class="card kpi">
        <div class="kpi-ico b"><AppIcon name="i-chart" size="lg" /></div>
        <div>
          <div class="kpi-val">{{ accuracy }}<small>%</small></div>
          <div class="kpi-label">近 30 天正确率</div>
          <div class="kpi-trend">按重做日志统计</div>
        </div>
      </div>
    </div>

    <div class="today-grid">
      <div>
        <div class="card progress-bar-card">
          <span class="label">今日进度</span>
          <div class="progress"><i :style="{ width: todayPct + '%' }" /></div>
          <span class="num">{{ doneIds.length }} / {{ doneIds.length + store.dueCount }}</span>
        </div>

        <div v-if="current" class="card qcard">
          <div class="qcard-top">
            <span class="chip subject">{{ SUBJECT_LABELS[current.subject] }}</span>
            <span class="chip kind">{{ ERROR_LABELS[current.error_kind] }}</span>
            <span v-for="t in current.tags" :key="t" class="chip tag">{{ t }}</span>
            <span class="spacer" />
            <span class="stars" v-html="starHtml(current.difficulty)" />
            <button class="mini-btn" :class="{ on: current.starred }" @click="toggleStar(current)">
              <AppIcon name="i-star" size="sm" />
            </button>
          </div>

          <div class="qcard-title">{{ current.title }}</div>
          <div class="qstem" v-html="renderRichText(current.stem, true)" />
          <img v-for="a in current.attachments" :key="a.id" v-show="attachmentUrls[a.id]"
            class="attachment-img" :src="attachmentUrls[a.id]" :alt="a.mime" />

          <div v-if="revealed" class="answer-zone">
            <div class="answer-grid">
              <div class="answer-box wrong">
                <div class="t"><AppIcon name="i-x" size="sm" /> 我的答案</div>
                <div class="v" v-html="renderRichText(current.my_answer || '—', true)" />
              </div>
              <div class="answer-box right">
                <div class="t"><AppIcon name="i-check" size="sm" /> 正确答案</div>
                <div class="v" v-html="renderRichText(current.correct_answer || '—', true)" />
              </div>
            </div>
            <div class="analysis"><b>解析 · </b><span v-html="renderRichText(current.analysis || '暂无解析', true)" /></div>
            <div v-if="judging" class="judge-card">客观判分中…</div>
            <div v-else-if="verdict" class="judge-card" :class="verdict.correct ? 'ok' : 'bad'">
              <b>客观判定：{{ verdict.correct ? '答对' : '答错' }}</b>
              <span>{{ verdict.reason }} · 把握 {{ Math.round(verdict.confidence * 100) }}%</span>
              <span v-if="verdict.correct && (verdict.kind === 'numeric' || verdict.kind === 'latex')">
                归一化：{{ verdict.normalized_actual }} / {{ verdict.normalized_expected }}
              </span>
              <em>最终掌握程度仍以你点击下方按钮为准；与客观判定不一致会记录为"用户覆盖"。</em>
            </div>
          </div>

          <div class="qcard-actions">
            <button v-if="!revealed" class="reveal-btn" @click="revealAnswer">
              <AppIcon name="i-eye" size="sm" /> 显示答案与解析
            </button>
            <div v-else>
              <div style="font-size:11.5px;color:var(--text-3);margin-bottom:9px;text-align:center">
                这次做对了吗？选择掌握程度，系统自动安排下次复习时间
              </div>
              <div class="grade-row">
                <button v-for="g in GRADES" :key="g.key" class="grade-btn" :class="g.key"
                  @click="submitGrade(g.key)">
                  <span class="g-name">{{ g.label }}</span><span class="g-int">{{ g.interval }}</span>
                </button>
              </div>
            </div>
          </div>
        </div>

        <div v-else class="card done-panel">
          <div class="done-badge"><AppIcon name="i-check" /></div>
          <h3>今日复习完成 🎉</h3>
          <p>共完成 {{ doneIds.length }} 道题，下一批题目会在到期时自动出现。</p>
          <button class="btn btn-outline" @click="resetToday">
            <AppIcon name="i-refresh" size="sm" /> 再来一轮
          </button>
        </div>
      </div>

      <div class="card queue-card">
        <h3>今日队列</h3>
        <div class="hint">按到期时间排序 · 由 Rust SRS 调度</div>
        <button v-for="(m, i) in fullQueue" :key="m.id" class="queue-item"
          :class="{ cur: current && current.id === m.id, done: doneIds.includes(m.id) }"
          @click="peek(m)">
          <span class="q-num">
            <AppIcon v-if="doneIds.includes(m.id)" name="i-check" size="sm" />
            <template v-else>{{ i + 1 }}</template>
          </span>
          <span style="min-width: 0; flex: 1">
            <span class="q-name">{{ m.title }}</span>
            <span class="q-meta">{{ SUBJECT_LABELS[m.subject] }} · {{ dueLabel(m.created_at) }}</span>
          </span>
        </button>
        <div class="divider" />
        <div style="font-size: 11px; color: var(--text-3); line-height: 1.8">
          <AppIcon name="i-spark" size="sm" />
          间隔规则：Again 10 分钟后 → Good 1/3 天 → 稳定 5 次且间隔 ≥30 天进入「已掌握」。
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.attachment-img { max-width: 240px; max-height: 180px; border-radius: 10px; margin: 4px 0; }
</style>

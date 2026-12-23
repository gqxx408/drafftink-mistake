<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import AppIcon from '../components/AppIcon.vue'
import { useMistakeStore } from '../stores/mistake'
import { useUiStore } from '../stores/ui'
import { knowledgeApi, reportApi } from '../api/bridge'
import { subjectColor } from '../types'
import type { KnowledgePointStatDto, MasteryPoint, PersonalReportDto } from '../types'

const store = useMistakeStore()
const ui = useUiStore()
const ranges = ['近 7 天', '近 30 天', '近 90 天']
const range = ref(2)
const days = [7, 30, 90]
const weakPoints = ref<KnowledgePointStatDto[]>([])
const personalReport = ref<PersonalReportDto | null>(null)

const totalReviews = computed(() =>
  store.stats?.mastery_series.reduce((n, p) => n + p.reviews, 0) ?? 0)
const totalCorrect = computed(() =>
  store.stats?.mastery_series.reduce((n, p) => n + p.correct, 0) ?? 0)
const accuracy = computed(() =>
  totalReviews.value ? Math.round(totalCorrect.value / totalReviews.value * 100) : 0)
const masteryRate = computed(() =>
  store.totalCount ? Math.round(store.masteredCount / store.totalCount * 100) : 0)

const subjectStats = computed(() => {
  const rows = store.stats?.by_subject ?? []
  const max = Math.max(...rows.map((r) => r.count), 1)
  return rows.map((r) => ({
    name: r.label, value: r.count, color: subjectColor(r.key), pct: r.count / max * 100,
  }))
})

const kindColors = ['#5b5bd6', '#e05c5c', '#3b8fd9', '#16a97a', '#e39b32']
const errorStats = computed(() =>
  (store.stats?.by_error_kind ?? []).map((r, i) => ({ name: r.label, value: r.count, color: kindColors[i % 5] })))
const donutSegs = computed(() => {
  const rows = errorStats.value
  const total = rows.reduce((n, r) => n + r.value, 0) || 1
  let offset = 0
  return rows.map((r) => {
    const frac = r.value / total
    const seg = { color: r.color, dash: `${frac * 339.3} ${339.3 - frac * 339.3}`, offset: -offset * 339.3 }
    offset += frac
    return seg
  })
})

const weakTags = computed(() => {
  const rows = (store.stats?.weak_tags_top10 ?? []).slice(0, 5)
  const max = Math.max(...rows.map((r) => r.count), 1)
  return rows.map((r) => ({ name: r.tag, value: r.count, pct: r.count / max * 100 }))
})

const trendPts = computed(() => {
  const rows: MasteryPoint[] = (store.stats?.mastery_series ?? []).slice(-7)
  if (!rows.length) return []
  // x 轴分母必须与显示的点数一致：用 rows.length 会让 7 个点按全部周数铺开，
  // 曲线只画半幅，且与下方按 trendLabels.length 定位的标签错位。
  return rows.map((p, i) => ({
    x: 30 + i * (520 / Math.max(rows.length - 1, 1)),
    y: 135 - (Math.min(p.rate, 100) / 100) * 105,
  }))
})
const linePoints = computed(() => trendPts.value.map((p) => `${p.x},${p.y}`).join(' '))
const areaPoints = computed(() => {
  const pts = trendPts.value
  if (!pts.length) return ''
  return `30,135 ${pts.map((p) => `${p.x},${p.y}`).join(' ')} ${pts[pts.length - 1].x},135`
})
const trendLabels = computed(() =>
  (store.stats?.mastery_series ?? []).slice(-7).map((p) => p.week.slice(5, 10)))


async function refresh() {
  try { await store.refreshStats(days[range.value]) }
  catch { ui.toast('加载统计失败', true) }
}
async function refreshKnowledge() {
  try { weakPoints.value = (await knowledgeApi.stats()).slice(0, 10) } catch { weakPoints.value = [] }
  try { personalReport.value = await reportApi.personal() } catch { personalReport.value = null }
}
onMounted(() => { refresh(); refreshKnowledge() })
watch(range, refresh)

function exportData(format: 'json' | 'csv') { ui.toast(`${format.toUpperCase()} 请在设置页选择路径导出`) }
</script>

<template>
  <section>
    <div class="section-head">
      <h2>学习概览</h2>
      <span class="sub">全部聚合由 Rust core 完成，前端只渲染 DTO</span>
      <span class="spacer" />
      <div class="range-seg">
        <button v-for="(r, i) in ranges" :key="r" :class="{ on: range === i }" @click="range = i">{{ r }}</button>
      </div>
    </div>

    <div class="kpi-row">
      <div class="card kpi">
        <div class="kpi-ico p"><AppIcon name="i-book" size="lg" /></div>
        <div><div class="kpi-val">{{ store.totalCount }}<small>题</small></div>
          <div class="kpi-label">累计错题</div><div class="kpi-trend">本地题库</div></div>
      </div>
      <div class="card kpi">
        <div class="kpi-ico g"><AppIcon name="i-check" size="lg" /></div>
        <div><div class="kpi-val">{{ store.masteredCount }}<small>题</small></div>
          <div class="kpi-label">已掌握</div><div class="kpi-trend">掌握率 {{ masteryRate }}%</div></div>
      </div>
      <div class="card kpi">
        <div class="kpi-ico o"><AppIcon name="i-clock" size="lg" /></div>
        <div><div class="kpi-val">{{ totalReviews }}<small>次</small></div>
          <div class="kpi-label">区间内重做</div><div class="kpi-trend">按重做日志</div></div>
      </div>
      <div class="card kpi">
        <div class="kpi-ico b"><AppIcon name="i-chart" size="lg" /></div>
        <div><div class="kpi-val">{{ accuracy }}<small>%</small></div>
          <div class="kpi-label">重做正确率</div><div class="kpi-trend">Good / Easy 计为正确</div></div>
      </div>
    </div>

    <div class="chart-grid">
      <div class="card chart-card">
        <h3>学科分布</h3><div class="cap">按错题数量 · 找出最需要补的科目</div>
        <div v-for="s in subjectStats" :key="s.name" class="bar-row">
          <span class="bl">{{ s.name }}</span>
          <div class="track"><div class="fill" :style="{ width: s.pct + '%', background: s.color }" /></div>
          <span class="bv">{{ s.value }}</span>
        </div>
        <div v-if="!subjectStats.length" class="muted">暂无数据</div>
      </div>

      <div class="card chart-card">
        <h3>错因分布</h3><div class="cap">粗心 vs 概念不清，决定复习策略</div>
        <div class="donut-wrap">
          <svg class="donut" viewBox="0 0 140 140">
            <circle class="bg" cx="70" cy="70" r="54" />
            <circle v-for="(s, i) in donutSegs" :key="i" cx="70" cy="70" r="54"
              :stroke="s.color" :stroke-dasharray="s.dash" :stroke-dashoffset="s.offset"
              transform="rotate(-90 70 70)" />
            <text class="donut-center" x="70" y="68" text-anchor="middle">{{ store.totalCount }}</text>
            <text class="donut-center-sub" x="70" y="85" text-anchor="middle">总错题</text>
          </svg>
          <div class="legend">
            <div v-for="(s, i) in errorStats" :key="i" class="legend-row">
              <i :style="{ background: s.color }" /><span class="ln">{{ s.name }}</span><span class="lv">{{ s.value }}</span>
            </div>
          </div>
        </div>
      </div>

      <div class="card chart-card">
        <h3>薄弱知识点 Top 5</h3><div class="cap">错误次数最多，优先安排针对性练习</div>
        <div v-for="(w, i) in weakTags" :key="w.name" class="weak-row">
          <span class="weak-rank" :class="{ top: i === 0 }">{{ i + 1 }}</span>
          <span class="weak-name" :title="w.name">{{ w.name }}</span>
          <div class="weak-track"><div class="weak-fill" :style="{ width: w.pct + '%' }" /></div>
          <span class="weak-cnt">{{ w.value }} 次</span>
        </div>
        <div v-if="!weakTags.length" class="muted">暂无数据</div>
      </div>

      <div class="card chart-card">
        <h3>掌握率趋势</h3><div class="cap">按周统计 · 正确率随复习推进</div>
        <svg class="trend-svg" viewBox="0 0 600 170">
          <line v-for="y in [30, 65, 100, 135]" :key="y" x1="30" :y1="y" x2="580"
            :y2="y" stroke="var(--line)" stroke-width="1" stroke-dasharray="4 5" />
          <polygon :points="areaPoints" fill="var(--primary-soft)" opacity=".85" />
          <polyline :points="linePoints" fill="none" stroke="var(--primary)" stroke-width="2.5"
            stroke-linejoin="round" stroke-linecap="round" />
          <circle v-for="(p, i) in trendPts" :key="i" :cx="p.x" :cy="p.y" r="4"
            fill="var(--surface)" stroke="var(--primary)" stroke-width="2.5" />
          <text v-for="(l, i) in trendLabels" :key="i" :x="30 + i * (520 / Math.max(trendLabels.length - 1, 1))"
            y="158" text-anchor="middle">{{ l }}</text>
        </svg>
      </div>
    </div>

    <div v-if="personalReport" class="card" style="padding: 18px 21px">
      <div class="section-head" style="margin-bottom: 10px">
        <h2 style="font-size: 13.5px">个人学期报告 · {{ personalReport.term_name }}</h2>
        <span class="sub">只看自己的数据，不含班级或跨用户对比</span>
      </div>
      <div class="about-line"><span>错题 / 新题 / 已掌握</span><span>{{ personalReport.total_mistakes }} / {{ personalReport.new_mistakes }} / {{ personalReport.mastered }}</span></div>
      <div class="about-line"><span>复习次数 / 正确率</span><span>{{ personalReport.review_count }} / {{ personalReport.accuracy.toFixed(1) }}%</span></div>
      <div v-for="(s, i) in personalReport.suggestions" :key="i" class="hintline" style="margin-top: 6px">· {{ s }}</div>
    </div>

    <div class="card" style="padding: 18px 21px">
      <div class="section-head" style="margin-bottom: 10px">
        <h2 style="font-size: 13.5px">薄弱知识点 Top 10</h2>
        <span class="sub">按掌握率由低到高排序，辅助组卷与复习</span>
      </div>
      <div v-if="weakPoints.length === 0" class="sub">暂无知识点数据</div>
      <div v-for="row in weakPoints" :key="row.point.id" class="kp-stat-row">
        <span>{{ row.point.name }}</span>
        <span class="sub">{{ row.mastered }} / {{ row.count }} 已掌握</span>
        <b>{{ row.rate.toFixed(0) }}%</b>
      </div>
    </div>

    <div class="card" style="padding: 18px 21px">
      <div class="section-head" style="margin-bottom: 10px">
        <h2 style="font-size: 13.5px">导出与打印</h2>
        <span class="sub">数据始终归你所有，不依赖网络</span>
      </div>
      <div class="export-row">
        <button class="btn btn-outline sm" @click="exportData('json')"><AppIcon name="i-download" size="sm" /> 导出 JSON</button>
        <button class="btn btn-outline sm" @click="exportData('csv')"><AppIcon name="i-download" size="sm" /> 导出 CSV</button>
        <button class="btn btn-outline sm" @click="ui.toast('A4 自测版请在错题本打印', true)"><AppIcon name="i-printer" size="sm" /> 打印 A4 错题册</button>
        <button class="btn btn-outline sm" @click="ui.toast('备份请在设置页选择路径', true)"><AppIcon name="i-database" size="sm" /> 备份数据库</button>
      </div>
    </div>
  </section>
</template>

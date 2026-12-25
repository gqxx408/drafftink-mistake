<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import AppIcon from '../components/AppIcon.vue'
import { api, importApi, reportApi } from '../api/bridge'
import type { ImportPreviewDto, ImportResultDto } from '../api/bridge'
import { useMistakeStore } from '../stores/mistake'
import { useProfileStore } from '../stores/profile'
import { useUiStore } from '../stores/ui'
import { save } from '@tauri-apps/plugin-dialog'
import type { ShadowCompareDto, Term, TermInput } from '../types'

const ui = useUiStore()
const profile = useProfileStore()
const mistakes = useMistakeStore()

const newAccountName = ref('')
const editingTermId = ref<string | null>(null)
const termDraft = ref<TermInput>({ name: '', start_date: '', end_date: '' })
const showTermForm = ref(false)
const againSameDay = ref(true)
const notify = ref(true)
const fontSize = ref('m')
const importFileInput = ref<HTMLInputElement | null>(null)
const importFormat = ref<'json' | 'csv'>('json')
const importContent = ref('')
const importPolicy = ref<'skip' | 'merge' | 'replace'>('skip')
const importPreview = ref<ImportPreviewDto | null>(null)
const importResult = ref<ImportResultDto | null>(null)
const importing = ref(false)
const shadow = ref<ShadowCompareDto | null>(null)

const terms = computed(() => profile.context?.terms ?? [])
const accounts = computed(() => profile.context?.accounts ?? [])
const canDeleteAccount = computed(() => accounts.value.length > 1)

function fmt(d: string) { return d.slice(0, 10) }

async function refreshShadow() {
  try { shadow.value = await reportApi.shadowCompare() } catch { shadow.value = null }
}
onMounted(() => {
  profile.refresh().catch(() => ui.toast('读取账号信息失败', true))
  refreshShadow()
})

async function guard(fn: () => Promise<unknown>, ok: string) {
  try { await fn(); ui.toast(ok) }
  catch (e) { ui.toast(e instanceof Error ? e.message : '操作失败', true) }
}

function addAccount() {
  const name = newAccountName.value.trim()
  if (!name) return
  guard(async () => {
    await profile.createAccount(name)
    newAccountName.value = ''
  }, `已创建账号「${name}」`)
}

function openTermForm(term?: Term) {
  editingTermId.value = term?.id ?? null
  termDraft.value = term
    ? { name: term.name, start_date: term.start_date, end_date: term.end_date }
    : {
        name: '',
        start_date: new Date().toISOString().slice(0, 10),
        end_date: new Date(Date.now() + 120 * 86400_000).toISOString().slice(0, 10),
      }
  showTermForm.value = true
}

function saveTerm() {
  guard(async () => {
    if (editingTermId.value) await profile.updateTerm(editingTermId.value, { ...termDraft.value })
    else await profile.createTerm({ ...termDraft.value })
    showTermForm.value = false
  }, '学期已保存')
}

/// 切账号时落到该账号的第一个学期。
async function switchAccount(accountId: string) {
  guard(async () => {
    const targetTerms = await api.listAccountTerms(accountId)
    if (!targetTerms.length) throw new Error('该账号没有可用学期')
    await profile.switchTo(accountId, targetTerms[0].id)
  }, '已切换账号')
}

function switchTerm(termId: string) {
  if (!profile.account) return
  guard(() => profile.switchTo(profile.account!.id, termId), '已切换学期')
}

async function exportData(format: 'json' | 'csv') {
  const path = await save({
    defaultPath: `mistaka-${new Date().toISOString().slice(0, 10)}.${format}`,
    filters: [{ name: format.toUpperCase(), extensions: [format] }],
  })
  if (!path) return
  guard(() => api.exportTo(format, path), `已导出到 ${path}`)
}

async function onImportFile(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  importFormat.value = file.name.toLowerCase().endsWith('.csv') ? 'csv' : 'json'
  importContent.value = await file.text()
  importResult.value = null
  try {
    importPreview.value = await importApi.preview(importContent.value, importFormat.value)
  } catch (e) {
    ui.toast(e instanceof Error ? e.message : '导入预览失败', true)
  }
  input.value = ''
}

async function applyImport() {
  if (!importContent.value) return
  importing.value = true
  try {
    importResult.value = await importApi.apply(importContent.value, importFormat.value, importPolicy.value)
    importPreview.value = null
    importContent.value = ''
    await Promise.all([mistakes.reloadAll(), profile.refresh()])
    ui.toast(`导入完成：新增 ${importResult.value.inserted}，更新 ${importResult.value.updated}，跳过 ${importResult.value.skipped}`)
  } catch (e) {
    ui.toast(e instanceof Error ? e.message : '导入失败', true)
  } finally {
    importing.value = false
  }
}

async function exportReportPdf() {
  const path = await save({
    defaultPath: `mistaka-report-${new Date().toISOString().slice(0, 10)}.pdf`,
    filters: [{ name: 'PDF', extensions: ['pdf'] }],
  })
  if (!path) return
  guard(() => reportApi.exportPdf(path), `个人学期报告已导出到 ${path}`)
}

async function backup() {
  const path = await save({
    defaultPath: `mistaka-backup-${new Date().toISOString().slice(0, 10)}.db`,
    filters: [{ name: 'SQLite', extensions: ['db'] }],
  })
  if (!path) return
  guard(() => api.backup(path), '数据库已备份；完整备份请同时复制 blobs 目录')
}
</script>

<template>
  <section>
    <div class="settings-grid">
      <div class="card set-card">
        <h3><AppIcon name="i-spark" /> 账号与学期</h3>
        <div class="desc">本地多账号档案；数据按账号 + 学期隔离，切换即换数据空间</div>

        <div class="d-label">当前上下文</div>
        <div class="about-line"><span>账号</span><span>{{ profile.accountLabel }}</span></div>
        <div class="about-line"><span>学期</span><span>{{ profile.termLabel }}</span></div>

        <div class="d-label" style="margin-top: 16px">切换账号</div>
        <div class="seg">
          <button v-for="a in accounts" :key="a.id" class="seg-btn"
            :class="{ on: a.id === profile.account?.id }" @click="switchAccount(a.id)">
            {{ a.display_name }}
          </button>
        </div>

        <div class="d-label" style="margin-top: 16px">切换 / 管理学期</div>
        <div v-for="t in terms" :key="t.id" class="about-line">
          <span>
            <button class="link-btn" :class="{ on: t.id === profile.term?.id }" @click="switchTerm(t.id)">
              {{ t.name }}
            </button>
            <span class="muted"> · {{ fmt(t.start_date) }} ~ {{ fmt(t.end_date) }}</span>
          </span>
          <span>
            <button class="mini-btn" title="编辑" @click="openTermForm(t)"><AppIcon name="i-edit" size="sm" /></button>
            <button class="mini-btn del" title="删除" :disabled="t.id === profile.term?.id"
              @click="guard(() => profile.deleteTerm(t.id), '学期已删除')"><AppIcon name="i-trash" size="sm" /></button>
          </span>
        </div>
        <div class="set-btn-row">
          <button class="btn btn-outline sm" @click="openTermForm()">
            <AppIcon name="i-plus" size="sm" /> 新建学期
          </button>
        </div>

        <div class="d-label" style="margin-top: 16px">新增账号</div>
        <div style="display: flex; gap: 8px">
          <input v-model="newAccountName" class="inp" style="flex: 1" placeholder="例如：弟弟的错题本"
            @keyup.enter="addAccount">
          <button class="btn btn-primary sm" @click="addAccount">创建</button>
        </div>
        <div v-if="accounts.length > 1" style="margin-top: 10px">
          <div v-for="a in accounts" :key="a.id" class="about-line">
            <span>{{ a.display_name }}</span>
            <button class="mini-btn del" :disabled="!canDeleteAccount || a.id === profile.account?.id"
              :title="a.id === profile.account?.id ? '不能删除当前账号' : '删除账号'"
              @click="guard(() => profile.deleteAccount(a.id), '账号已删除')">
              <AppIcon name="i-trash" size="sm" />
            </button>
          </div>
        </div>
      </div>

      <div class="card set-card">
        <h3><AppIcon name="i-database" /> 数据与隐私</h3>
        <div class="desc">默认只落本机 SQLite，无网络权限申请</div>
        <div class="about-line"><span>数据库文件</span><span>mistaka.db · 本地应用目录</span></div>
        <div class="about-line"><span>附件目录</span><span>blobs/ · 相对路径存储</span></div>
        <div class="about-line"><span>当前账号错题</span><span>{{ mistakes.totalCount }} 题</span></div>
        <div class="about-line"><span>网络权限</span><span style="color: var(--success)">未申请</span></div>
        <div class="set-btn-row">
          <button class="btn btn-outline sm" @click="exportData('json')"><AppIcon name="i-download" size="sm" /> 导出 JSON</button>
          <button class="btn btn-outline sm" @click="exportData('csv')"><AppIcon name="i-download" size="sm" /> 导出 CSV</button>
          <button class="btn btn-outline sm" @click="backup"><AppIcon name="i-refresh" size="sm" /> 备份数据库</button>
          <button class="btn btn-outline sm" @click="importFileInput?.click()"><AppIcon name="i-plus" size="sm" /> 导入 JSON / CSV</button>
          <button class="btn btn-outline sm" @click="exportReportPdf"><AppIcon name="i-printer" size="sm" /> 导出个人报告 PDF</button>
        </div>
        <input ref="importFileInput" type="file" accept=".json,.csv,application/json,text/csv" hidden @change="onImportFile">

        <div v-if="importPreview" class="import-panel">
          <div class="d-label">导入预览 · {{ importFormat.toUpperCase() }}</div>
          <div class="about-line"><span>总计 / 新增 / 重复</span><span>{{ importPreview.total }} / {{ importPreview.new_count }} / {{ importPreview.duplicate_count }}</span></div>
          <div class="about-line"><span>精确重复 / 疑似重复</span><span>{{ importPreview.exact_count }} / {{ importPreview.likely_count }}</span></div>
          <div v-for="(c, i) in importPreview.candidates.slice(0, 5)" :key="i" class="about-line">
            <span>{{ c.kind === 'exact' ? '精确' : '疑似' }} · {{ c.existing_title }} ≈ {{ c.incoming_title }}</span>
            <span>{{ Math.round(c.similarity * 100) }}%</span>
          </div>
          <div class="set-btn-row">
            <select v-model="importPolicy" class="inp" style="width: 120px">
              <option value="skip">跳过重复</option>
              <option value="merge">合并空字段</option>
              <option value="replace">替换重复</option>
            </select>
            <button class="btn btn-primary sm" :disabled="importing" @click="applyImport">
              {{ importing ? '导入中…' : '确认导入' }}
            </button>
            <button class="btn btn-ghost sm" @click="importPreview = null; importContent = ''">取消</button>
          </div>
        </div>
        <div v-if="importResult" class="import-panel">
          <div class="d-label">导入完成</div>
          <div class="about-line"><span>新增 / 更新 / 跳过</span><span>{{ importResult.inserted }} / {{ importResult.updated }} / {{ importResult.skipped }}</span></div>
          <div class="about-line"><span>新增知识点</span><span>{{ importResult.knowledge_points_added }}</span></div>
        </div>
      </div>

      <div class="card set-card">
        <h3><AppIcon name="i-today" /> 复习策略</h3>
        <div class="desc">对应 core/srs.rs 的 SM-2 简化变体，本期为固定常量</div>
        <div class="set-row"><div><div class="sr-t">默认排期算法</div><div class="sr-d">SM-2 简化变体；FSRS-like 仅影子运行，不改写到期时间</div></div><div class="sr-c"><span class="chip subject">SM-2</span></div></div>
        <div class="set-row"><div><div class="sr-t">首次复习间隔</div><div class="sr-d">Good 判分后次日再见</div></div><div class="sr-c"><span class="chip subject">1 天</span></div></div>
        <div class="set-row"><div><div class="sr-t">同日答错立即重现</div><div class="sr-d">Again 判分后 10 分钟再次出现</div></div><div class="sr-c"><button class="switch" :class="{ on: againSameDay }"><i /></button></div></div>
        <div class="set-row"><div><div class="sr-t">启动复习提醒</div><div class="sr-d">计算当日 due 数量并发本地通知</div></div><div class="sr-c"><button class="switch" :class="{ on: notify }"><i /></button></div></div>
        <div v-if="shadow" class="import-panel">
          <div class="d-label">FSRS-like 影子模式对比</div>
          <div class="about-line"><span>复习记录 / 可校准</span><span>{{ shadow.reviews }} / {{ shadow.calibrated_reviews }}</span></div>
          <div class="about-line"><span>FSRS Brier / 目标保留率</span><span>{{ shadow.fsrs_brier.toFixed(4) }} / {{ Math.round(shadow.target_retention * 100) }}%</span></div>
          <div class="about-line"><span>高把握正确率 / 实际正确率</span><span>{{ shadow.fsrs_calibrated_accuracy.toFixed(1) }}% / {{ shadow.actual_accuracy.toFixed(1) }}%</span></div>
          <div class="about-line"><span>结论</span><span>{{ shadow.recommendation }}</span></div>
        </div>
      </div>

      <div class="card set-card">
        <h3><AppIcon name="i-sun" /> 外观</h3>
        <div class="desc">窗口主题与界面密度</div>
        <div class="set-row"><div><div class="sr-t">深色模式</div><div class="sr-d">手动切换，偏好保存在本机</div></div><div class="sr-c"><button class="switch" :class="{ on: ui.dark }" @click="ui.toggleTheme()"><i /></button></div></div>
        <div class="set-row"><div><div class="sr-t">界面字号</div><div class="sr-d">影响题干与解析区域</div></div><div class="sr-c"><select v-model="fontSize"><option value="s">紧凑</option><option value="m">标准</option><option value="l">宽松</option></select></div></div>

        <div class="d-label" style="margin-top: 16px">关于</div>
        <div class="about-line"><span>版本</span><span>v0.1.0</span></div>
        <div class="about-line"><span>核心逻辑</span><span>mistaka-core · Rust</span></div>
        <div class="about-line"><span>桌面端</span><span>Tauri 2 + Vue 3</span></div>
        <div class="about-line"><span>存储</span><span>SQLite (rusqlite/bundled)</span></div>
        <div class="tech-badges"><span class="chip">业务逻辑单一来源</span><span class="chip">本地优先</span><span class="chip">跨端 SRS 一致</span></div>
      </div>
    </div>

    <div v-if="showTermForm" class="mask" @click="showTermForm = false" />
    <div v-if="showTermForm" class="card term-dialog">
      <div class="form-title">{{ editingTermId ? '编辑学期' : '新建学期' }}</div>
      <div class="fgrid">
        <div class="fitem full"><label>学期名称<span class="req">*</span></label><input v-model="termDraft.name" class="inp" placeholder="例如：2027 春季学期"></div>
        <div class="fitem"><label>开始日期</label><input v-model="termDraft.start_date" class="inp" type="date"></div>
        <div class="fitem"><label>结束日期</label><input v-model="termDraft.end_date" class="inp" type="date"></div>
      </div>
      <div class="form-foot">
        <button class="btn btn-primary" @click="saveTerm">保存</button>
        <button class="btn btn-ghost" @click="showTermForm = false">取消</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.link-btn { color: var(--text-2); font-size: 12.5px; font-weight: 600; }
.link-btn.on { color: var(--primary); }
.link-btn:hover { color: var(--primary); }
.term-dialog { position: fixed; top: 50%; left: 50%; transform: translate(-50%, -50%); z-index: 50; width: min(480px, 92vw); padding: 22px 24px; }
</style>

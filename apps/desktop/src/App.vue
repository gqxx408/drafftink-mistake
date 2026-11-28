<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import AppIcon from './components/AppIcon.vue'
import { useMistakeStore } from './stores/mistake'
import { useProfileStore } from './stores/profile'
import { useUiStore } from './stores/ui'

const route = useRoute()
const router = useRouter()
const store = useMistakeStore()
const profile = useProfileStore()
const ui = useUiStore()

const learningNav = [
  { key: 'today', label: '今日复习', icon: 'i-today', path: '/today' },
  { key: 'book', label: '错题本', icon: 'i-book', path: '/book' },
  { key: 'inbox', label: '录入错题', icon: 'i-plus', path: '/inbox' },
]
const manageNav = [
  { key: 'stats', label: '统计分析', icon: 'i-chart', path: '/stats' },
  { key: 'settings', label: '设置', icon: 'i-settings', path: '/settings' },
]

const viewMeta = computed(() => ({
  today: { crumb: '学习 / 今日复习', title: '今日复习' },
  book: { crumb: '学习 / 错题本', title: '错题本' },
  inbox: { crumb: '学习 / 录入错题', title: '录入错题' },
  stats: { crumb: '管理 / 统计分析', title: '统计分析' },
  settings: { crumb: '管理 / 设置', title: '设置' },
}[String(route.name ?? 'today')] ?? { crumb: '学习 / 今日复习', title: '今日复习' }))

const todayText = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric', month: 'long', day: 'numeric', weekday: 'long',
}).format(new Date())

function go(path: string) { router.push(path) }
function onSearch() {
  if (ui.globalSearch.trim()) router.push('/book')
}

onMounted(async () => {
  try {
    await Promise.all([profile.refresh(), store.refreshDue()])
    if (!store.dueCount) return
    const { isPermissionGranted, requestPermission, sendNotification } =
      await import('@tauri-apps/plugin-notification')
    let granted = await isPermissionGranted()
    if (!granted) granted = String(await requestPermission()) === 'granted'
    if (granted) {
      await sendNotification({ title: 'Mistaka', body: `今天有 ${store.dueCount} 道题待复习` })
    }
  } catch { /* 通知失败不影响主流程 */ }
})
</script>

<template>
  <div class="app-shell">
    <aside class="sidebar">
      <div class="brand">
        <div class="brand-mark"><AppIcon name="i-logo" /></div>
        <div>
          <div class="brand-name">Mistaka</div>
          <div class="brand-sub">错题管理</div>
        </div>
      </div>

      <div class="term-chip">
        <i class="dot" />
        <span><strong>{{ profile.termLabel }}</strong> · 本地数据</span>
      </div>

      <div class="nav-label">学习</div>
      <nav class="nav">
        <button v-for="n in learningNav" :key="n.key" class="nav-item"
          :class="{ active: route.name === n.key }" @click="go(n.path)">
          <AppIcon :name="n.icon" />
          <span>{{ n.label }}</span>
          <span v-if="n.key === 'today' && store.dueCount" class="badge">{{ store.dueCount }}</span>
        </button>
      </nav>

      <div class="nav-label" style="margin-top: 22px">管理</div>
      <nav class="nav">
        <button v-for="n in manageNav" :key="n.key" class="nav-item"
          :class="{ active: route.name === n.key }" @click="go(n.path)">
          <AppIcon :name="n.icon" />
          <span>{{ n.label }}</span>
        </button>
      </nav>

      <div class="side-bottom">
        <div class="local-state"><AppIcon name="i-database" /> 数据仅存本机 · 未联网</div>
        <div class="side-tools">
          <button class="side-btn" @click="ui.toggleTheme()">
            <AppIcon :name="ui.dark ? 'i-sun' : 'i-moon'" size="sm" />
            <span>{{ ui.dark ? '浅色' : '深色' }}</span>
          </button>
          <button class="side-btn" @click="store.reloadAll().then(() => ui.toast('已刷新复习队列'))">
            <AppIcon name="i-refresh" size="sm" /><span>刷新</span>
          </button>
        </div>
        <div class="stack-note">Rust Core · Tauri 2 · Vue 3</div>
      </div>
    </aside>

    <div class="main">
      <header class="topbar">
        <div>
          <div class="crumb"><AppIcon name="i-book" /> Mistaka / {{ viewMeta.crumb }}</div>
          <div class="page-title">{{ viewMeta.title }}</div>
        </div>
        <div class="top-search">
          <AppIcon name="i-search" size="sm" />
          <input v-model="ui.globalSearch" placeholder="搜索题目、知识点…" @keyup.enter="onSearch" />
          <span class="kbd">↵</span>
        </div>
        <div class="date-chip">{{ todayText }}</div>
        <button class="icon-btn" @click="ui.toast(`今日有 ${store.dueCount} 道题待复习`, true)">
          <AppIcon name="i-bell" /><i class="pip" />
        </button>
        <button class="term-switch" :title="`当前账号：${profile.accountLabel} · 当前学期：${profile.termLabel}`"
          @click="go('/settings')">
          {{ profile.accountLabel }} · {{ profile.termLabel }}
        </button>
        <div class="avatar">{{ profile.accountLabel.slice(0, 1) }}</div>
      </header>

      <main class="content">
        <router-view v-slot="{ Component }">
          <div :key="String(route.name)" class="view-enter-active"><component :is="Component" /></div>
        </router-view>
      </main>
    </div>

    <div class="toast-wrap">
      <div v-for="t in ui.toasts" :key="t.id" class="toast" :class="{ warn: t.warn }">
        <AppIcon :name="t.warn ? 'i-bell' : 'i-check'" />{{ t.text }}
      </div>
    </div>
  </div>
</template>

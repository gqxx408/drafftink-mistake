import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../api/bridge'
import type {
  Grade, GradeSource, Mistake, MistakeBrief, MistakeFilter, MistakeInput, PendingImage, StatsDto,
} from '../types'

export const useMistakeStore = defineStore('mistake', () => {
  const due = ref<Mistake[]>([])
  const briefs = ref<MistakeBrief[]>([])
  const stats = ref<StatsDto | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  const dueCount = computed(() => due.value.length)
  const masteredCount = computed(() => stats.value?.mastered ?? 0)
  const totalCount = computed(() => stats.value?.total ?? 0)

  async function guard<T>(fn: () => Promise<T>): Promise<T> {
    loading.value = true
    error.value = null
    try {
      return await fn()
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  async function refreshDue() {
    due.value = await guard(() => api.due())
  }

  async function refreshBook(filter: MistakeFilter) {
    briefs.value = await guard(() => api.briefs(filter))
  }

  async function refreshStats(days = 90) {
    const to = new Date()
    const from = new Date(to.getTime() - days * 86400_000)
    stats.value = await guard(() => api.stats({ from: from.toISOString(), to: to.toISOString() }))
  }

  async function create(input: MistakeInput, images: PendingImage[]) {
    const created = await guard(() => api.create(input, images))
    await Promise.all([refreshDue(), refreshStats()])
    return created
  }

  async function update(id: string, input: MistakeInput) {
    const updated = await guard(() => api.update(id, input))
    await Promise.all([refreshDue(), refreshBook(EMPTY_FILTER)])
    return updated
  }

  async function remove(id: string) {
    await guard(() => api.remove(id))
    await Promise.all([refreshDue(), refreshBook(EMPTY_FILTER), refreshStats()])
  }

  async function star(id: string, starred: boolean) {
    await guard(() => api.star(id, starred))
    await Promise.all([refreshDue(), refreshBook(EMPTY_FILTER)])
  }

  async function grade(id: string, gradeValue: Grade, elapsedMs: number, source: GradeSource = 'self') {
    const state = await guard(() => api.reviewWithSource(id, gradeValue, elapsedMs, source))
    await Promise.all([refreshDue(), refreshStats()])
    return state
  }

  async function reloadAll(filter: MistakeFilter = EMPTY_FILTER) {
    await Promise.all([refreshDue(), refreshBook(filter), refreshStats()])
  }

  return {
    due, briefs, stats, loading, error, dueCount, masteredCount, totalCount,
    refreshDue, refreshBook, refreshStats, create, update, remove, star, grade, reloadAll,
  }
})

export const EMPTY_FILTER: MistakeFilter = {
  subject: null, tag: null, starred_only: false, keyword: null,
}

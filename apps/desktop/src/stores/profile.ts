import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../api/bridge'
import { EMPTY_FILTER, useMistakeStore } from './mistake'
import type { AccountContext, TermInput } from '../types'

export const useProfileStore = defineStore('profile', () => {
  const context = ref<AccountContext | null>(null)
  const busy = ref(false)

  const account = computed(() => context.value?.account ?? null)
  const term = computed(() => context.value?.term ?? null)
  const termLabel = computed(() => term.value?.name ?? '加载中…')
  const accountLabel = computed(() => account.value?.display_name ?? '本地用户')

  async function refresh() {
    context.value = await api.context()
  }

  async function reloadAllBusiness() {
    const mistakes = useMistakeStore()
    await mistakes.reloadAll(EMPTY_FILTER)
  }

  async function switchTo(accountId: string, termId: string) {
    busy.value = true
    try {
      context.value = await api.switchContext(accountId, termId)
      await reloadAllBusiness()
    } finally {
      busy.value = false
    }
  }

  async function createAccount(name: string) {
    const created = await api.createAccount(name)
    await refresh()
    return created
  }

  async function renameAccount(id: string, name: string) {
    await api.renameAccount(id, name)
    await refresh()
  }

  async function deleteAccount(id: string) {
    await api.deleteAccount(id)
    await refresh()
  }

  async function createTerm(input: TermInput) {
    const created = await api.createTerm(input)
    await refresh()
    return created
  }

  async function updateTerm(id: string, input: TermInput) {
    await api.updateTerm(id, input)
    await refresh()
  }

  async function deleteTerm(id: string) {
    await api.deleteTerm(id)
    await refresh()
  }

  return {
    context, busy, account, term, termLabel, accountLabel,
    refresh, switchTo, createAccount, renameAccount, deleteAccount,
    createTerm, updateTerm, deleteTerm, reloadAllBusiness,
  }
})

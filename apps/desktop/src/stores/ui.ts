import { defineStore } from 'pinia'
import { ref, watch } from 'vue'

export interface Toast {
  id: number
  text: string
  warn?: boolean
}

export const useUiStore = defineStore('ui', () => {
  const dark = ref(localStorage.getItem('mistaka-theme') === 'dark')
  const toasts = ref<Toast[]>([])
  const globalSearch = ref('')
  let seq = 0

  watch(dark, (value) => {
    document.documentElement.dataset.theme = value ? 'dark' : 'light'
    localStorage.setItem('mistaka-theme', value ? 'dark' : 'light')
  }, { immediate: true })

  function toggleTheme() { dark.value = !dark.value }

  function toast(text: string, warn = false) {
    const id = ++seq
    toasts.value.push({ id, text, warn })
    window.setTimeout(() => {
      toasts.value = toasts.value.filter((t) => t.id !== id)
    }, 2800)
  }

  return { dark, toasts, globalSearch, toggleTheme, toast }
})

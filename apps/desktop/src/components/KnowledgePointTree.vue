<script setup lang="ts">
import { computed, ref } from 'vue'
import type { KnowledgePointDto } from '../types'

const props = withDefaults(defineProps<{
  nodes: KnowledgePointDto[]
  modelValue: string[]
  manageable?: boolean
  compact?: boolean
}>(), { manageable: false, compact: false })

const emit = defineEmits<{
  update: [ids: string[]]
  refresh: []
  create: [name: string, parentId: string | null]
  remove: [id: string]
  rename: [id: string, name: string]
}>()

const nameDraft = ref('')
const parentDraft = ref<string | null>(null)
const editingId = ref<string | null>(null)
const editName = ref('')

interface Row { node: KnowledgePointDto; depth: number }

const rows = computed<Row[]>(() => {
  const byParent = new Map<string | null, KnowledgePointDto[]>()
  const ids = new Set(props.nodes.map((n) => n.id))
  for (const node of props.nodes) {
    const parent = node.parent_id && ids.has(node.parent_id) ? node.parent_id : null
    const list = byParent.get(parent) ?? []
    list.push(node)
    byParent.set(parent, list)
  }
  for (const list of byParent.values()) {
    list.sort((a, b) => a.sort_order - b.sort_order || a.name.localeCompare(b.name, 'zh-CN'))
  }
  const out: Row[] = []
  const seen = new Set<string>()
  function walk(parent: string | null, depth: number) {
    for (const node of byParent.get(parent) ?? []) {
      if (seen.has(node.id)) continue
      seen.add(node.id)
      out.push({ node, depth })
      walk(node.id, depth + 1)
    }
  }
  walk(null, 0)
  for (const node of props.nodes) if (!seen.has(node.id)) out.push({ node, depth: 0 })
  return out
})

function toggle(id: string) {
  const set = new Set(props.modelValue)
  if (set.has(id)) set.delete(id)
  else set.add(id)
  emit('update', Array.from(set))
}

function pathLabel(id: string): string {
  const byId = new Map(props.nodes.map((n) => [n.id, n]))
  const parts: string[] = []
  let cur = byId.get(id)
  while (cur && parts.length < 6) {
    parts.unshift(cur.name)
    cur = cur.parent_id ? byId.get(cur.parent_id) : undefined
  }
  return parts.join(' / ')
}

function startEdit(node: KnowledgePointDto) {
  editingId.value = node.id
  editName.value = node.name
}

async function submitCreate() {
  const name = nameDraft.value.trim()
  if (!name) return
  emit('create', name, parentDraft.value)
  nameDraft.value = ''
  parentDraft.value = null
}

async function submitRename(id: string) {
  const name = editName.value.trim()
  if (!name) return
  emit('rename', id, name)
  editingId.value = null
}
</script>

<template>
  <div class="kp-tree" :class="{ compact }">
    <div v-if="rows.length === 0" class="kp-empty">暂无知识点;旧标签会自动迁移为根知识点</div>
    <div v-for="row in rows" :key="row.node.id" class="kp-row"
      :style="{ paddingLeft: `${row.depth * 16 + 4}px` }">
      <label class="kp-label">
        <input type="checkbox" :checked="modelValue.includes(row.node.id)"
          @change="toggle(row.node.id)" />
        <template v-if="editingId === row.node.id">
          <input v-model="editName" class="inp kp-edit" maxlength="64" @keyup.enter="submitRename(row.node.id)" />
        </template>
        <span v-else>{{ row.depth > 0 ? '└ ' : '' }}{{ row.node.name }}</span>
      </label>
      <template v-if="manageable">
        <button v-if="editingId === row.node.id" class="mini-btn" @click="submitRename(row.node.id)">保存</button>
        <button v-else class="mini-btn" title="重命名" @click="startEdit(row.node)">改</button>
        <button class="mini-btn" title="添加子知识点" @click="parentDraft = row.node.id">＋子</button>
        <button class="mini-btn" title="删除知识点" @click="emit('remove', row.node.id)">×</button>
      </template>
    </div>
    <div v-if="manageable" class="kp-add">
      <input v-model="nameDraft" class="inp" placeholder="新知识点名称" maxlength="64" />
      <select v-model="parentDraft" class="inp kp-parent">
        <option :value="null">作为根节点</option>
        <option v-for="row in rows" :key="row.node.id" :value="row.node.id">
          {{ pathLabel(row.node.id) }} 的子节点
        </option>
      </select>
      <button class="btn btn-outline sm" :disabled="!nameDraft.trim()" @click="submitCreate">添加</button>
    </div>
  </div>
</template>

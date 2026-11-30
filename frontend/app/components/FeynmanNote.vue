<script setup lang="ts">
import type { Note } from '~/types/api'

const props = withDefaults(defineProps<{
  targetType: 'question' | 'card'
  targetId: string
  /** Pre-loaded text (e.g. from a bulk fetch); skips the per-note request. */
  initial?: string
  autoload?: boolean
}>(), { initial: '', autoload: true })

const { api } = useApi()
const content = ref(props.initial)
const saved = ref(false)
const error = ref('')
let timer: ReturnType<typeof setTimeout> | undefined
let lastSaved = props.initial

async function load() {
  content.value = ''
  lastSaved = ''
  if (!props.autoload) {
    content.value = props.initial
    lastSaved = props.initial
    return
  }
  try {
    const notes = await api<Note[]>('/notes', {
      query: { target_type: props.targetType, target_ids: props.targetId },
    })
    content.value = notes[0]?.content ?? ''
    lastSaved = content.value
  }
  catch {
    // the field simply starts empty when notes cannot be loaded
  }
}

watch(() => props.targetId, load, { immediate: true })
watch(() => props.initial, (v) => {
  if (!props.autoload) {
    content.value = v
    lastSaved = v
  }
})

async function save() {
  if (content.value.trim() === lastSaved.trim()) return
  error.value = ''
  try {
    await api(`/notes/${props.targetType}/${props.targetId}`, { method: 'PUT', body: { content: content.value } })
    lastSaved = content.value
    saved.value = true
    clearTimeout(timer)
    timer = setTimeout(() => (saved.value = false), 2000)
  }
  catch (e) {
    error.value = errorMessage(e)
  }
}

onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <section>
    <h3 class="mb-2 text-sm font-medium">
      Giải thích theo cách của bạn
    </h3>
    <textarea
      v-model="content"
      rows="4"
      maxlength="4000"
      aria-label="Giải thích theo cách của bạn"
      class="w-full rounded-[12px] border border-border px-3 py-2 text-sm outline-none focus:border-accent"
      @blur="save"
    />
    <p class="mt-1 h-4 text-xs" :class="error ? 'text-error' : 'text-muted'" role="status">
      {{ error || (saved ? 'Đã lưu' : '') }}
    </p>
  </section>
</template>

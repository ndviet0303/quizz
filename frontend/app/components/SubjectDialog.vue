<script setup lang="ts">
import type { SubjectSummary } from '~/types/api'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ subject?: SubjectSummary | null }>()
const emit = defineEmits<{ saved: [SubjectSummary] }>()

const { api } = useApi()
const name = ref('')
const error = ref('')
const busy = ref(false)

watch(open, (isOpen) => {
  if (isOpen) {
    name.value = props.subject?.name ?? ''
    error.value = ''
  }
})

async function save() {
  busy.value = true
  error.value = ''
  try {
    const saved = props.subject
      ? await api<SubjectSummary>(`/subjects/${props.subject.id}`, { method: 'PATCH', body: { name: name.value } })
      : await api<SubjectSummary>('/subjects', { method: 'POST', body: { name: name.value } })
    open.value = false
    emit('saved', saved)
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <UiDialog v-model="open" :title="subject ? 'Đổi tên môn học' : 'Thêm môn học'">
    <form class="space-y-4" @submit.prevent="save">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Tên môn học</span>
        <UiInput v-model="name" maxlength="120" required placeholder="Ví dụ: Tiếng Nhật" />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <UiButton data-close @click="open = false">
          Hủy
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy || !name.trim()">
          {{ subject ? 'Lưu' : 'Thêm môn học' }}
        </UiButton>
      </div>
    </form>
  </UiDialog>
</template>

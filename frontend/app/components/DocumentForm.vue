<script setup lang="ts">
import type { BankSummary, BankDetail, DocumentFull, LibraryTemplate, Pricing, TemplateRef } from '~/types/api'

const props = defineProps<{ doc?: DocumentFull }>()
const emit = defineEmits<{ saved: [id: string] }>()

const { api } = useApi()
const form = reactive({
  title: props.doc?.title ?? '',
  content_md: props.doc?.content_md ?? '',
  template_id: props.doc?.template_id ?? '',
  is_public: props.doc?.is_public ?? false,
  pricing: (props.doc?.pricing ?? 'free') as Pricing,
  school: props.doc?.school ?? '',
})
const error = ref('')
const busy = ref(false)
const deleteOpen = ref(false)

// own templates (any visibility) plus everyone's public ones
const templates = ref<TemplateRef[]>([])
onMounted(async () => {
  try {
    const [banks, pub] = await Promise.all([api<BankSummary[]>('/banks'), api<LibraryTemplate[]>('/library/templates')])
    const own = await Promise.all(banks.filter(b => b.template_count > 0).map(b => api<BankDetail>(`/banks/${b.id}`)))
    const all = [...own.flatMap(b => b.templates), ...pub]
    templates.value = [...new Map(all.map(t => [t.id, { id: t.id, name: t.name }])).values()]
  }
  catch {
    // the picker is optional; the rest of the form still works
  }
})

async function save() {
  busy.value = true
  error.value = ''
  const body = { ...form, template_id: form.template_id || null, school: form.school.trim() || null }
  try {
    const saved = props.doc
      ? await api<DocumentFull>(`/documents/${props.doc.id}`, { method: 'PATCH', body })
      : await api<DocumentFull>('/documents', { method: 'POST', body })
    emit('saved', saved.id)
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}

async function remove() {
  await api(`/documents/${props.doc!.id}`, { method: 'DELETE' })
  await navigateTo('/documents')
}
</script>

<template>
  <form class="grid gap-8 lg:grid-cols-2" @submit.prevent="save">
    <div class="space-y-4">
      <label class="block space-y-1 text-sm"><span>Tiêu đề</span><UiInput v-model="form.title" /></label>
      <label class="block space-y-1 text-sm">
        <span>Nội dung (Markdown)</span>
        <textarea
          v-model="form.content_md"
          rows="16"
          class="w-full rounded-[12px] border border-border bg-white p-3 font-mono text-sm outline-none focus:border-accent"
        />
      </label>
      <label class="block space-y-1 text-sm">
        <span>Mẫu luyện tập kèm theo</span>
        <UiSelect v-model="form.template_id">
          <option value="">Không kèm mẫu</option>
          <option v-for="t in templates" :key="t.id" :value="t.id">{{ t.name }}</option>
        </UiSelect>
      </label>
      <label class="flex items-center gap-2 text-sm">
        <input v-model="form.is_public" type="checkbox"> Công khai
      </label>
      <label class="block space-y-1 text-sm">
        <span>Giá</span>
        <UiSelect v-model="form.pricing">
          <option value="free">Miễn phí</option>
          <option value="freemium">Freemium</option>
        </UiSelect>
      </label>
      <label class="block space-y-1 text-sm">
        <span>Trường (tùy chọn)</span>
        <UiInput v-model="form.school" maxlength="100" placeholder="Ví dụ: ĐH Bách Khoa" />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex gap-2">
        <UiButton type="submit" variant="primary" :disabled="busy">
          Lưu tài liệu
        </UiButton>
        <UiButton v-if="doc" @click="deleteOpen = true">
          Xóa tài liệu
        </UiButton>
      </div>
    </div>
    <div>
      <h2 class="mb-2 text-xs font-semibold text-muted">
        Xem trước
      </h2>
      <MarkdownView :source="form.content_md" />
    </div>

    <ConfirmDialog
      v-if="doc"
      v-model="deleteOpen"
      title="Xóa tài liệu"
      message="Bạn có chắc chắn muốn xóa tài liệu này không?"
      confirm-label="Xóa tài liệu"
      :handler="remove"
    />
  </form>
</template>

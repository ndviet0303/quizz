<script setup lang="ts">
import type { BankDetail, DeckDetail } from '~/types/api'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ kind: 'bank' | 'deck' }>()
const emit = defineEmits<{ imported: [id: string] }>()

const { api } = useApi()
const { importTick } = useUi()
const { subjects, refresh } = useSubjects()
const file = ref<File | null>(null)
const subjectId = ref('')
const name = ref('')
const error = ref('')
const busy = ref(false)
const isBank = computed(() => props.kind === 'bank')

watch(open, (isOpen) => {
  if (!isOpen) return
  file.value = null
  name.value = ''
  error.value = ''
  if (!subjects.value.length) refresh()
  const route = useRoute()
  subjectId.value = (route.query.subject as string) || subjectId.value || subjects.value[0]?.id || ''
})

watch(subjects, (list) => {
  if (!subjectId.value && list.length) subjectId.value = list[0]!.id
})

function pick(e: Event) {
  file.value = (e.target as HTMLInputElement).files?.[0] ?? null
}

async function submit() {
  if (!file.value) return
  busy.value = true
  error.value = ''
  const form = new FormData()
  form.append('file', file.value)
  if (subjectId.value) form.append('subject_id', subjectId.value)
  if (name.value.trim()) form.append(isBank.value ? 'bank_name' : 'title', name.value.trim())
  try {
    if (isBank.value) {
      const bank = await api<BankDetail>('/banks/import', { method: 'POST', body: form })
      open.value = false
      await refresh()
      importTick.value++
      emit('imported', bank.id)
      await navigateTo(`/exams?subject=${bank.subject_id}`)
    }
    else {
      const deck = await api<DeckDetail>('/decks/import', { method: 'POST', body: form })
      open.value = false
      importTick.value++
      emit('imported', deck.id)
      await navigateTo('/flashcards')
    }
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
  <UiDialog v-model="open" :title="isBank ? 'Import ngân hàng câu hỏi' : 'Import bộ thẻ'">
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Tệp .json hoặc .xlsx (tối đa 5 MB)</span>
        <input
          type="file"
          accept=".json,.xlsx"
          data-testid="import-file"
          class="block w-full text-sm file:mr-3 file:rounded-[12px] file:border file:border-border file:bg-white file:px-3 file:py-2 file:text-sm"
          @change="pick"
        >
      </label>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Môn học{{ isBank ? '' : ' (tùy chọn)' }}</span>
        <select
          v-model="subjectId"
          class="h-10 w-full rounded-[12px] border border-border bg-white px-3 text-sm outline-none focus:border-accent"
        >
          <option v-if="!isBank" value="">
            Không chọn
          </option>
          <option v-for="s in subjects" :key="s.id" :value="s.id">
            {{ s.name }}
          </option>
        </select>
      </label>
      <p v-if="isBank && !subjects.length" class="text-sm text-muted">
        Hãy thêm một môn học trước khi import.
      </p>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">{{ isBank ? 'Tên ngân hàng (tùy chọn)' : 'Tên bộ thẻ (tùy chọn)' }}</span>
        <UiInput v-model="name" maxlength="200" />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <UiButton data-close @click="open = false">
          Hủy
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy || !file || (isBank && !subjectId)">
          Import
        </UiButton>
      </div>
    </form>
  </UiDialog>
</template>

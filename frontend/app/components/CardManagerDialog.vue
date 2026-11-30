<script setup lang="ts">
import type { Flashcard } from '~/types/api'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ deckId: string, cards: Flashcard[] }>()
const emit = defineEmits<{ changed: [] }>()

const { api } = useApi()
const editing = ref<Flashcard | null>(null)
const form = reactive({ kanji: '', hiragana: '', text: '', image_url: '', meaning: '', note: '', example: '' })
const error = ref('')
const busy = ref(false)

function reset(card: Flashcard | null) {
  editing.value = card
  form.kanji = card?.front.kanji ?? ''
  form.hiragana = card?.front.hiragana ?? ''
  form.text = card?.front.text ?? ''
  form.image_url = card?.front.image_url ?? ''
  form.meaning = card?.back.meaning ?? ''
  form.note = card?.back.note ?? ''
  form.example = card?.back.example ?? ''
  error.value = ''
}

watch(open, (isOpen) => {
  if (isOpen) reset(null)
})

async function save() {
  busy.value = true
  error.value = ''
  const body = {
    front: { kanji: form.kanji, hiragana: form.hiragana, text: form.text, image_url: form.image_url },
    back: { meaning: form.meaning, note: form.note, example: form.example },
  }
  try {
    if (editing.value) await api(`/cards/${editing.value.id}`, { method: 'PATCH', body })
    else await api(`/decks/${props.deckId}/cards`, { method: 'POST', body })
    reset(null)
    emit('changed')
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}

async function remove(card: Flashcard) {
  error.value = ''
  try {
    await api(`/cards/${card.id}`, { method: 'DELETE' })
    if (editing.value?.id === card.id) reset(null)
    emit('changed')
  }
  catch (e) {
    error.value = errorMessage(e)
  }
}

const label = (c: Flashcard) => [c.front.kanji, c.front.hiragana, c.front.text].filter(Boolean).join(' · ') || 'Thẻ hình ảnh'
</script>

<template>
  <UiDialog v-model="open" title="Quản lý thẻ">
    <ul class="mb-6 max-h-56 divide-y divide-border/60 overflow-y-auto text-sm">
      <li v-for="c in cards" :key="c.id" class="flex items-center justify-between gap-3 py-2">
        <span class="min-w-0 truncate">{{ label(c) }} <span class="text-muted">— {{ c.back.meaning }}</span></span>
        <span class="flex shrink-0 gap-1">
          <UiButton size="sm" variant="ghost" @click="reset(c)">Sửa</UiButton>
          <UiButton size="sm" variant="ghost" @click="remove(c)">Xóa</UiButton>
        </span>
      </li>
      <li v-if="!cards.length" class="py-2 text-muted">
        Bộ thẻ này chưa có thẻ nào.
      </li>
    </ul>

    <form class="space-y-3 border-t border-border pt-4" @submit.prevent="save">
      <h3 class="text-sm font-medium">
        {{ editing ? 'Sửa thẻ' : 'Thêm thẻ mới' }}
      </h3>
      <div class="grid grid-cols-2 gap-3 text-sm">
        <label class="space-y-1"><span>Kanji</span><UiInput v-model="form.kanji" /></label>
        <label class="space-y-1"><span>Hiragana</span><UiInput v-model="form.hiragana" /></label>
        <label class="space-y-1"><span>Văn bản mặt trước</span><UiInput v-model="form.text" /></label>
        <label class="space-y-1"><span>Link ảnh</span><UiInput v-model="form.image_url" /></label>
        <label class="col-span-2 space-y-1"><span>Nghĩa</span><UiInput v-model="form.meaning" /></label>
        <label class="space-y-1"><span>Ghi chú</span><UiInput v-model="form.note" /></label>
        <label class="space-y-1"><span>Ví dụ</span><UiInput v-model="form.example" /></label>
      </div>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2">
        <UiButton v-if="editing" @click="reset(null)">
          Hủy sửa
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy">
          {{ editing ? 'Lưu thẻ' : 'Thêm thẻ' }}
        </UiButton>
      </div>
    </form>
    <div class="mt-6 flex justify-end">
      <UiButton data-close @click="open = false">
        Đóng
      </UiButton>
    </div>
  </UiDialog>
</template>

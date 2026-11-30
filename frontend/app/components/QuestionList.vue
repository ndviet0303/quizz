<script setup lang="ts">
import type { MenuItem } from './ContextMenu.vue'
import type { Question } from '~/types/api'

const props = defineProps<{ questions: Question[] }>()
const emit = defineEmits<{ edit: [Question], remove: [Question] }>()

const search = ref('')
const chapter = ref('')
const type = ref('')

const chapters = computed(() => [...new Set(props.questions.map(q => q.chapter).filter((c): c is string => !!c))])
const typeLabel: Record<string, string> = { single: 'Một đáp án', multiple: 'Nhiều đáp án', fill_in_blank: 'Điền vào chỗ trống' }

const shown = computed(() => {
  const q = search.value.trim().toLowerCase()
  return props.questions.filter(item =>
    (!q || item.question.toLowerCase().includes(q))
    && (!chapter.value || item.chapter === chapter.value)
    && (!type.value || item.question_type === type.value),
  )
})

const menu: MenuItem[] = [
  { key: 'edit', label: 'Sửa câu hỏi' },
  { key: 'delete', label: 'Xóa câu hỏi', danger: true },
]

function onMenu(q: Question, key: string) {
  if (key === 'edit') emit('edit', q)
  else emit('remove', q)
}
</script>

<template>
  <div>
    <div class="mb-6 grid grid-cols-[1fr_200px_200px] gap-3">
      <UiInput v-model="search" type="search" placeholder="Tìm câu hỏi" aria-label="Tìm câu hỏi" />
      <UiSelect v-model="chapter" aria-label="Lọc theo chương">
        <option value="">Tất cả chương</option>
        <option v-for="c in chapters" :key="c" :value="c">{{ c }}</option>
      </UiSelect>
      <UiSelect v-model="type" aria-label="Lọc theo hình thức">
        <option value="">Tất cả hình thức</option>
        <option v-for="(label, key) in typeLabel" :key="key" :value="key">{{ label }}</option>
      </UiSelect>
    </div>
    <p v-if="!shown.length" class="py-12 text-center text-sm text-muted">
      {{ questions.length ? 'Không có câu hỏi nào khớp bộ lọc.' : 'Ngân hàng này chưa có câu hỏi nào.' }}
    </p>
    <ol class="divide-y divide-border/60">
      <li v-for="q in shown" :key="q.id" data-testid="question-row">
        <ContextMenu :items="menu" @select="(k: string) => onMenu(q, k)">
          <div class="flex gap-4 py-4 pr-12">
            <span class="w-8 shrink-0 text-sm text-muted">{{ q.position }}</span>
            <div class="min-w-0 flex-1 space-y-1.5">
              <MarkdownView :source="q.question" />
              <p class="text-xs text-muted">
                {{ typeLabel[q.question_type] }}<template v-if="q.chapter"> · {{ q.chapter }}</template> · Độ khó {{ q.difficulty }}
              </p>
            </div>
          </div>
        </ContextMenu>
      </li>
    </ol>
  </div>
</template>

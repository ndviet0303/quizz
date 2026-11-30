<script setup lang="ts">
import type { Question, QuestionType } from '~/types/api'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ bankId: string, question?: Question | null }>()
const emit = defineEmits<{ saved: [] }>()

const { api } = useApi()
const text = ref('')
const questionType = ref<QuestionType>('single')
const chapter = ref('')
const rule = ref('default')
const difficulty = ref('1')
const imageUrl = ref('')
const choices = ref<{ text: string, correct: boolean }[]>([])
const variants = ref('')
const explanation = ref('')
const error = ref('')
const busy = ref(false)

const hasChoices = computed(() => questionType.value !== 'fill_in_blank')

function blankChoices() {
  return [{ text: '', correct: true }, { text: '', correct: false }]
}

watch(open, (isOpen) => {
  if (!isOpen) return
  error.value = ''
  const q = props.question
  text.value = q?.question ?? ''
  questionType.value = q?.question_type ?? 'single'
  chapter.value = q?.chapter ?? ''
  rule.value = q?.type ?? 'default'
  difficulty.value = q?.difficulty ?? '1'
  imageUrl.value = q?.image_url ?? ''
  explanation.value = q?.explanation ?? ''
  const answers = q ? ([] as string[]).concat(q.answer) : []
  choices.value = q?.choices?.length
    ? q.choices.map(c => ({ text: c, correct: answers.includes(c) }))
    : blankChoices()
  variants.value = q && q.question_type === 'fill_in_blank' ? answers.join('\n') : ''
})

function markCorrect(i: number) {
  if (questionType.value === 'single') choices.value.forEach((c, j) => (c.correct = i === j))
  else choices.value[i]!.correct = !choices.value[i]!.correct
}

watch(questionType, (t) => {
  // switching to a single answer keeps only the first marked choice
  if (t === 'single') {
    const first = choices.value.findIndex(c => c.correct)
    choices.value.forEach((c, i) => (c.correct = i === Math.max(first, 0)))
  }
})

async function save() {
  error.value = ''
  if (!text.value.trim()) {
    error.value = 'Vui lòng nhập nội dung câu hỏi.'
    return
  }
  const filled = choices.value.filter(c => c.text.trim())
  let body: Record<string, unknown> = {
    type: rule.value.trim() || 'default',
    question_type: questionType.value,
    difficulty: difficulty.value.trim() || '1',
    chapter: chapter.value.trim() || null,
    question: text.value,
    image_url: imageUrl.value.trim() || null,
    explanation: explanation.value.trim() || null,
  }
  if (hasChoices.value) {
    const correct = filled.filter(c => c.correct).map(c => c.text.trim())
    body = {
      ...body,
      choices: filled.map(c => c.text.trim()),
      answer: questionType.value === 'single' ? (correct[0] ?? '') : correct,
    }
  }
  else {
    body = { ...body, choices: null, answer: variants.value.split('\n').map(v => v.trim()).filter(Boolean) }
  }
  busy.value = true
  try {
    if (props.question) await api(`/questions/${props.question.id}`, { method: 'PATCH', body })
    else await api(`/banks/${props.bankId}/questions`, { method: 'POST', body })
    open.value = false
    emit('saved')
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
  <UiDialog v-model="open" :title="question ? 'Sửa câu hỏi' : 'Thêm câu hỏi mới'">
    <form class="space-y-4" novalidate @submit.prevent="save">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Câu hỏi</span>
        <textarea
          v-model="text"
          rows="3"
          class="w-full rounded-[12px] border border-border px-3 py-2 text-sm outline-none focus:border-accent"
        />
      </label>
      <div class="grid grid-cols-2 gap-4">
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Hình thức câu hỏi</span>
          <UiSelect v-model="questionType">
            <option value="single">Một đáp án</option>
            <option value="multiple">Nhiều đáp án</option>
            <option value="fill_in_blank">Điền vào chỗ trống</option>
          </UiSelect>
        </label>
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Chương / Chủ đề</span>
          <UiInput v-model="chapter" />
        </label>
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Nhãn phân loại (Rule)</span>
          <UiInput v-model="rule" />
        </label>
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Độ khó</span>
          <UiInput v-model="difficulty" />
        </label>
      </div>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Link Ảnh (tuỳ chọn)</span>
        <UiInput v-model="imageUrl" placeholder="/images/hinh.png hoặc https://…" />
      </label>

      <fieldset v-if="hasChoices" class="space-y-2">
        <legend class="mb-1 text-sm font-medium">
          Lựa chọn · Đáp án đúng
        </legend>
        <div v-for="(c, i) in choices" :key="i" class="flex items-center gap-2">
          <input
            :type="questionType === 'single' ? 'radio' : 'checkbox'"
            :checked="c.correct"
            :aria-label="`Đáp án đúng: lựa chọn ${i + 1}`"
            @change="markCorrect(i)"
          >
          <UiInput v-model="c.text" :aria-label="`Lựa chọn ${i + 1}`" :placeholder="`Lựa chọn ${i + 1}`" />
          <UiButton v-if="choices.length > 2" size="sm" variant="ghost" @click="choices.splice(i, 1)">
            Xóa
          </UiButton>
        </div>
        <UiButton size="sm" @click="choices.push({ text: '', correct: false })">
          Thêm lựa chọn
        </UiButton>
      </fieldset>
      <label v-else class="block space-y-1.5 text-sm">
        <span class="font-medium">Đáp án đúng (mỗi dòng một cách viết được chấp nhận)</span>
        <textarea
          v-model="variants"
          rows="3"
          class="w-full rounded-[12px] border border-border px-3 py-2 text-sm outline-none focus:border-accent"
        />
      </label>

      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Giải thích</span>
        <textarea
          v-model="explanation"
          rows="3"
          class="w-full rounded-[12px] border border-border px-3 py-2 text-sm outline-none focus:border-accent"
        />
      </label>

      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <UiButton data-close @click="open = false">
          Hủy
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy">
          Lưu câu hỏi
        </UiButton>
      </div>
    </form>
  </UiDialog>
</template>

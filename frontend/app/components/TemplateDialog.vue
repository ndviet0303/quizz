<script setup lang="ts">
import type { ExamRule, Pricing, Question, Template } from '~/types/api'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ bankId: string, template?: Template | null, questions: Question[] }>()
const emit = defineEmits<{ saved: [] }>()

const { api } = useApi()
const name = ref('')
const description = ref('')
const mode = ref<'practice' | 'exam'>('practice')
const minutes = ref<string | number>('')
const shuffleQuestions = ref(true)
const shuffleAnswers = ref(true)
const rules = ref<ExamRule[]>([])
const isPublic = ref(false)
const pricing = ref<Pricing>('free')
const school = ref('')
const error = ref('')
const busy = ref(false)

const types = computed(() => ['default', ...new Set(props.questions.map(q => q.type).filter(t => t !== 'default'))])
const chapters = computed(() => [...new Set(props.questions.map(q => q.chapter).filter((c): c is string => !!c))])
const difficulties = computed(() => [...new Set(props.questions.map(q => q.difficulty))])

function blankRule(): ExamRule {
  return { type: 'default', count: 10, chapter: '', difficulty: '' }
}

watch(open, (isOpen) => {
  if (!isOpen) return
  error.value = ''
  const t = props.template
  name.value = t?.name ?? ''
  description.value = t?.description ?? ''
  mode.value = t?.mode ?? 'practice'
  minutes.value = t?.time_limit_seconds ? Math.round(t.time_limit_seconds / 60) : ''
  shuffleQuestions.value = t?.shuffle_questions ?? true
  shuffleAnswers.value = t?.shuffle_answers ?? true
  rules.value = t ? t.rules.map(r => ({ ...r, chapter: r.chapter ?? '', difficulty: r.difficulty ?? '' })) : [blankRule()]
  isPublic.value = t?.is_public ?? false
  pricing.value = t?.pricing ?? 'free'
  school.value = t?.school ?? ''
})

async function save() {
  busy.value = true
  error.value = ''
  const mins = Number(minutes.value)
  const body = {
    name: name.value,
    description: description.value.trim() || null,
    mode: mode.value,
    time_limit_seconds: minutes.value !== '' && mins > 0 ? Math.round(mins * 60) : null,
    shuffle_questions: shuffleQuestions.value,
    shuffle_answers: shuffleAnswers.value,
    rules: rules.value.map(r => ({
      type: r.type,
      count: Number(r.count),
      chapter: r.chapter || null,
      difficulty: r.difficulty || null,
    })),
  }
  try {
    const publish = { is_public: isPublic.value, pricing: pricing.value, school: school.value.trim() || null }
    if (props.template) {
      await api(`/templates/${props.template.id}`, { method: 'PATCH', body: { ...body, ...publish } })
    }
    else {
      const created = await api<Template>(`/banks/${props.bankId}/templates`, { method: 'POST', body })
      if (isPublic.value || pricing.value !== 'free' || publish.school) {
        await api(`/templates/${created.id}`, { method: 'PATCH', body: publish })
      }
    }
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
  <UiDialog v-model="open" :title="template ? 'Sửa mẫu đề' : 'Mẫu đề mới'">
    <form class="space-y-4" @submit.prevent="save">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Tên mẫu đề</span>
        <UiInput v-model="name" maxlength="120" required placeholder="Ví dụ: Thi thử 45 phút" />
      </label>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Mô tả (tùy chọn)</span>
        <UiInput v-model="description" placeholder="Mô tả ngắn gọn về mục đích bài thi" />
      </label>
      <div class="grid grid-cols-2 gap-4">
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Chế độ làm bài</span>
          <UiSelect v-model="mode">
            <option value="practice">Ôn tập (hiện đáp án ngay)</option>
            <option value="exam">Thi thử (chấm điểm sau khi nộp)</option>
          </UiSelect>
        </label>
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Giới hạn thời gian (phút)</span>
          <UiInput v-model="minutes" type="number" min="1" step="1" placeholder="Không giới hạn" />
        </label>
      </div>
      <div class="flex gap-6 text-sm">
        <label class="inline-flex items-center gap-2"><input v-model="shuffleQuestions" type="checkbox"> Trộn thứ tự câu hỏi</label>
        <label class="inline-flex items-center gap-2"><input v-model="shuffleAnswers" type="checkbox"> Trộn thứ tự đáp án</label>
      </div>

      <fieldset class="space-y-3">
        <legend class="mb-1 text-sm font-medium">
          Quy tắc lấy câu hỏi
        </legend>
        <div v-for="(rule, i) in rules" :key="i" class="grid grid-cols-[1fr_88px_1fr_1fr_auto] items-end gap-2">
          <label class="space-y-1 text-xs text-muted">
            <span>Loại câu hỏi</span>
            <UiSelect v-model="rule.type">
              <option v-for="t in types" :key="t" :value="t">{{ t === 'default' ? 'Tất cả loại' : t }}</option>
            </UiSelect>
          </label>
          <label class="space-y-1 text-xs text-muted">
            <span>Số câu</span>
            <UiInput v-model="rule.count" type="number" min="1" required />
          </label>
          <label class="space-y-1 text-xs text-muted">
            <span>Chương</span>
            <UiSelect v-model="rule.chapter">
              <option value="">Tất cả chương</option>
              <option v-for="c in chapters" :key="c" :value="c">{{ c }}</option>
            </UiSelect>
          </label>
          <label class="space-y-1 text-xs text-muted">
            <span>Độ khó</span>
            <UiSelect v-model="rule.difficulty">
              <option value="">Tất cả độ khó</option>
              <option v-for="d in difficulties" :key="d" :value="d">{{ d }}</option>
            </UiSelect>
          </label>
          <UiButton v-if="rules.length > 1" size="sm" variant="ghost" aria-label="Xóa quy tắc" @click="rules.splice(i, 1)">
            Xóa
          </UiButton>
        </div>
        <UiButton size="sm" @click="rules.push(blankRule())">
          Thêm quy tắc
        </UiButton>
      </fieldset>

      <div class="grid grid-cols-2 items-end gap-4 border-t border-border pt-4">
        <label class="inline-flex items-center gap-2 text-sm"><input v-model="isPublic" type="checkbox"> Công khai</label>
        <label class="block space-y-1.5 text-sm">
          <span class="font-medium">Gói</span>
          <UiSelect v-model="pricing" :disabled="!isPublic">
            <option value="free">Miễn phí</option>
            <option value="freemium">Freemium</option>
          </UiSelect>
        </label>
      </div>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Trường (tùy chọn, hiện trong thư viện)</span>
        <UiInput v-model="school" maxlength="100" :disabled="!isPublic" placeholder="Ví dụ: ĐH Bách Khoa" />
      </label>

      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <UiButton data-close @click="open = false">
          Hủy
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy || !name.trim()">
          Lưu mẫu đề
        </UiButton>
      </div>
    </form>
  </UiDialog>
</template>

<script setup lang="ts">
import type { Answer, Question, SessionDetail } from '~/types/api'

const { api } = useApi()
const { user } = useAuth()
const home = useHome()
const route = useRoute()
const id = route.params.sessionId as string

const session = ref<SessionDetail | null>(null)
const error = ref('')
const answers = ref<Record<string, Answer>>({})
const flagged = ref<string[]>([])
const checked = ref<string[]>([])
const index = ref(0)
const elapsed = ref(0)
const saveError = ref('')
const submitOpen = ref(false)
const submitting = ref(false)

const checkedKey = `exam-studio.checked.${id}`

async function load() {
  try {
    const s = await api<SessionDetail>(`/sessions/${id}`)
    if (s.status === 'completed') {
      await navigateTo(`/result/${id}`, { replace: true })
      return
    }
    session.value = s
    answers.value = { ...s.user_answers }
    flagged.value = [...s.flagged_question_ids]
    elapsed.value = s.elapsed_seconds
    checked.value = JSON.parse(localStorage.getItem(checkedKey) ?? '[]')
  }
  catch (e) {
    error.value = errorMessage(e)
  }
}
await load()

const questions = computed(() => session.value?.questions ?? [])
const current = computed<Question | undefined>(() => questions.value[index.value])
const isPractice = computed(() => session.value?.mode === 'practice')
const limit = computed(() => session.value?.time_limit_seconds ?? null)
const remaining = computed(() => (limit.value ? Math.max(0, limit.value - elapsed.value) : null))
const isChecked = computed(() => !!current.value && checked.value.includes(current.value.id))
const isTextQuestion = computed(() => !!current.value && (current.value.question_type === 'fill_in_blank' || !current.value.choices?.length))
const unanswered = computed(() => questions.value.filter(q => !isQuestionAttempted(answers.value[q.id])).length)

// ----- saving -----
let dirty = false
let saveTimer: ReturnType<typeof setTimeout> | undefined

async function save() {
  if (!dirty || submitting.value) return
  dirty = false
  try {
    await api(`/sessions/${id}`, {
      method: 'PATCH',
      body: { user_answers: answers.value, elapsed_seconds: elapsed.value, flagged_question_ids: flagged.value },
    })
    saveError.value = ''
  }
  catch (e) {
    if (e instanceof ApiError && e.status === 409) {
      await navigateTo(`/result/${id}`, { replace: true })
      return
    }
    dirty = true
    saveError.value = errorMessage(e)
  }
}

function scheduleSave(delay: number) {
  dirty = true
  clearTimeout(saveTimer)
  saveTimer = setTimeout(save, delay)
}

// ----- answering -----
function setSingle(q: Question, choice: string) {
  answers.value[q.id] = choice
  scheduleSave(0)
}

function toggleMulti(q: Question, choice: string) {
  const picked = new Set(([] as string[]).concat(answers.value[q.id] ?? []))
  if (picked.has(choice)) picked.delete(choice)
  else picked.add(choice)
  answers.value[q.id] = (q.choices ?? []).filter(c => picked.has(c))
  scheduleSave(0)
}

function setText(q: Question, value: string) {
  answers.value[q.id] = value
  scheduleSave(500)
}

function toggleFlag() {
  const qid = current.value!.id
  flagged.value = flagged.value.includes(qid) ? flagged.value.filter(f => f !== qid) : [...flagged.value, qid]
  scheduleSave(0)
}

function checkAnswer() {
  if (!current.value || isChecked.value) return
  checked.value = [...checked.value, current.value.id]
  localStorage.setItem(checkedKey, JSON.stringify(checked.value))
}

function selected(q: Question, choice: string) {
  const a = answers.value[q.id]
  return Array.isArray(a) ? a.includes(choice) : a === choice
}

const verdict = computed(() => (current.value ? isQuestionCorrect(current.value, answers.value[current.value.id]) : false))

function choiceClass(q: Question, choice: string) {
  if (!isPractice.value || !isChecked.value) return 'border-border'
  const correct = ([] as string[]).concat(q.answer).includes(choice)
  if (correct) return 'border-success bg-success/10'
  return selected(q, choice) ? 'border-error bg-error/10' : 'border-border'
}

// ----- timer and submit -----
let tick: ReturnType<typeof setInterval> | undefined
let heartbeat: ReturnType<typeof setInterval> | undefined

async function submit() {
  submitting.value = true
  clearInterval(tick)
  clearInterval(heartbeat)
  clearTimeout(saveTimer)
  try {
    await api(`/sessions/${id}`, {
      method: 'PATCH',
      body: { user_answers: answers.value, elapsed_seconds: elapsed.value, flagged_question_ids: flagged.value },
    })
    await api(`/sessions/${id}/submit`, { method: 'POST' })
    localStorage.removeItem(checkedKey)
    await navigateTo(`/result/${id}`)
  }
  catch (e) {
    if (e instanceof ApiError && e.status === 409) {
      await navigateTo(`/result/${id}`, { replace: true })
      return
    }
    submitting.value = false
    throw e
  }
}

onMounted(() => {
  if (!session.value) return
  tick = setInterval(() => {
    elapsed.value++
    if (remaining.value === 0 && !submitting.value) submit().catch(e => (saveError.value = errorMessage(e)))
  }, 1000)
  heartbeat = setInterval(() => scheduleSave(0), 10_000)
})

onBeforeUnmount(() => {
  clearInterval(tick)
  clearInterval(heartbeat)
  clearTimeout(saveTimer)
  if (dirty && !submitting.value) save()
})

function go(delta: number) {
  index.value = Math.min(questions.value.length - 1, Math.max(0, index.value + delta))
}

function stateOf(q: Question) {
  return isQuestionAttempted(answers.value[q.id]) ? 'answered' : 'empty'
}
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink :to="home.to" class="hover:text-foreground">
        {{ home.label }}
      </NuxtLink>
      <template v-if="session">
        <span>/</span>
        <NuxtLink v-if="user" :to="`/bank/${session.bank_id}`" class="truncate hover:text-foreground">
          {{ session.bank_title }}
        </NuxtLink>
        <span v-else class="truncate text-foreground">{{ session.bank_title }}</span>
      </template>
    </LayoutSlot>

    <div v-if="error" class="py-24 text-center">
      <p class="mb-4 text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton @click="navigateTo(home.to)">
        Về {{ home.label }}
      </UiButton>
    </div>

    <template v-else-if="session && current">
      <PageInspector>
        <section>
          <h3 class="mb-1 text-xs font-semibold text-muted">
            {{ limit ? 'Thời gian còn lại' : 'Thời gian đã làm' }}
          </h3>
          <p class="text-4xl font-semibold tabular-nums" data-testid="timer">
            {{ formatClock(limit ? remaining! : elapsed) }}
          </p>
        </section>
        <section>
          <h3 class="mb-2 text-xs font-semibold text-muted">
            Đánh dấu
          </h3>
          <UiButton class="w-full" @click="toggleFlag">
            {{ flagged.includes(current.id) ? 'Bỏ đánh dấu câu này' : 'Đánh dấu câu này' }}
          </UiButton>
        </section>
        <FeynmanNote v-if="user" target-type="question" :target-id="current.id" />
      </PageInspector>

      <h1 class="text-4xl font-semibold">
        {{ session.template_name }}
      </h1>
      <p class="mt-2 text-sm text-muted">
        {{ isPractice ? 'Ôn tập' : 'Thi thử' }} · Câu {{ index + 1 }}/{{ questions.length }}
      </p>
      <p v-if="saveError" class="mt-2 text-sm text-error" role="alert">
        {{ saveError }}
      </p>

      <nav class="my-6 flex flex-wrap gap-2" aria-label="Danh sách câu hỏi">
        <button
          v-for="(q, i) in questions"
          :key="q.id"
          type="button"
          :aria-label="`Câu ${i + 1}`"
          :aria-current="i === index ? 'true' : undefined"
          :data-state="stateOf(q)"
          :class="[
            'relative h-9 w-9 rounded-[10px] border text-xs transition-colors',
            i === index ? 'border-accent text-accent' : 'border-border',
            stateOf(q) === 'answered' ? 'bg-black/5 font-medium' : 'bg-white',
          ]"
          @click="index = i"
        >
          {{ i + 1 }}
          <span v-if="flagged.includes(q.id)" class="absolute right-1 top-1 h-1.5 w-1.5 rounded-full bg-warning" />
        </button>
      </nav>

      <section :key="current.id" class="max-w-3xl space-y-5">
        <MarkdownView :source="current.question" class="text-base" />
        <img v-if="current.image_url" :src="current.image_url" alt="" class="max-h-72 rounded-[12px]">

        <fieldset v-if="!isTextQuestion" :disabled="isPractice && isChecked" class="space-y-2">
          <legend class="sr-only">
            Lựa chọn
          </legend>
          <label
            v-for="c in current.choices"
            :key="c"
            :class="['flex cursor-pointer items-start gap-3 rounded-[12px] border px-4 py-3 text-sm', choiceClass(current, c)]"
          >
            <input
              :type="current.question_type === 'multiple' ? 'checkbox' : 'radio'"
              :name="current.id"
              :checked="selected(current, c)"
              class="mt-0.5"
              @change="current.question_type === 'multiple' ? toggleMulti(current, c) : setSingle(current, c)"
            >
            <span>{{ c }}</span>
          </label>
        </fieldset>
        <UiInput
          v-else
          :model-value="(answers[current.id] as string | undefined) ?? ''"
          :disabled="isPractice && isChecked"
          placeholder="Nhập câu trả lời"
          aria-label="Câu trả lời"
          @update:model-value="(v: string | number | undefined) => setText(current!, String(v ?? ''))"
        />

        <div v-if="isPractice" class="space-y-3">
          <UiButton v-if="!isChecked" :disabled="!isQuestionAttempted(answers[current.id])" @click="checkAnswer">
            Kiểm tra đáp án
          </UiButton>
          <div v-else class="space-y-2 text-sm" role="status">
            <p :class="verdict ? 'font-medium text-success' : 'font-medium text-error'">
              {{ verdict ? 'Chính xác!' : 'Chưa đúng.' }}
            </p>
            <p v-if="!verdict">
              Đáp án đúng: <span class="font-medium">{{ answerText(current.answer) }}</span>
            </p>
            <div v-if="current.explanation">
              <p class="mb-1 text-xs font-semibold text-muted">
                Giải thích
              </p>
              <MarkdownView :source="current.explanation" />
            </div>
          </div>
        </div>
      </section>

      <div class="mt-8 flex max-w-3xl items-center justify-between">
        <div class="flex gap-2">
          <UiButton :disabled="index === 0" @click="go(-1)">
            Câu trước
          </UiButton>
          <UiButton :disabled="index === questions.length - 1" @click="go(1)">
            Câu tiếp
          </UiButton>
        </div>
        <UiButton variant="primary" @click="submitOpen = true">
          Nộp bài
        </UiButton>
      </div>

      <ConfirmDialog
        v-model="submitOpen"
        title="Nộp bài"
        :message="unanswered ? `Bạn còn ${unanswered} câu chưa làm. Bạn có chắc chắn muốn nộp bài không?` : 'Bạn có chắc chắn muốn nộp bài không?'"
        confirm-label="Nộp bài"
        :handler="submit"
      />
    </template>
  </div>
</template>

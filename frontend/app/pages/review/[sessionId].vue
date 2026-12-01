<script setup lang="ts">
import type { Note, Question, SessionDetail } from '~/types/api'

const { api } = useApi()
const { user } = useAuth()
const home = useHome()
const id = useRoute().params.sessionId as string
const session = ref<SessionDetail | null>(null)
const notes = ref<Record<string, string>>({})
const error = ref('')

try {
  session.value = await api<SessionDetail>(`/sessions/${id}`)
  if (user.value) {
    const ids = session.value.questions.map(q => q.id).join(',')
    const list = await api<Note[]>('/notes', { query: { target_type: 'question', target_ids: ids } })
    notes.value = Object.fromEntries(list.map(n => [n.target_id, n.content]))
  }
}
catch (e) {
  error.value = errorMessage(e)
}

function verdict(q: Question) {
  const a = session.value!.user_answers[q.id]
  if (!isQuestionAttempted(a)) return { text: 'Chưa làm', tone: 'text-muted' }
  return isQuestionCorrect(q, a) ? { text: 'Đúng', tone: 'text-success' } : { text: 'Sai', tone: 'text-error' }
}
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink :to="home.to" class="hover:text-foreground">
        {{ home.label }}
      </NuxtLink>
      <span>/</span>
      <NuxtLink :to="`/result/${id}`" class="hover:text-foreground">
        Kết quả bài thi
      </NuxtLink>
    </LayoutSlot>

    <p v-if="error" class="py-24 text-center text-sm text-error" role="alert">
      {{ error }}
    </p>
    <template v-else-if="session">
      <h1 class="text-4xl font-semibold">
        Xem lại bài làm
      </h1>
      <p class="mt-2 text-sm text-muted">
        {{ session.template_name }} · {{ session.bank_title }}
      </p>
      <ol class="mt-10 max-w-3xl space-y-10">
        <li v-for="(q, i) in session.questions" :key="q.id" data-testid="review-item">
          <div class="mb-2 flex items-baseline justify-between">
            <h2 class="text-lg font-semibold">
              Câu {{ i + 1 }}
            </h2>
            <span :class="['text-sm font-medium', verdict(q).tone]">{{ verdict(q).text }}</span>
          </div>
          <MarkdownView :source="q.question" />
          <img v-if="q.image_url" :src="q.image_url" alt="" class="mt-3 max-h-72 rounded-[12px]">
          <ul v-if="q.choices?.length" class="mt-3 space-y-1.5 text-sm">
            <li
              v-for="c in q.choices"
              :key="c"
              :class="[
                'rounded-[10px] border px-3 py-2',
                ([] as string[]).concat(q.answer).includes(c) ? 'border-success bg-success/10' : '',
                ([] as string[]).concat(session.user_answers[q.id] ?? []).includes(c) && !([] as string[]).concat(q.answer).includes(c) ? 'border-error bg-error/10' : 'border-border',
              ]"
            >
              {{ c }}
            </li>
          </ul>
          <dl class="mt-3 space-y-1 text-sm">
            <div class="flex gap-2">
              <dt class="text-muted">
                Bạn đã chọn:
              </dt>
              <dd>{{ answerText(session.user_answers[q.id]) || '—' }}</dd>
            </div>
            <div class="flex gap-2">
              <dt class="text-muted">
                Đáp án đúng:
              </dt>
              <dd class="font-medium">
                {{ answerText(q.answer) }}
              </dd>
            </div>
          </dl>
          <div v-if="q.explanation" class="mt-3">
            <p class="mb-1 text-xs font-semibold text-muted">
              Giải thích
            </p>
            <MarkdownView :source="q.explanation" />
          </div>
          <div v-if="user" class="mt-4">
            <FeynmanNote target-type="question" :target-id="q.id" :initial="notes[q.id] ?? ''" :autoload="false" />
          </div>
        </li>
      </ol>
    </template>
  </div>
</template>

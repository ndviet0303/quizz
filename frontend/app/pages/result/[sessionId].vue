<script setup lang="ts">
import type { SessionDetail } from '~/types/api'

const { api } = useApi()
const { user } = useAuth()
const home = useHome()
const id = useRoute().params.sessionId as string
const session = ref<SessionDetail | null>(null)
const error = ref('')

try {
  session.value = await api<SessionDetail>(`/sessions/${id}`)
  if (session.value.status !== 'completed') await navigateTo(`/exam/${id}`, { replace: true })
}
catch (e) {
  error.value = errorMessage(e)
}

const stats = computed(() => session.value
  ? [
      { label: 'Đúng', value: session.value.correct_count, tone: 'text-success' },
      { label: 'Sai', value: session.value.wrong_count, tone: 'text-error' },
      { label: 'Chưa làm', value: session.value.unattempted_count, tone: 'text-muted' },
    ]
  : [])
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink :to="home.to" class="hover:text-foreground">
        {{ home.label }}
      </NuxtLink>
      <template v-if="user">
        <span>/</span>
        <NuxtLink to="/history" class="hover:text-foreground">
          Lịch sử thi
        </NuxtLink>
      </template>
    </LayoutSlot>

    <p v-if="error" class="py-24 text-center text-sm text-error" role="alert">
      {{ error }}
    </p>
    <div v-else-if="session && session.status === 'completed'" class="max-w-xl">
      <h1 class="text-4xl font-semibold">
        Kết quả bài thi
      </h1>
      <p class="mt-2 text-sm text-muted">
        {{ session.template_name }} · {{ session.bank_title }}
      </p>
      <p class="my-10 text-6xl font-semibold tabular-nums" data-testid="score">
        {{ Math.round(session.score ?? 0) }}%
      </p>
      <dl class="grid grid-cols-3 gap-6">
        <div v-for="s in stats" :key="s.label">
          <dt class="text-sm text-muted">
            {{ s.label }}
          </dt>
          <dd :class="['text-2xl font-semibold tabular-nums', s.tone]">
            {{ s.value }}
          </dd>
        </div>
      </dl>
      <p class="mt-6 text-sm text-muted">
        Thời gian làm bài: {{ formatClock(session.elapsed_seconds) }}
      </p>
      <p v-if="!user" class="mt-4 rounded-[12px] border border-border bg-white/70 p-3 text-sm" data-testid="guest-save-notice">
        Kết quả này chưa được lưu vào lịch sử, hãy xem lại ngay nếu cần.
        <NuxtLink :to="`/login?next=${encodeURIComponent('/library')}`" class="font-medium text-accent">
          Đăng nhập
        </NuxtLink>
        để lưu các lần làm bài sau.
      </p>
      <div class="mt-10 flex gap-2">
        <UiButton variant="primary" @click="navigateTo(`/review/${id}`)">
          Xem lại bài làm
        </UiButton>
        <UiButton @click="navigateTo(home.to)">
          Về {{ home.label }}
        </UiButton>
      </div>
    </div>
  </div>
</template>

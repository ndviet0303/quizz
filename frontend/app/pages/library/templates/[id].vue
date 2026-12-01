<script setup lang="ts">
import type { LibraryTemplateDetail, SessionSummary } from '~/types/api'
import { UNLOCK_PRICE_LABEL } from '~/utils/format'

const { api } = useApi()
const { user } = useAuth()
const route = useRoute()
const id = route.params.id as string

const item = ref<LibraryTemplateDetail | null>(null)
const error = ref('')
const unlockOpen = ref(false)
const actionError = ref('')

async function load() {
  try {
    item.value = await api<LibraryTemplateDetail>(`/library/templates/${id}`)
  }
  catch (e) {
    error.value = errorMessage(e)
  }
}
await load()

const gated = computed(() => !!item.value && item.value.pricing === 'freemium' && !item.value.entitled)
const unlockedTag = computed(() => !!item.value && item.value.pricing === 'freemium' && item.value.entitled)

function unlock() {
  if (!user.value) return navigateTo(`/login?next=${encodeURIComponent(route.fullPath)}`)
  unlockOpen.value = true
}

async function practice() {
  // free templates need no account; freemium ones do (unlocking is per user)
  if (!user.value && item.value?.pricing !== 'free') return navigateTo(`/login?next=${encodeURIComponent(route.fullPath)}`)
  actionError.value = ''
  try {
    const s = await api<SessionSummary>('/sessions', { method: 'POST', body: { template_id: id } })
    await navigateTo(`/exam/${s.id}`)
  }
  catch (e) {
    actionError.value = errorMessage(e)
  }
}
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/library" class="hover:text-foreground">
        Thư viện
      </NuxtLink>
      <template v-if="item">
        <span>/</span>
        <span class="truncate text-foreground">{{ item.name }}</span>
      </template>
    </LayoutSlot>

    <p v-if="error" class="py-24 text-center text-sm text-error" role="alert">
      {{ error }}
    </p>
    <template v-else-if="item">
      <div class="flex flex-wrap items-center gap-3">
        <h1 class="text-4xl font-semibold">
          {{ item.name }}
        </h1>
        <span v-if="unlockedTag" class="text-xs text-muted">Đã mở khóa</span>
      </div>
      <p class="mt-2 text-sm text-muted">
        {{ item.author_name }} · {{ item.subject_name }} · {{ item.bank_title }}
      </p>
      <p v-if="item.description" class="mt-2 text-sm">
        {{ item.description }}
      </p>

      <div class="mt-6 flex flex-wrap items-center gap-3">
        <UiButton variant="primary" @click="practice">
          Luyện tập
        </UiButton>
        <UiButton v-if="gated" @click="unlock">
          Mở khóa {{ UNLOCK_PRICE_LABEL }}
        </UiButton>
      </div>
      <p v-if="actionError" class="mt-2 text-sm text-error" role="alert">
        {{ actionError }}
      </p>
      <p v-if="gated" class="mt-4 text-sm text-muted" data-testid="gate-notice">
        Xem trước {{ item.preview_count }}/{{ item.pool_count }} câu
      </p>

      <ol class="mt-6 max-w-2xl space-y-4">
        <li v-for="(q, i) in item.questions" :key="q.id" class="rounded-[16px] border border-border bg-white p-4" data-testid="library-question">
          <p class="text-sm font-medium">
            {{ i + 1 }}. {{ q.question }}
          </p>
          <ul v-if="q.choices" class="mt-2 space-y-1 text-sm text-muted">
            <li v-for="(c, ci) in q.choices" :key="ci">
              {{ c }}
            </li>
          </ul>
        </li>
      </ol>

      <UnlockDialog v-model="unlockOpen" item-type="template" :item-id="id" @unlocked="load" />
    </template>
  </div>
</template>

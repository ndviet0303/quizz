<script setup lang="ts">
import type { CardProgress, DeckDetail, Flashcard, Rating } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api, download } = useApi()
const id = useRoute().params.deckId as string
const deck = ref<DeckDetail | null>(null)
const error = ref('')
const actionError = ref('')

async function load() {
  try {
    deck.value = await api<DeckDetail>(`/decks/${id}`)
  }
  catch (e) {
    error.value = errorMessage(e)
  }
}
await load()

type Mode = 'due' | 'all' | 1 | 2 | 3 | 4 | 5
const mode = ref<Mode>('due')
const flipped = ref(false)
const cursor = ref(0)
const managerOpen = ref(false)
const now = ref(Date.now())

const progress = computed(() => deck.value?.progress ?? {})
const boxOf = (c: Flashcard) => progress.value[c.id]?.box ?? 1
const isDue = (c: Flashcard) => {
  const p = progress.value[c.id]
  return !p || new Date(p.next_review_at).getTime() <= now.value
}

const queue = computed(() => {
  const cards = deck.value?.cards ?? []
  if (mode.value === 'due') return cards.filter(isDue)
  if (mode.value === 'all') return cards
  return cards.filter(c => boxOf(c) === mode.value)
})
const dueCount = computed(() => (deck.value?.cards ?? []).filter(isDue).length)
const boxCounts = computed(() => BOXES.map(b => ({ box: b, count: (deck.value?.cards ?? []).filter(c => boxOf(c) === b).length })))
const current = computed(() => (queue.value.length ? queue.value[mode.value === 'due' ? 0 : cursor.value % queue.value.length] : undefined))
const currentProgress = computed(() => (current.value ? progress.value[current.value.id] : undefined))

const ratings: { key: Rating, label: string }[] = [
  { key: 'again', label: 'Quên' },
  { key: 'hard', label: 'Khó' },
  { key: 'good', label: 'Nhớ' },
  { key: 'easy', label: 'Dễ' },
]

const ratingHint = (r: Rating) => intervalLabel(nextIntervalDays(currentProgress.value, r), r)

watch(mode, () => {
  cursor.value = 0
  flipped.value = false
  now.value = Date.now()
})

async function rate(rating: Rating) {
  const card = current.value
  if (!card || !deck.value) return
  actionError.value = ''
  try {
    const p = await api<CardProgress>(`/cards/${card.id}/review`, { method: 'POST', body: { rating } })
    deck.value.progress = { ...deck.value.progress, [card.id]: p }
    now.value = Date.now()
    flipped.value = false
    if (mode.value !== 'due') cursor.value++
  }
  catch (e) {
    actionError.value = errorMessage(e)
  }
}

async function exportAs(format: 'json' | 'xlsx') {
  actionError.value = ''
  try {
    await download(`/decks/${id}/export?format=${format}`, `${deck.value?.title ?? 'deck'}.${format}`)
  }
  catch (e) {
    actionError.value = errorMessage(e)
  }
}

async function setVisibility(v: string) {
  await api(`/decks/${id}`, { method: 'PATCH', body: { visibility: v } })
  await load()
}

const modes = computed(() => [
  { key: 'due' as Mode, label: 'Thẻ đến hạn' },
  { key: 'all' as Mode, label: 'Tất cả' },
  ...BOXES.map(b => ({ key: b as Mode, label: boxLabel(b) })),
])

const front = computed(() => current.value?.front)
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/exams" class="hover:text-foreground">
        Trang chủ
      </NuxtLink>
      <span>/</span>
      <NuxtLink to="/flashcards" class="hover:text-foreground">
        Flashcards
      </NuxtLink>
      <template v-if="deck">
        <span>/</span>
        <span class="truncate text-foreground">{{ deck.title }}</span>
      </template>
    </LayoutSlot>

    <p v-if="error" class="py-24 text-center text-sm text-error" role="alert">
      {{ error }}
    </p>

    <template v-else-if="deck">
      <LayoutSlot name="actions">
        <UiButton v-if="deck.is_owner" variant="primary" size="sm" @click="managerOpen = true">
          Quản lý thẻ
        </UiButton>
        <UiButton size="sm" @click="exportAs('json')">
          Xuất JSON
        </UiButton>
        <UiButton size="sm" @click="exportAs('xlsx')">
          Xuất Excel
        </UiButton>
      </LayoutSlot>

      <PageInspector>
        <section>
          <h3 class="mb-2 text-xs font-semibold text-muted">
            Hộp ôn tập
          </h3>
          <ul class="space-y-1 text-sm">
            <li v-for="b in boxCounts" :key="b.box" class="flex justify-between" :data-testid="`box-${b.box}`">
              <span>{{ boxLabel(b.box) }}</span>
              <span class="tabular-nums">{{ b.count }}</span>
            </li>
          </ul>
        </section>
        <section v-if="deck.is_owner">
          <h3 class="mb-2 text-xs font-semibold text-muted">
            Hiển thị
          </h3>
          <UiSelect :model-value="deck.visibility" aria-label="Hiển thị" @update:model-value="(v?: string | number | null) => setVisibility(String(v))">
            <option value="private">Riêng tư</option>
            <option value="public">Công khai</option>
          </UiSelect>
        </section>
        <FeynmanNote v-if="current && flipped" target-type="card" :target-id="current.id" />
      </PageInspector>

      <h1 class="text-4xl font-semibold">
        {{ deck.title }}
      </h1>
      <p v-if="deck.description" class="mt-2 text-sm text-muted">
        {{ deck.description }}
      </p>
      <p v-if="actionError" class="mt-2 text-sm text-error" role="alert">
        {{ actionError }}
      </p>

      <div class="mb-8 mt-6 flex flex-wrap gap-2" role="group" aria-label="Chế độ ôn tập">
        <UiButton
          v-for="m in modes"
          :key="m.key"
          size="sm"
          :variant="mode === m.key ? 'primary' : 'secondary'"
          :aria-pressed="mode === m.key"
          @click="mode = m.key"
        >
          {{ m.label }}{{ m.key === 'due' ? ` (${dueCount})` : '' }}
        </UiButton>
      </div>

      <EmptyState
        v-if="!deck.cards.length"
        sentence="Bộ thẻ này chưa có thẻ nào."
        :action-label="deck.is_owner ? 'Quản lý thẻ' : undefined"
        @action="managerOpen = true"
      />
      <EmptyState
        v-else-if="!current && mode === 'due'"
        sentence="Bạn đã ôn hết thẻ đến hạn."
        action-label="Ôn tất cả"
        @action="mode = 'all'"
      />
      <EmptyState v-else-if="!current" sentence="Hộp này chưa có thẻ nào." />

      <section v-else class="max-w-xl">
        <p class="mb-3 text-xs text-muted">
          {{ boxLabel(boxOf(current)) }}
        </p>
        <button
          type="button"
          class="perspective-[1000px] block h-72 w-full text-left"
          :aria-label="flipped ? 'Lật về mặt trước' : 'Lật thẻ'"
          @click="flipped = !flipped"
        >
          <span :class="['relative block h-full w-full transform-style-3d transition-transform duration-500', flipped ? 'rotate-y-180' : '']">
            <span class="backface-hidden absolute inset-0 flex flex-col items-center justify-center gap-2 rounded-[20px] border border-border bg-white p-8 text-center" data-testid="card-front">
              <img v-if="front?.image_url" :src="front.image_url" alt="" class="mb-2 max-h-28 rounded-[12px]">
              <span v-if="front?.kanji" class="text-5xl font-semibold">{{ front.kanji }}</span>
              <span v-if="front?.hiragana" class="text-lg text-muted">{{ front.hiragana }}</span>
              <span v-if="front?.text" class="text-2xl font-semibold">{{ front.text }}</span>
            </span>
            <span class="backface-hidden rotate-y-180 absolute inset-0 flex flex-col items-center justify-center gap-3 rounded-[20px] border border-border bg-white p-8 text-center" data-testid="card-back">
              <span class="text-3xl font-semibold">{{ current.back.meaning }}</span>
              <span v-if="current.back.note" class="text-sm text-muted">{{ current.back.note }}</span>
              <span v-if="current.back.example" class="text-sm italic">{{ current.back.example }}</span>
            </span>
          </span>
        </button>

        <div class="mt-6 min-h-[72px]">
          <UiButton v-if="!flipped" class="w-full" @click="flipped = true">
            Hiện đáp án
          </UiButton>
          <div v-else class="grid grid-cols-4 gap-2">
            <button
              v-for="r in ratings"
              :key="r.key"
              type="button"
              class="flex flex-col items-center gap-0.5 rounded-[12px] border border-border bg-white py-3 text-sm font-medium transition-colors hover:bg-black/5"
              @click="rate(r.key)"
            >
              {{ r.label }}
              <span class="text-xs font-normal text-muted">{{ ratingHint(r.key) }}</span>
            </button>
          </div>
        </div>
      </section>

      <CardManagerDialog v-model="managerOpen" :deck-id="id" :cards="deck.cards" @changed="load" />
    </template>
  </div>
</template>

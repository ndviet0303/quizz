<script setup lang="ts">
import type { MenuItem } from '~/components/ContextMenu.vue'
import type { DeckSummary } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api } = useApi()
const { importDialog, importTick } = useUi()
const decks = ref<DeckSummary[]>([])
const loading = ref(true)
const error = ref('')
const search = ref('')

async function load() {
  error.value = ''
  try {
    decks.value = await api<DeckSummary[]>('/decks')
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    loading.value = false
  }
}
await load()
watch(importTick, load)

const q = computed(() => search.value.trim().toLowerCase())
const matches = (d: DeckSummary) => d.title.toLowerCase().includes(q.value)
const own = computed(() => decks.value.filter(d => d.is_owner && matches(d)))
const samples = computed(() => decks.value.filter(d => !d.is_owner && matches(d)))

const ownMenu: MenuItem[] = [
  { key: 'open', label: 'Mở bộ thẻ' },
  { key: 'rename', label: 'Đổi tên bộ thẻ' },
  { key: 'delete', label: 'Xóa bộ thẻ', danger: true },
]
const sampleMenu: MenuItem[] = [{ key: 'open', label: 'Mở bộ thẻ' }]

const metaOf = (d: DeckSummary) => `${d.card_count} thẻ · ${d.due_count > 0 ? `${d.due_count} thẻ cần ôn` : 'Đã ôn xong'}`

const newOpen = ref(false)
const renameOpen = ref(false)
const renaming = ref<DeckSummary | null>(null)
const deleteOpen = ref(false)
const deleting = ref<DeckSummary | null>(null)

function onMenu(d: DeckSummary, key: string) {
  if (key === 'open') navigateTo(`/flashcards/${d.id}`)
  else if (key === 'rename') {
    renaming.value = d
    renameOpen.value = true
  }
  else {
    deleting.value = d
    deleteOpen.value = true
  }
}

async function createDeck(title: string) {
  const deck = await api<{ id: string }>('/decks', { method: 'POST', body: { title } })
  await navigateTo(`/flashcards/${deck.id}`)
}

async function renameDeck(title: string) {
  await api(`/decks/${renaming.value!.id}`, { method: 'PATCH', body: { title } })
  await load()
}

async function deleteDeck() {
  await api(`/decks/${deleting.value!.id}`, { method: 'DELETE' })
  await load()
}
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/exams" class="hover:text-foreground">
        Trang chủ
      </NuxtLink>
      <span>/</span>
      <span class="text-foreground">Flashcards</span>
    </LayoutSlot>
    <LayoutSlot name="search">
      <UiInput v-model="search" type="search" placeholder="Tìm bộ thẻ" aria-label="Tìm bộ thẻ" />
    </LayoutSlot>
    <LayoutSlot name="actions">
      <UiButton variant="primary" size="sm" @click="newOpen = true">
        Bộ thẻ mới
      </UiButton>
      <UiButton size="sm" @click="importDialog = true">
        Import
      </UiButton>
    </LayoutSlot>

    <h1 class="mb-8 text-4xl font-semibold">
      Flashcards
    </h1>

    <div v-if="error" class="py-24 text-center">
      <p class="mb-4 text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton @click="load">
        Thử lại
      </UiButton>
    </div>
    <div v-else-if="loading" class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
      <UiSkeleton v-for="n in 4" :key="n" class="h-40" />
    </div>
    <EmptyState
      v-else-if="!decks.length"
      title="Chưa có dữ liệu"
      sentence="Bạn chưa có bộ thẻ nào."
      action-label="Bộ thẻ mới"
      @action="newOpen = true"
    />
    <template v-else>
      <section class="mb-12">
        <h2 class="mb-4 text-lg font-semibold">
          Bộ thẻ của tôi
        </h2>
        <p v-if="!own.length" class="text-sm text-muted">
          Bạn chưa có bộ thẻ nào.
        </p>
        <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
          <FolderCard
            v-for="d in own"
            :key="d.id"
            :title="d.title"
            :meta="metaOf(d)"
            :tag="d.visibility === 'public' ? 'Công khai' : undefined"
            :to="`/flashcards/${d.id}`"
            :menu="ownMenu"
            @menu="(k: string) => onMenu(d, k)"
          />
        </div>
      </section>
      <section v-if="samples.length">
        <h2 class="mb-4 text-lg font-semibold">
          Bộ thẻ mẫu
        </h2>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
          <FolderCard
            v-for="d in samples"
            :key="d.id"
            :title="d.title"
            :meta="metaOf(d)"
            :to="`/flashcards/${d.id}`"
            :menu="sampleMenu"
            @menu="(k: string) => onMenu(d, k)"
          />
        </div>
      </section>
    </template>

    <PromptDialog v-model="newOpen" title="Bộ thẻ mới" label="Tên bộ thẻ" submit-label="Tạo bộ thẻ" :handler="createDeck" />
    <PromptDialog
      v-model="renameOpen"
      title="Đổi tên bộ thẻ"
      label="Tên bộ thẻ"
      submit-label="Lưu"
      :initial="renaming?.title"
      :handler="renameDeck"
    />
    <ConfirmDialog
      v-model="deleteOpen"
      title="Xóa bộ thẻ"
      message="Bạn có chắc chắn muốn xóa bộ thẻ này không? Thẻ và tiến độ học sẽ bị xóa."
      confirm-label="Xóa bộ thẻ"
      :handler="deleteDeck"
    />
  </div>
</template>

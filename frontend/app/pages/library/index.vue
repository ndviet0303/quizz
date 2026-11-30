<script setup lang="ts">
import type { LibraryDocument, LibraryTemplate } from '~/types/api'

const { api } = useApi()
const search = ref('')
const templates = ref<LibraryTemplate[]>([])
const documents = ref<LibraryDocument[]>([])
const loading = ref(true)
const error = ref('')

async function load() {
  error.value = ''
  const qs = search.value.trim() ? `?q=${encodeURIComponent(search.value.trim())}` : ''
  try {
    [templates.value, documents.value] = await Promise.all([
      api<LibraryTemplate[]>(`/library/templates${qs}`),
      api<LibraryDocument[]>(`/library/documents${qs}`),
    ])
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    loading.value = false
  }
}
await load()

let timer: ReturnType<typeof setTimeout>
watch(search, () => {
  clearTimeout(timer)
  timer = setTimeout(load, 250)
})
onBeforeUnmount(() => clearTimeout(timer))

const tagOf = (p: string) => (p === 'freemium' ? 'Freemium' : 'Miễn phí')
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <span class="text-foreground">Thư viện</span>
    </LayoutSlot>
    <LayoutSlot name="search">
      <UiInput v-model="search" type="search" placeholder="Tìm trong thư viện" aria-label="Tìm trong thư viện" />
    </LayoutSlot>

    <h1 class="mb-8 text-4xl font-semibold">
      Thư viện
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
      v-else-if="!templates.length && !documents.length"
      sentence="Thư viện chưa có nội dung công khai."
    />
    <template v-else>
      <section v-if="templates.length" class="mb-12">
        <h2 class="mb-4 text-lg font-semibold">
          Mẫu luyện tập
        </h2>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
          <FolderCard
            v-for="t in templates"
            :key="t.id"
            :title="t.name"
            :meta="`${t.pool_count} câu · ${t.author_name}`"
            :tag="tagOf(t.pricing)"
            :to="`/library/templates/${t.id}`"
          />
        </div>
      </section>
      <section v-if="documents.length">
        <h2 class="mb-4 text-lg font-semibold">
          Tài liệu
        </h2>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
          <FolderCard
            v-for="d in documents"
            :key="d.id"
            :title="d.title"
            :meta="`${d.block_count} đoạn · ${d.author_name}`"
            :tag="tagOf(d.pricing)"
            :to="`/library/documents/${d.id}`"
          />
        </div>
      </section>
    </template>
  </div>
</template>

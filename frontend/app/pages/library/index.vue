<script setup lang="ts">
import type { LibraryDocument, LibraryTemplate } from '~/types/api'

const { api } = useApi()
const search = ref('')
const templates = ref<LibraryTemplate[]>([])
const documents = ref<LibraryDocument[]>([])
const loading = ref(true)
const error = ref('')
// tag filters; '' means "all"
const subject = ref('')
const school = ref('')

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

const uniq = (xs: (string | null)[]) =>
  [...new Set(xs.filter((x): x is string => !!x))].sort((a, b) => a.localeCompare(b, 'vi'))
const subjects = computed(() => uniq([...templates.value.map(t => t.subject_name), ...documents.value.map(d => d.subject_name)]))
const schools = computed(() => uniq([...templates.value.map(t => t.school), ...documents.value.map(d => d.school)]))

// a search can remove the tag that was selected; fall back to "all" instead of showing nothing
watch([subjects, schools], () => {
  if (subject.value && !subjects.value.includes(subject.value)) subject.value = ''
  if (school.value && !schools.value.includes(school.value)) school.value = ''
})

const matches = (s: string | null, p: string | null) =>
  (!subject.value || s === subject.value) && (!school.value || p === school.value)
const shownTemplates = computed(() => templates.value.filter(t => matches(t.subject_name, t.school)))
const shownDocuments = computed(() => documents.value.filter(d => matches(d.subject_name, d.school)))

const tagOf = (p: string) => (p === 'freemium' ? 'Freemium' : 'Miễn phí')
const meta = (...parts: (string | null)[]) => parts.filter(Boolean).join(' · ')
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
      <div v-if="subjects.length || schools.length" class="mb-8 space-y-3" data-testid="library-filters">
        <div v-if="subjects.length" class="flex flex-wrap items-center gap-2" data-testid="filter-subject">
          <span class="w-14 text-xs font-semibold text-muted">Môn</span>
          <button
            v-for="opt in ['', ...subjects]"
            :key="opt"
            type="button"
            :aria-pressed="subject === opt"
            :class="[
              'rounded-full border px-3 py-1 text-xs transition-colors',
              'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent',
              subject === opt ? 'border-accent bg-accent/10 text-accent' : 'border-border text-muted hover:text-foreground',
            ]"
            @click="subject = opt"
          >
            {{ opt || 'Tất cả' }}
          </button>
        </div>
        <div v-if="schools.length" class="flex flex-wrap items-center gap-2" data-testid="filter-school">
          <span class="w-14 text-xs font-semibold text-muted">Trường</span>
          <button
            v-for="opt in ['', ...schools]"
            :key="opt"
            type="button"
            :aria-pressed="school === opt"
            :class="[
              'rounded-full border px-3 py-1 text-xs transition-colors',
              'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent',
              school === opt ? 'border-accent bg-accent/10 text-accent' : 'border-border text-muted hover:text-foreground',
            ]"
            @click="school = opt"
          >
            {{ opt || 'Tất cả' }}
          </button>
        </div>
      </div>

      <EmptyState v-if="!shownTemplates.length && !shownDocuments.length" sentence="Không có nội dung khớp bộ lọc." />
      <section v-if="shownTemplates.length" class="mb-12">
        <h2 class="mb-4 text-lg font-semibold">
          Mẫu luyện tập
        </h2>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
          <FolderCard
            v-for="t in shownTemplates"
            :key="t.id"
            :title="t.name"
            :meta="meta(`${t.pool_count} câu`, t.subject_name, t.school, t.author_name)"
            :tag="tagOf(t.pricing)"
            :to="`/library/templates/${t.id}`"
          />
        </div>
      </section>
      <section v-if="shownDocuments.length">
        <h2 class="mb-4 text-lg font-semibold">
          Tài liệu
        </h2>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
          <FolderCard
            v-for="d in shownDocuments"
            :key="d.id"
            :title="d.title"
            :meta="meta(`${d.block_count} đoạn`, d.subject_name, d.school, d.author_name)"
            :tag="tagOf(d.pricing)"
            :to="`/library/documents/${d.id}`"
          />
        </div>
      </section>
    </template>
  </div>
</template>

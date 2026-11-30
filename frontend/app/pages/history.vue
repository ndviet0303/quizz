<script setup lang="ts">
import type { MenuItem } from '~/components/ContextMenu.vue'
import type { SessionSummary } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api } = useApi()
const sessions = ref<SessionSummary[]>([])
const loading = ref(true)
const error = ref('')
const filter = ref<'all' | 'in_progress' | 'completed'>('all')

async function load() {
  error.value = ''
  try {
    sessions.value = await api<SessionSummary[]>('/sessions')
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    loading.value = false
  }
}
await load()

const filters = [
  { key: 'all', label: 'Tất cả' },
  { key: 'in_progress', label: 'Đang làm dở' },
  { key: 'completed', label: 'Đã hoàn thành' },
] as const

const shown = computed(() => sessions.value.filter(s => filter.value === 'all' || s.status === filter.value))

function nameOf(s: SessionSummary) {
  return s.template_name ?? s.bank_title ?? 'Phiên thi'
}

function metaOf(s: SessionSummary) {
  const mode = s.mode === 'exam' ? 'Thi thử' : 'Ôn tập'
  const progress = s.status === 'completed'
    ? `Điểm: ${Math.round(s.score ?? 0)}% (${s.correct_count}/${s.question_count})`
    : `Đã làm ${s.attempted_count}/${s.question_count} câu`
  return `${mode} · ${progress}`
}

function menuOf(s: SessionSummary): MenuItem[] {
  return s.status === 'completed'
    ? [{ key: 'result', label: 'Xem kết quả' }, { key: 'review', label: 'Xem lại' }, { key: 'delete', label: 'Xóa khỏi lịch sử', danger: true }]
    : [{ key: 'resume', label: 'Tiếp tục' }, { key: 'delete', label: 'Xóa khỏi lịch sử', danger: true }]
}

const deleting = ref<SessionSummary | null>(null)
const deleteOpen = ref(false)

function onMenu(s: SessionSummary, key: string) {
  if (key === 'result') navigateTo(`/result/${s.id}`)
  else if (key === 'review') navigateTo(`/review/${s.id}`)
  else if (key === 'resume') navigateTo(`/exam/${s.id}`)
  else {
    deleting.value = s
    deleteOpen.value = true
  }
}

function open(s: SessionSummary) {
  navigateTo(s.status === 'completed' ? `/result/${s.id}` : `/exam/${s.id}`)
}

async function doDelete() {
  await api(`/sessions/${deleting.value!.id}`, { method: 'DELETE' })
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
      <span class="text-foreground">Lịch sử thi</span>
    </LayoutSlot>

    <h1 class="mb-6 text-4xl font-semibold">
      Lịch sử thi
    </h1>

    <div v-if="error" class="py-24 text-center">
      <p class="mb-4 text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton @click="load">
        Thử lại
      </UiButton>
    </div>
    <div v-else-if="loading" class="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-6">
      <UiSkeleton v-for="n in 4" :key="n" class="h-40" />
    </div>
    <EmptyState
      v-else-if="!sessions.length"
      title="Chưa có phiên thi nào"
      sentence="Hãy chọn một ngân hàng câu hỏi để bắt đầu luyện tập hoặc thi thử."
      action-label="Về Trang chủ"
      @action="navigateTo('/exams')"
    />
    <template v-else>
      <div class="mb-8 flex gap-2" role="group" aria-label="Lọc lịch sử">
        <UiButton
          v-for="f in filters"
          :key="f.key"
          size="sm"
          :variant="filter === f.key ? 'primary' : 'secondary'"
          :aria-pressed="filter === f.key"
          @click="filter = f.key"
        >
          {{ f.label }}
        </UiButton>
      </div>
      <p v-if="!shown.length" class="text-sm text-muted">
        Không có phiên thi nào trong mục này.
      </p>
      <div class="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-6">
        <FolderCard
          v-for="s in shown"
          :key="s.id"
          :title="nameOf(s)"
          :meta="metaOf(s)"
          :hint="s.status === 'completed' ? 'Xem kết quả' : 'Tiếp tục'"
          :menu="menuOf(s)"
          @open="open(s)"
          @menu="(k: string) => onMenu(s, k)"
        />
      </div>
    </template>

    <ConfirmDialog
      v-model="deleteOpen"
      title="Xóa khỏi lịch sử"
      :message="`Bạn có chắc chắn muốn xóa &quot;${deleting ? nameOf(deleting) : ''}&quot; khỏi lịch sử?`"
      confirm-label="Xóa"
      :handler="doDelete"
    />
  </div>
</template>

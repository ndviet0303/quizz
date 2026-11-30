<script setup lang="ts">
import type { MenuItem } from '~/components/ContextMenu.vue'
import type { BankDetail, MistakeRow, Question, SessionSummary, Template } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api, download } = useApi()
const route = useRoute()
const { importDialog, importTick } = useUi()
const id = computed(() => route.params.id as string)

const bank = ref<BankDetail | null>(null)
const mistakes = ref<MistakeRow[]>([])
const loading = ref(true)
const error = ref('')
const actionError = ref('')
const tab = ref<'practice' | 'questions' | 'mistakes'>('practice')

async function load() {
  error.value = ''
  try {
    bank.value = await api<BankDetail>(`/banks/${id.value}`)
    mistakes.value = await api<MistakeRow[]>(`/banks/${id.value}/mistakes`)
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

const wrongCount = computed(() => mistakes.value.filter(m => m.wrong_count > 0).length)

// ----- sessions -----
async function startSession(path: string, body: Record<string, unknown>) {
  actionError.value = ''
  try {
    const session = await api<SessionSummary>(path, { method: 'POST', body })
    await navigateTo(`/exam/${session.id}`)
  }
  catch (e) {
    actionError.value = errorMessage(e)
  }
}
const startTemplate = (t: Template) => startSession('/sessions', { template_id: t.id })
const startDrill = () => startSession('/sessions/mistakes', { bank_id: id.value })

// ----- templates -----
const templateMenu: MenuItem[] = [
  { key: 'start', label: 'Bắt đầu' },
  { key: 'edit', label: 'Sửa mẫu đề' },
  { key: 'delete', label: 'Xóa mẫu đề', danger: true },
]
const templateOpen = ref(false)
const editingTemplate = ref<Template | null>(null)
const deleteTemplateOpen = ref(false)
const deletingTemplate = ref<Template | null>(null)

function newTemplate() {
  editingTemplate.value = null
  templateOpen.value = true
}

function onTemplate(t: Template, key: string) {
  if (key === 'start') startTemplate(t)
  else if (key === 'edit') {
    editingTemplate.value = t
    templateOpen.value = true
  }
  else {
    deletingTemplate.value = t
    deleteTemplateOpen.value = true
  }
}

async function doDeleteTemplate() {
  await api(`/templates/${deletingTemplate.value!.id}`, { method: 'DELETE' })
  await load()
}

function templateMeta(t: Template) {
  const limit = t.time_limit_seconds ? `${Math.round(t.time_limit_seconds / 60)} phút` : 'Không giới hạn'
  return `${t.mode === 'exam' ? 'Thi thử' : 'Ôn tập'} · ${limit} · ${t.pool_count} câu`
}

function templateTag(t: Template) {
  if (!t.is_public) return undefined
  return t.pricing === 'freemium' ? 'Công khai · Freemium' : 'Công khai · Miễn phí'
}

// ----- questions -----
const questionOpen = ref(false)
const editingQuestion = ref<Question | null>(null)
const deleteQuestionOpen = ref(false)
const deletingQuestion = ref<Question | null>(null)

function newQuestion() {
  editingQuestion.value = null
  questionOpen.value = true
}

function editQuestion(q: Question) {
  editingQuestion.value = q
  questionOpen.value = true
}

function askDeleteQuestion(q: Question) {
  deletingQuestion.value = q
  deleteQuestionOpen.value = true
}

async function doDeleteQuestion() {
  await api(`/questions/${deletingQuestion.value!.id}`, { method: 'DELETE' })
  await load()
}

// ----- export / mix -----
const mixOpen = ref(false)

async function exportAs(format: 'json' | 'xlsx') {
  actionError.value = ''
  try {
    await download(`/banks/${id.value}/export?format=${format}`, `${bank.value?.title ?? 'bank'}.${format}`)
  }
  catch (e) {
    actionError.value = errorMessage(e)
  }
}

const tabs = [
  { key: 'practice', label: 'Luyện tập' },
  { key: 'questions', label: 'Quản lý câu hỏi' },
  { key: 'mistakes', label: 'Câu hay sai' },
] as const
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/exams" class="hover:text-foreground">
        Trang chủ
      </NuxtLink>
      <template v-if="bank">
        <span>/</span>
        <NuxtLink :to="`/exams?subject=${bank.subject_id}`" class="truncate hover:text-foreground">
          {{ bank.subject_name }}
        </NuxtLink>
        <span>/</span>
        <span class="truncate text-foreground">{{ bank.title }}</span>
      </template>
    </LayoutSlot>
    <LayoutSlot name="actions">
      <UiButton variant="primary" size="sm" @click="newTemplate">
        Mẫu đề mới
      </UiButton>
      <UiButton size="sm" @click="mixOpen = true">
        Trộn xen kẽ
      </UiButton>
      <UiButton size="sm" @click="startDrill">
        Ôn câu hay sai
      </UiButton>
      <UiButton size="sm" @click="exportAs('json')">
        Xuất JSON
      </UiButton>
      <UiButton size="sm" @click="exportAs('xlsx')">
        Xuất Excel
      </UiButton>
      <UiButton size="sm" @click="importDialog = true">
        Import
      </UiButton>
    </LayoutSlot>

    <div v-if="loading" class="space-y-4">
      <UiSkeleton class="h-10 w-1/3" />
      <UiSkeleton class="h-40" />
    </div>
    <div v-else-if="error || !bank" class="py-24 text-center">
      <p class="mb-4 text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton @click="load">
        Thử lại
      </UiButton>
    </div>

    <template v-else>
      <h1 class="text-4xl font-semibold">
        {{ bank.title }}
      </h1>
      <p v-if="bank.description" class="mt-2 text-sm text-muted">
        {{ bank.description }}
      </p>
      <p v-if="actionError" class="mt-4 text-sm text-error" role="alert">
        {{ actionError }}
      </p>

      <div role="tablist" class="mb-8 mt-6 flex gap-6 border-b border-border/60">
        <button
          v-for="t in tabs"
          :key="t.key"
          role="tab"
          type="button"
          :aria-selected="tab === t.key"
          :class="[
            '-mb-px border-b-2 pb-3 text-sm transition-colors',
            tab === t.key ? 'border-accent font-medium text-foreground' : 'border-transparent text-muted hover:text-foreground',
          ]"
          @click="tab = t.key"
        >
          {{ t.label }}
        </button>
      </div>

      <section v-if="tab === 'practice'" role="tabpanel">
        <EmptyState
          v-if="!bank.templates.length"
          sentence="Ngân hàng này chưa có mẫu đề nào."
          action-label="Mẫu đề mới"
          @action="newTemplate"
        />
        <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-6">
          <FolderCard
            v-for="t in bank.templates"
            :key="t.id"
            :title="t.name"
            :meta="templateMeta(t)"
            :tag="templateTag(t)"
            hint="Bắt đầu"
            :menu="templateMenu"
            @open="startTemplate(t)"
            @menu="(k: string) => onTemplate(t, k)"
          />
        </div>
      </section>

      <section v-else-if="tab === 'questions'" role="tabpanel">
        <div class="mb-6 flex justify-end">
          <UiButton variant="primary" @click="newQuestion">
            Thêm câu hỏi mới
          </UiButton>
        </div>
        <QuestionList :questions="bank.questions" @edit="editQuestion" @remove="askDeleteQuestion" />
      </section>

      <section v-else role="tabpanel">
        <EmptyState v-if="!mistakes.length" sentence="Tuyệt vời! Bạn chưa có câu hỏi nào trả lời sai." />
        <template v-else>
          <div class="mb-6 flex justify-end">
            <UiButton variant="primary" :disabled="!wrongCount" @click="startDrill">
              Ôn tập {{ wrongCount }} câu hay sai
            </UiButton>
          </div>
          <ul class="divide-y divide-border/60">
            <li v-for="m in mistakes" :key="m.question_id" class="flex items-start gap-4 py-4">
              <div class="min-w-0 flex-1">
                <MarkdownView :source="m.question" />
                <p v-if="m.chapter" class="mt-1 text-xs text-muted">
                  {{ m.chapter }}
                </p>
              </div>
              <div class="shrink-0 text-right text-xs text-muted">
                <p>Sai {{ m.wrong_count }}/{{ m.attempts }} lượt</p>
                <span v-if="m.is_flagged" class="mt-1 inline-block rounded-[6px] border border-border px-2 py-0.5">Đã đánh dấu</span>
              </div>
            </li>
          </ul>
        </template>
      </section>
    </template>

    <TemplateDialog
      v-model="templateOpen"
      :bank-id="id"
      :template="editingTemplate"
      :questions="bank?.questions ?? []"
      @saved="load"
    />
    <ConfirmDialog
      v-model="deleteTemplateOpen"
      title="Xóa mẫu đề"
      message="Bạn có chắc chắn muốn xóa mẫu đề này không?"
      confirm-label="Xóa mẫu đề"
      :handler="doDeleteTemplate"
    />
    <QuestionDialog v-model="questionOpen" :bank-id="id" :question="editingQuestion" @saved="load" />
    <ConfirmDialog
      v-model="deleteQuestionOpen"
      title="Xóa câu hỏi"
      message="Bạn có chắc chắn muốn xóa câu hỏi này không? Dữ liệu không thể khôi phục."
      confirm-label="Xóa câu hỏi"
      :handler="doDeleteQuestion"
    />
    <MixDialog v-model="mixOpen" :bank-id="id" />
  </div>
</template>

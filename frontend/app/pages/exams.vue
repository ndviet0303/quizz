<script setup lang="ts">
import type { MenuItem } from '~/components/ContextMenu.vue'
import type { BankSummary, SubjectSummary } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api } = useApi()
const route = useRoute()
const { subjects, loading: subjectsLoading, error: subjectsError, refresh: refreshSubjects } = useSubjects()
const { subjectDialog, importDialog, importTick } = useUi()

const subjectId = computed(() => (route.query.subject as string | undefined) || '')
const subject = computed(() => subjects.value.find(s => s.id === subjectId.value))
const banks = ref<BankSummary[]>([])
const banksLoading = ref(false)
const banksError = ref('')
const search = ref('')

const loading = computed(() => (subjectId.value ? banksLoading.value : subjectsLoading.value))
const error = computed(() => (subjectId.value ? banksError.value : subjectsError.value))

async function loadBanks() {
  if (!subjectId.value) return
  banksLoading.value = true
  banksError.value = ''
  try {
    banks.value = await api<BankSummary[]>('/banks', { query: { subject_id: subjectId.value } })
  }
  catch (e) {
    banks.value = []
    banksError.value = errorMessage(e)
  }
  finally {
    banksLoading.value = false
  }
}

function retry() {
  return subjectId.value ? loadBanks() : refreshSubjects()
}

watch(subjectId, () => {
  search.value = ''
  loadBanks()
}, { immediate: true })
onMounted(refreshSubjects)
watch(importTick, loadBanks)

const q = computed(() => search.value.trim().toLowerCase())
const shownSubjects = computed(() => subjects.value.filter(s => s.name.toLowerCase().includes(q.value)))
const shownBanks = computed(() => banks.value.filter(b => b.title.toLowerCase().includes(q.value)))

const subjectMenu: MenuItem[] = [
  { key: 'rename', label: 'Đổi tên môn học' },
  { key: 'delete', label: 'Xóa môn học', danger: true },
]
const bankMenu: MenuItem[] = [
  { key: 'open', label: 'Mở ngân hàng' },
  { key: 'rename', label: 'Đổi tên ngân hàng' },
  { key: 'delete', label: 'Xóa ngân hàng', danger: true },
]

// ----- dialogs -----
const renameSubject = ref<SubjectSummary | null>(null)
const renameSubjectOpen = ref(false)
const deleteSubject = ref<SubjectSummary | null>(null)
const deleteSubjectOpen = ref(false)
const newBankOpen = ref(false)
const renameBank = ref<BankSummary | null>(null)
const renameBankOpen = ref(false)
const deleteBank = ref<BankSummary | null>(null)
const deleteBankOpen = ref(false)

function onSubject(s: SubjectSummary, key: string) {
  if (key === 'rename') {
    renameSubject.value = s
    renameSubjectOpen.value = true
  }
  else if (key === 'delete') {
    deleteSubject.value = s
    deleteSubjectOpen.value = true
  }
}

function onBank(b: BankSummary, key: string) {
  if (key === 'open') navigateTo(`/bank/${b.id}`)
  else if (key === 'rename') {
    renameBank.value = b
    renameBankOpen.value = true
  }
  else if (key === 'delete') {
    deleteBank.value = b
    deleteBankOpen.value = true
  }
}

async function createBank(title: string) {
  const bank = await api<BankSummary>('/banks', { method: 'POST', body: { subject_id: subjectId.value, title } })
  await navigateTo(`/bank/${bank.id}`)
}

async function doRenameBank(title: string) {
  await api(`/banks/${renameBank.value!.id}`, { method: 'PATCH', body: { title } })
  await loadBanks()
}

async function doDeleteBank() {
  await api(`/banks/${deleteBank.value!.id}`, { method: 'DELETE' })
  await Promise.all([loadBanks(), refreshSubjects()])
}

async function doDeleteSubject() {
  const id = deleteSubject.value!.id
  await api(`/subjects/${id}`, { method: 'DELETE' })
  await refreshSubjects()
  if (subjectId.value === id) await navigateTo('/exams')
}
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/exams" :class="subjectId ? 'hover:text-foreground' : 'text-foreground'">
        Trang chủ
      </NuxtLink>
      <template v-if="subjectId">
        <span>/</span>
        <span class="truncate text-foreground">{{ subject?.name ?? '…' }}</span>
      </template>
    </LayoutSlot>
    <LayoutSlot name="search">
      <UiInput v-model="search" type="search" placeholder="Tìm kiếm" aria-label="Tìm kiếm" />
    </LayoutSlot>
    <LayoutSlot name="actions">
      <UiButton v-if="subjectId" variant="primary" size="sm" @click="newBankOpen = true">
        Ngân hàng mới
      </UiButton>
      <UiButton v-else size="sm" @click="subjectDialog = true">
        Thêm môn học
      </UiButton>
      <UiButton size="sm" @click="importDialog = true">
        Import
      </UiButton>
    </LayoutSlot>

    <h1 class="mb-8 text-4xl font-semibold">
      {{ subjectId ? (subject?.name ?? 'Môn học') : 'Trang chủ' }}
    </h1>

    <div v-if="error" class="py-24 text-center">
      <p class="mb-4 text-sm text-error" role="alert">
        {{ error }}
      </p>
      <UiButton @click="retry">
        Thử lại
      </UiButton>
    </div>

    <div v-else-if="loading" class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
      <UiSkeleton v-for="n in 4" :key="n" class="h-40" />
    </div>

    <template v-else-if="!subjectId">
      <EmptyState
        v-if="!subjects.length"
        title="Chưa có dữ liệu"
        sentence="Bạn chưa có môn học nào."
        action-label="Thêm môn học"
        @action="subjectDialog = true"
      />
      <p v-else-if="!shownSubjects.length" class="text-sm text-muted">
        Không tìm thấy môn học nào.
      </p>
      <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
        <FolderCard
          v-for="s in shownSubjects"
          :key="s.id"
          :title="s.name"
          :meta="`${s.bank_count} ngân hàng`"
          :to="`/exams?subject=${s.id}`"
          :menu="subjectMenu"
          @menu="(k: string) => onSubject(s, k)"
        />
      </div>
    </template>

    <template v-else>
      <EmptyState
        v-if="!banks.length"
        title="Chưa có ngân hàng nào"
        sentence="Môn học này chưa có ngân hàng câu hỏi."
        action-label="Ngân hàng mới"
        @action="newBankOpen = true"
      />
      <p v-else-if="!shownBanks.length" class="text-sm text-muted">
        Không tìm thấy ngân hàng nào.
      </p>
      <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
        <FolderCard
          v-for="b in shownBanks"
          :key="b.id"
          :title="b.title"
          :meta="`${b.question_count} mục`"
          :to="`/bank/${b.id}`"
          :menu="bankMenu"
          @menu="(k: string) => onBank(b, k)"
        />
      </div>
    </template>

    <PromptDialog
      v-model="newBankOpen"
      title="Ngân hàng mới"
      label="Tên ngân hàng"
      submit-label="Tạo ngân hàng"
      :handler="createBank"
    />
    <PromptDialog
      v-model="renameBankOpen"
      title="Đổi tên ngân hàng"
      label="Tên ngân hàng"
      submit-label="Lưu"
      :initial="renameBank?.title"
      :handler="doRenameBank"
    />
    <ConfirmDialog
      v-model="deleteBankOpen"
      title="Xóa ngân hàng"
      message="Bạn có chắc chắn muốn xóa ngân hàng này không? Dữ liệu không thể khôi phục."
      confirm-label="Xóa ngân hàng"
      :handler="doDeleteBank"
    />
    <SubjectDialog v-model="renameSubjectOpen" :subject="renameSubject" @saved="refreshSubjects" />
    <ConfirmDialog
      v-model="deleteSubjectOpen"
      title="Xóa môn học"
      message="Bạn có chắc chắn muốn xóa môn học này không? Dữ liệu không thể khôi phục."
      confirm-label="Xóa môn học"
      :handler="doDeleteSubject"
    />
  </div>
</template>

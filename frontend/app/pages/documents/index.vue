<script setup lang="ts">
import type { DocumentItem } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api } = useApi()
const docs = ref<DocumentItem[]>([])
const loading = ref(true)
const error = ref('')

async function load() {
  try {
    docs.value = await api<DocumentItem[]>('/documents')
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    loading.value = false
  }
}
await load()
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <span class="text-foreground">Tài liệu của tôi</span>
    </LayoutSlot>
    <LayoutSlot name="actions">
      <UiButton variant="primary" size="sm" @click="navigateTo('/documents/new')">
        Tài liệu mới
      </UiButton>
    </LayoutSlot>

    <h1 class="mb-8 text-4xl font-semibold">
      Tài liệu của tôi
    </h1>

    <p v-if="error" class="py-24 text-center text-sm text-error" role="alert">
      {{ error }}
    </p>
    <div v-else-if="loading" class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
      <UiSkeleton v-for="n in 3" :key="n" class="h-40" />
    </div>
    <EmptyState
      v-else-if="!docs.length"
      sentence="Bạn chưa có tài liệu nào."
      action-label="Tài liệu mới"
      @action="navigateTo('/documents/new')"
    />
    <div v-else class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-6">
      <FolderCard
        v-for="d in docs"
        :key="d.id"
        :title="d.title"
        :tag="d.is_public ? 'Công khai' : 'Riêng tư'"
        :to="`/documents/${d.id}/edit`"
      />
    </div>
  </div>
</template>

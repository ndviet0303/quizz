<script setup lang="ts">
import type { DocumentFull } from '~/types/api'

definePageMeta({ middleware: 'auth' })

const { api } = useApi()
const id = useRoute().params.id as string
const doc = ref<DocumentFull | null>(null)
const error = ref('')
const saved = ref(false)

try {
  doc.value = await api<DocumentFull>(`/documents/${id}`)
}
catch (e) {
  error.value = errorMessage(e)
}

async function onSaved() {
  saved.value = true
  doc.value = await api<DocumentFull>(`/documents/${id}`)
}
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/documents" class="hover:text-foreground">
        Tài liệu của tôi
      </NuxtLink>
      <template v-if="doc">
        <span>/</span>
        <span class="truncate text-foreground">{{ doc.title }}</span>
      </template>
    </LayoutSlot>
    <p v-if="error" class="py-24 text-center text-sm text-error" role="alert">
      {{ error }}
    </p>
    <template v-else-if="doc">
      <h1 class="mb-8 text-4xl font-semibold">
        Sửa tài liệu
      </h1>
      <DocumentForm :key="doc.updated_at" :doc="doc" @saved="onSaved" />
      <p v-if="saved" class="mt-4 text-sm text-muted" role="status">
        Đã lưu.
      </p>
    </template>
  </div>
</template>

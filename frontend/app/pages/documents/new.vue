<script setup lang="ts">
definePageMeta({ middleware: 'auth' })
</script>

<template>
  <div>
    <LayoutSlot name="breadcrumb">
      <NuxtLink to="/documents" class="hover:text-foreground">
        Tài liệu của tôi
      </NuxtLink>
      <span>/</span>
      <span class="text-foreground">Tài liệu mới</span>
    </LayoutSlot>
    <h1 class="mb-8 text-4xl font-semibold">
      Tài liệu mới
    </h1>
    <DocumentForm @saved="(id: string) => navigateTo(`/documents/${id}/edit`)" />
  </div>
</template>

<script setup lang="ts">
defineProps<{ sentence: string, title?: string, actionLabel?: string }>()
defineEmits<{ action: [] }>()
</script>

<template>
  <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
    <MacOSFolderIcon class="h-16 w-20 opacity-60" />
    <h2 v-if="title" class="text-lg font-semibold">
      {{ title }}
    </h2>
    <p class="max-w-md text-sm text-muted">
      {{ sentence }}
    </p>
    <UiButton v-if="actionLabel" variant="primary" class="mt-2" @click="$emit('action')">
      {{ actionLabel }}
    </UiButton>
  </div>
</template>

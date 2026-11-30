<script setup lang="ts">
const props = defineProps<{ error: { statusCode?: number, message?: string } }>()
const sentence = computed(() =>
  props.error.statusCode === 404 ? 'Không tìm thấy trang này.' : 'Đã xảy ra lỗi. Vui lòng thử lại.',
)
</script>

<template>
  <div class="flex min-h-screen flex-col items-center justify-center gap-4 text-center">
    <MacOSFolderIcon class="h-16 w-20 opacity-60" />
    <p class="text-sm text-muted">
      {{ sentence }}
    </p>
    <UiButton variant="primary" @click="clearError({ redirect: '/exams' })">
      Về Trang chủ
    </UiButton>
  </div>
</template>

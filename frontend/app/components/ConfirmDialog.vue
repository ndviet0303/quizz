<script setup lang="ts">
const open = defineModel<boolean>({ default: false })
const props = defineProps<{
  title: string
  message: string
  confirmLabel: string
  handler: () => Promise<void>
}>()

const error = ref('')
const busy = ref(false)

watch(open, (isOpen) => {
  if (isOpen) error.value = ''
})

async function confirm() {
  busy.value = true
  error.value = ''
  try {
    await props.handler()
    open.value = false
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <UiDialog v-model="open" :title="title">
    <p class="text-sm">
      {{ message }}
    </p>
    <p v-if="error" class="mt-3 text-sm text-error" role="alert">
      {{ error }}
    </p>
    <div class="mt-6 flex justify-end gap-2">
      <UiButton data-close @click="open = false">
        Hủy
      </UiButton>
      <UiButton variant="primary" class="!bg-error hover:!bg-error/90" :disabled="busy" @click="confirm">
        {{ confirmLabel }}
      </UiButton>
    </div>
  </UiDialog>
</template>

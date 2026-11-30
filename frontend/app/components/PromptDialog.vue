<script setup lang="ts">
const open = defineModel<boolean>({ default: false })
const props = defineProps<{
  title: string
  label: string
  initial?: string
  submitLabel: string
  handler: (value: string) => Promise<void>
}>()

const value = ref('')
const error = ref('')
const busy = ref(false)

watch(open, (isOpen) => {
  if (isOpen) {
    value.value = props.initial ?? ''
    error.value = ''
  }
})

async function submit() {
  busy.value = true
  error.value = ''
  try {
    await props.handler(value.value.trim())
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
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">{{ label }}</span>
        <UiInput v-model="value" maxlength="200" required />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <UiButton data-close @click="open = false">
          Hủy
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy || !value.trim()">
          {{ submitLabel }}
        </UiButton>
      </div>
    </form>
  </UiDialog>
</template>

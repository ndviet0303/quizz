<script setup lang="ts">
const open = defineModel<boolean>({ default: false })
const props = defineProps<{ bankId: string }>()

const { api } = useApi()
const count = ref(20)
const error = ref('')
const busy = ref(false)

watch(open, (isOpen) => {
  if (isOpen) error.value = ''
})

async function start() {
  busy.value = true
  error.value = ''
  try {
    const session = await api<{ id: string }>('/sessions/mix', {
      method: 'POST',
      body: { bank_id: props.bankId, count: Number(count.value) },
    })
    open.value = false
    await navigateTo(`/exam/${session.id}`)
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
  <UiDialog v-model="open" title="Trộn xen kẽ">
    <form class="space-y-4" @submit.prevent="start">
      <p class="text-sm text-muted">
        Luân phiên câu hỏi giữa các chương để bạn phải chuyển chủ đề liên tục.
      </p>
      <label class="block space-y-1.5 text-sm">
        <span class="font-medium">Số câu</span>
        <UiInput v-model="count" type="number" min="1" max="200" required />
      </label>
      <p v-if="error" class="text-sm text-error" role="alert">
        {{ error }}
      </p>
      <div class="flex justify-end gap-2 pt-2">
        <UiButton data-close @click="open = false">
          Hủy
        </UiButton>
        <UiButton type="submit" variant="primary" :disabled="busy">
          Bắt đầu
        </UiButton>
      </div>
    </form>
  </UiDialog>
</template>

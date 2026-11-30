<script setup lang="ts">
import type { Order } from '~/types/api'

const open = defineModel<boolean>({ default: false })
const props = defineProps<{ itemType: 'template' | 'document', itemId: string }>()
const emit = defineEmits<{ unlocked: [] }>()

const { api } = useApi()
const order = ref<Order | null>(null)
const error = ref('')
const busy = ref(false)

watch(open, async (isOpen) => {
  if (!isOpen) return
  order.value = null
  error.value = ''
  try {
    order.value = await api<Order>('/orders', { method: 'POST', body: { item_type: props.itemType, item_id: props.itemId } })
  }
  catch (e) {
    error.value = errorMessage(e)
  }
})

async function confirmPaid() {
  if (!order.value) return
  busy.value = true
  error.value = ''
  try {
    await api(`/orders/${order.value.id}/confirm`, { method: 'POST' })
    open.value = false
    emit('unlocked')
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
  <UiDialog v-model="open" title="Thanh toán qua VietQR (mô phỏng)">
    <div v-if="order" class="space-y-4 text-sm">
      <p>Số tiền: <strong>{{ order.amount_vnd.toLocaleString('vi-VN') }} ₫</strong></p>
      <code class="block break-all rounded-[12px] border border-border bg-black/5 p-3 font-mono text-xs" data-testid="qr-payload">{{ order.qr_payload }}</code>
      <p class="text-muted">
        Đây là thanh toán mô phỏng, không có giao dịch thật.
      </p>
    </div>
    <p v-else-if="!error" class="text-sm text-muted">
      Đang tạo đơn hàng…
    </p>
    <p v-if="error" class="mt-3 text-sm text-error" role="alert">
      {{ error }}
    </p>
    <div class="mt-6 flex justify-end gap-2">
      <UiButton @click="open = false">
        Hủy
      </UiButton>
      <UiButton variant="primary" :disabled="!order || busy" @click="confirmPaid">
        Tôi đã chuyển khoản (mô phỏng)
      </UiButton>
    </div>
  </UiDialog>
</template>

<script setup lang="ts">
const open = defineModel<boolean>({ default: false })
defineProps<{ title: string }>()

const panel = ref<HTMLElement | null>(null)
const root = () => document.getElementById('__nuxt')
let previouslyFocused: HTMLElement | null = null

function close() {
  open.value = false
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') close()
}

watch(open, async (isOpen) => {
  if (isOpen) {
    previouslyFocused = document.activeElement as HTMLElement | null
    // everything behind the dialog becomes unreachable (focus trap)
    root()?.setAttribute('inert', '')
    window.addEventListener('keydown', onKey)
    await nextTick()
    const first = panel.value?.querySelector<HTMLElement>('input, textarea, select, button:not([data-close])')
    ;(first ?? panel.value)?.focus()
  }
  else {
    root()?.removeAttribute('inert')
    window.removeEventListener('keydown', onKey)
    previouslyFocused?.focus?.()
  }
})

onBeforeUnmount(() => {
  root()?.removeAttribute('inert')
  window.removeEventListener('keydown', onKey)
})
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="fixed inset-0 z-50 flex items-center justify-center p-6">
      <div class="absolute inset-0 bg-black/25" @click="close" />
      <div
        ref="panel"
        role="dialog"
        aria-modal="true"
        :aria-label="title"
        tabindex="-1"
        class="relative max-h-[90vh] w-full max-w-[640px] overflow-y-auto rounded-[20px] bg-white p-8 shadow-[0_8px_30px_rgba(0,0,0,0.12)] outline-none"
      >
        <h2 class="mb-6 text-2xl font-semibold">
          {{ title }}
        </h2>
        <slot />
      </div>
    </div>
  </Teleport>
</template>

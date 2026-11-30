<script setup lang="ts">
export interface MenuItem { key: string, label: string, danger?: boolean }

const props = defineProps<{ items?: MenuItem[] }>()
const emit = defineEmits<{ select: [key: string] }>()

const visible = ref(false)
const pos = reactive({ x: 0, y: 0 })
const menu = ref<HTMLElement | null>(null)
const hasItems = computed(() => (props.items?.length ?? 0) > 0)

async function openAt(x: number, y: number) {
  pos.x = x
  pos.y = y
  visible.value = true
  await nextTick()
  menu.value?.querySelector<HTMLElement>('[role=menuitem]')?.focus()
}

function onContext(e: MouseEvent) {
  if (!hasItems.value) return
  e.preventDefault()
  openAt(e.clientX, e.clientY)
}

function onTrigger(e: MouseEvent) {
  e.preventDefault()
  e.stopPropagation()
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
  openAt(r.left, r.bottom + 4)
}

function close() {
  visible.value = false
}

function pick(key: string) {
  close()
  emit('select', key)
}

function onMenuKey(e: KeyboardEvent) {
  const items = [...(menu.value?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? [])]
  const i = items.indexOf(document.activeElement as HTMLElement)
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    items[(i + 1) % items.length]?.focus()
  }
  else if (e.key === 'ArrowUp') {
    e.preventDefault()
    items[(i - 1 + items.length) % items.length]?.focus()
  }
  else if (e.key === 'Escape') {
    close()
  }
}

function onDocClick(e: MouseEvent) {
  if (visible.value && !menu.value?.contains(e.target as Node)) close()
}

onMounted(() => document.addEventListener('mousedown', onDocClick))
onBeforeUnmount(() => document.removeEventListener('mousedown', onDocClick))
</script>

<template>
  <div class="group relative" @contextmenu="onContext">
    <slot />
    <button
      v-if="hasItems"
      type="button"
      aria-label="Thao tác"
      class="absolute right-3 top-3 flex h-7 w-7 items-center justify-center rounded-[8px] text-lg leading-none text-muted opacity-0 transition-opacity hover:bg-black/5 focus:opacity-100 group-hover:opacity-100"
      @click="onTrigger"
    >
      …
    </button>
    <Teleport to="body">
      <div
        v-if="visible"
        ref="menu"
        role="menu"
        class="fixed z-50 min-w-44 rounded-[12px] border border-border bg-white p-1 shadow-[0_8px_24px_rgba(0,0,0,0.12)]"
        :style="{ left: `${pos.x}px`, top: `${pos.y}px` }"
        @keydown="onMenuKey"
      >
        <button
          v-for="item in items"
          :key="item.key"
          role="menuitem"
          type="button"
          :class="[
            'block w-full rounded-[8px] px-3 py-2 text-left text-sm outline-none hover:bg-black/5 focus:bg-black/5',
            item.danger ? 'text-error' : 'text-foreground',
          ]"
          @click="pick(item.key)"
        >
          {{ item.label }}
        </button>
      </div>
    </Teleport>
  </div>
</template>

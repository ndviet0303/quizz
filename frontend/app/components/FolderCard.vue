<script setup lang="ts">
import { computed, resolveComponent } from 'vue'
import type { MenuItem } from './ContextMenu.vue'

const props = defineProps<{
  title: string
  meta?: string
  tag?: string
  selected?: boolean
  to?: string
  menu?: MenuItem[]
  /** Short action label revealed on hover/focus, e.g. "Bắt đầu". */
  hint?: string
}>()
defineEmits<{ open: [], menu: [key: string] }>()

const NuxtLink = resolveComponent('NuxtLink')
const rootComponent = computed(() => (props.to ? NuxtLink : 'button'))
</script>

<template>
  <ContextMenu :items="menu" @select="(k: string) => $emit('menu', k)">
    <component
      :is="rootComponent"
      :to="to"
      :type="to ? undefined : 'button'"
      :class="[
        'group flex w-full flex-col items-start gap-3 rounded-[24px] border p-5 text-left transition-colors',
        'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent',
        selected ? 'border-accent bg-accent/5' : 'border-transparent hover:border-border hover:shadow-[0_2px_10px_rgba(0,0,0,0.06)]',
      ]"
      @click="$emit('open')"
    >
      <MacOSFolderIcon class="h-14 w-[70px]" />
      <span class="w-full truncate text-sm font-medium">{{ title }}</span>
      <span v-if="meta" class="text-xs text-muted">{{ meta }}</span>
      <span v-if="props.tag" class="rounded-[6px] border border-border px-2 py-0.5 text-xs text-muted">{{ props.tag }}</span>
      <span v-if="hint" class="text-xs font-medium text-accent opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">{{ hint }}</span>
    </component>
  </ContextMenu>
</template>

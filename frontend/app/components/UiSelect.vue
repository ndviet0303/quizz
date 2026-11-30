<script setup lang="ts">
defineOptions({ inheritAttrs: false })
const model = defineModel<string | number | null>()
</script>

<template>
  <select
    v-model="model"
    v-bind="$attrs"
    class="h-10 w-full rounded-[12px] border border-border bg-white px-3 text-sm text-foreground outline-none transition-colors focus:border-accent"
  >
    <slot />
  </select>
</template>

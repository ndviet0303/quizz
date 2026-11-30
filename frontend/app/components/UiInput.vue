<script setup lang="ts">
defineOptions({ inheritAttrs: false })
const model = defineModel<string | number>()
</script>

<template>
  <input
    v-model="model"
    v-bind="$attrs"
    class="h-10 w-full rounded-[12px] border border-border bg-white px-3 text-sm text-foreground outline-none transition-colors placeholder:text-muted focus:border-accent disabled:bg-black/5"
  >
</template>

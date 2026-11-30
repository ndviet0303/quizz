<script setup lang="ts">
// Renders its content into a region of the default layout (breadcrumb, search, actions).
defineProps<{ name: 'breadcrumb' | 'search' | 'actions' }>()
</script>

<template>
  <Teleport defer :to="`#slot-${name}`">
    <slot />
  </Teleport>
</template>

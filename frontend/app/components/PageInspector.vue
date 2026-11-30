<script setup lang="ts">
// Mounting this component opens the 320px inspector of the layout and fills it.
const active = useState<boolean>('inspector-active', () => false)
active.value = true
onBeforeUnmount(() => {
  active.value = false
})
</script>

<template>
  <Teleport defer to="#slot-inspector">
    <slot />
  </Teleport>
</template>

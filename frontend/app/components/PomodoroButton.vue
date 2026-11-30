<script setup lang="ts">
const { phase, remainingSeconds, toggle, reset } = usePomodoro()
const label = computed(() => (phase.value === 'idle' ? 'Pomodoro' : formatClock(remainingSeconds.value)))
</script>

<template>
  <div class="flex items-center gap-1">
    <UiButton variant="ghost" size="sm" class="tabular-nums" @click="toggle">
      {{ label }}
    </UiButton>
    <UiButton v-if="phase !== 'idle'" variant="ghost" size="sm" @click="reset">
      Đặt lại
    </UiButton>
  </div>
</template>

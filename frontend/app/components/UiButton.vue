<script setup lang="ts">
withDefaults(defineProps<{
  variant?: 'primary' | 'secondary' | 'ghost'
  size?: 'sm' | 'md' | 'lg'
  type?: 'button' | 'submit'
  disabled?: boolean
}>(), { variant: 'secondary', size: 'md', type: 'button', disabled: false })

const variants = {
  primary: 'bg-accent text-white hover:bg-[#0066d6]',
  secondary: 'border border-border bg-white text-foreground hover:bg-black/5',
  ghost: 'text-foreground hover:bg-black/5',
}
const sizes = { sm: 'h-8 px-3 text-xs', md: 'h-10 px-4 text-sm', lg: 'h-11 px-6 text-sm' }
</script>

<template>
  <button
    :type="type"
    :disabled="disabled"
    :class="[
      'inline-flex items-center justify-center rounded-[12px] font-medium transition-colors',
      'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent',
      'disabled:cursor-not-allowed disabled:opacity-50',
      variants[variant],
      sizes[size],
    ]"
  >
    <slot />
  </button>
</template>

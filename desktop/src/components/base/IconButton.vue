<script setup lang="ts">
import Icon from './Icon.vue'
import type { IconName } from './icons'

withDefaults(
  defineProps<{
    name: IconName
    size?: number
    active?: boolean
    disabled?: boolean
    dense?: boolean
    title?: string
    variant?: 'plain' | 'soft' | 'solid'
  }>(),
  { size: 20, active: false, disabled: false, dense: false, variant: 'plain' },
)
</script>

<template>
  <button
    class="icon-btn"
    :class="[`is-${variant}`, { 'is-active': active, 'is-dense': dense }]"
    :disabled="disabled"
    :title="title"
    type="button"
  >
    <Icon :name="name" :size="size" />
  </button>
</template>

<style scoped>
.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border-radius: var(--radius-sm);
  color: var(--text-2);
  transition:
    color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease),
    transform var(--dur-fast) var(--ease);
}
.icon-btn:hover:not(:disabled) {
  color: var(--text);
  background: var(--surface-hover);
}
.icon-btn:active:not(:disabled) {
  transform: scale(0.94);
}
.icon-btn.is-active {
  color: var(--brand);
}
.icon-btn.is-dense {
  width: 26px;
  height: 26px;
  border-radius: var(--radius-xs);
}
.icon-btn.is-soft {
  background: var(--surface-2);
}
.icon-btn.is-solid {
  width: 44px;
  height: 44px;
  border-radius: var(--radius-pill);
  background: var(--brand);
  color: #fff;
  box-shadow: 0 6px 20px var(--brand-glow);
}
.icon-btn.is-solid:hover:not(:disabled) {
  background: var(--brand-hover);
  color: #fff;
}
.icon-btn:disabled {
  opacity: 0.35;
  cursor: default;
}
</style>

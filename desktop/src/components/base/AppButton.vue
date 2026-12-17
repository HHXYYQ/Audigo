<script setup lang="ts">
import { computed } from 'vue'
import Icon from './Icon.vue'
import type { IconName } from './icons'

const props = withDefaults(
  defineProps<{
    variant?: 'primary' | 'secondary' | 'ghost' | 'text' | 'soft' | 'hero'
    size?: 'sm' | 'md' | 'lg'
    icon?: IconName
    iconRight?: IconName
    active?: boolean
    loading?: boolean
    disabled?: boolean
    block?: boolean
    nativeType?: 'button' | 'submit' | 'reset'
  }>(),
  {
    variant: 'secondary',
    size: 'md',
    icon: undefined,
    iconRight: undefined,
    active: false,
    loading: false,
    disabled: false,
    block: false,
    nativeType: 'button',
  },
)

const emit = defineEmits<{ click: [event: MouseEvent] }>()
const iconSize = computed(() => (props.size === 'lg' ? 17 : props.size === 'sm' ? 14 : 15))
</script>

<template>
  <button
    class="app-button"
    :class="[
      `is-${variant}`,
      `is-${size}`,
      {
        'is-active': active,
        'is-block': block,
        'is-icon-only': !$slots.default,
      },
    ]"
    :type="nativeType"
    :disabled="disabled || loading"
    @click="emit('click', $event)"
  >
    <span v-if="loading" class="spinner" aria-hidden="true" />
    <Icon v-else-if="icon" :name="icon" :size="iconSize" />
    <span v-if="$slots.default" class="label"><slot /></span>
    <Icon v-if="iconRight && !loading" :name="iconRight" :size="iconSize" />
  </button>
</template>

<style scoped>
.app-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  flex: none;
  border-radius: var(--radius-pill);
  border: 1px solid transparent;
  color: var(--text-2);
  font-weight: 500;
  white-space: nowrap;
  transition:
    color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease),
    border-color var(--dur-fast) var(--ease),
    filter var(--dur-fast) var(--ease);
}
.app-button.is-sm {
  height: 30px;
  padding: 0 13px;
  font-size: 12px;
}
.app-button.is-md {
  height: 36px;
  padding: 0 16px;
  font-size: 12.5px;
}
.app-button.is-lg {
  height: 42px;
  padding: 0 20px;
  font-size: 13.5px;
}
.app-button.is-icon-only {
  width: 34px;
  padding: 0;
}
.app-button.is-sm.is-icon-only {
  width: 30px;
}
.app-button.is-lg.is-icon-only {
  width: 42px;
}
.app-button.is-block {
  width: 100%;
}
.app-button.is-primary {
  background: var(--brand);
  color: #fff;
  font-weight: 600;
  box-shadow: 0 4px 14px var(--brand-glow);
}
.app-button.is-primary:hover:not(:disabled) {
  background: var(--brand-hover);
}
.app-button.is-secondary {
  border-color: var(--border);
  background: var(--surface);
}
.app-button.is-secondary:hover:not(:disabled) {
  border-color: var(--brand);
  color: var(--brand);
}
.app-button.is-ghost {
  background: transparent;
}
.app-button.is-ghost:hover:not(:disabled) {
  background: var(--surface-2);
  color: var(--text);
}
.app-button.is-text {
  height: auto;
  padding: 0;
  border: 0;
  color: var(--text-3);
}
.app-button.is-text:hover:not(:disabled) {
  color: var(--brand);
}
.app-button.is-soft {
  background: var(--brand-soft);
  color: var(--brand);
}
.app-button.is-soft:hover:not(:disabled) {
  background: var(--brand-softer);
}
.app-button.is-hero {
  border-color: rgba(255, 255, 255, 0.22);
  background: rgba(255, 255, 255, 0.04);
  color: rgba(255, 255, 255, 0.86);
}
.app-button.is-hero:hover:not(:disabled),
.app-button.is-hero.is-active {
  border-color: var(--brand);
  background: var(--brand-soft);
  color: var(--brand);
}
.app-button.is-active {
  border-color: var(--brand);
  color: var(--brand);
  background: var(--brand-soft);
}
.app-button:disabled {
  opacity: 0.45;
  cursor: default;
}
.spinner {
  width: 13px;
  height: 13px;
  flex: none;
  border: 1.5px solid currentColor;
  border-right-color: transparent;
  border-radius: 50%;
  animation: spin 0.7s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>

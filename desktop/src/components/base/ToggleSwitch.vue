<script setup lang="ts">
const props = defineProps<{
  modelValue: boolean
  disabled?: boolean
  label?: string
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
}>()

function toggle() {
  if (!props.disabled) emit('update:modelValue', !props.modelValue)
}
</script>

<template>
  <button
    class="tswitch"
    :class="{ 'is-on': modelValue }"
    type="button"
    role="switch"
    :aria-checked="modelValue"
    :aria-label="label"
    :disabled="disabled"
    @click="toggle"
  >
    <span class="tswitch-knob" />
  </button>
</template>

<style scoped>
.tswitch {
  position: relative;
  flex: none;
  width: 42px;
  height: 24px;
  border-radius: var(--radius-pill);
  background: var(--surface-3);
  box-shadow: inset 0 1px 3px rgba(0, 0, 0, 0.12);
  transition:
    background-color var(--dur) var(--ease),
    box-shadow var(--dur) var(--ease);
}
.tswitch:hover:not(:disabled) {
  box-shadow:
    inset 0 1px 3px rgba(0, 0, 0, 0.12),
    0 0 0 3px var(--brand-soft);
}
.tswitch.is-on {
  background: var(--brand);
  box-shadow: 0 2px 10px var(--brand-glow);
}
.tswitch:disabled {
  opacity: 0.4;
  cursor: default;
}
.tswitch-knob {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25);
  transition: transform var(--dur) var(--ease);
}
.tswitch.is-on .tswitch-knob {
  transform: translateX(18px);
}
</style>

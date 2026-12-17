<script setup lang="ts">
withDefaults(
  defineProps<{
    modelValue: string
    items: readonly { value: string; label: string }[]
    size?: 'sm' | 'md'
  }>(),
  { size: 'md' },
)

const emit = defineEmits<{ 'update:modelValue': [value: string]; change: [value: string] }>()

function select(value: string) {
  emit('update:modelValue', value)
  emit('change', value)
}
</script>

<template>
  <div class="segmented" :class="`is-${size}`" role="radiogroup">
    <button
      v-for="item in items"
      :key="item.value"
      class="segment"
      :class="{ 'is-active': item.value === modelValue }"
      type="button"
      role="radio"
      :aria-checked="item.value === modelValue"
      @click="select(item.value)"
    >
      {{ item.label }}
    </button>
  </div>
</template>

<style scoped>
.segmented {
  display: flex;
  gap: 2px;
  padding: 3px;
  border-radius: var(--radius-pill);
  background: var(--surface-2);
}
.segment {
  height: 28px;
  padding: 0 14px;
  border-radius: var(--radius-pill);
  color: var(--text-3);
  font-size: 12px;
  white-space: nowrap;
  transition:
    color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease);
}
.segment:hover {
  color: var(--text);
}
.segment.is-active {
  background: var(--brand);
  color: #fff;
  font-weight: 600;
}
.segmented.is-sm .segment {
  height: 24px;
  padding: 0 10px;
  font-size: 11px;
}
</style>

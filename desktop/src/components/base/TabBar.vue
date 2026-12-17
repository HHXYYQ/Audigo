<script setup lang="ts">
withDefaults(
  defineProps<{
    modelValue: string
    items: { value: string; label: string; badge?: string | number }[]
    variant?: 'line' | 'pill'
    size?: 'sm' | 'md'
  }>(),
  { variant: 'line', size: 'md' },
)

const emit = defineEmits<{ 'update:modelValue': [value: string]; change: [value: string] }>()

function select(value: string) {
  emit('update:modelValue', value)
  emit('change', value)
}
</script>

<template>
  <div class="tab-bar" :class="[`is-${variant}`, `is-${size}`]" role="tablist">
    <button
      v-for="item in items"
      :key="item.value"
      class="tab"
      :class="{ 'is-active': item.value === modelValue }"
      type="button"
      role="tab"
      :aria-selected="item.value === modelValue"
      @click="select(item.value)"
    >
      {{ item.label }}
      <span v-if="item.badge !== undefined && item.badge !== ''" class="tab-badge">
        {{ item.badge }}
      </span>
    </button>
  </div>
</template>

<style scoped>
.tab-bar {
  display: flex;
  align-items: center;
  gap: 18px;
}
.tab {
  position: relative;
  color: var(--text-3);
  font-size: 13px;
  transition: color var(--dur-fast) var(--ease);
}
.tab-badge {
  margin-left: 4px;
  padding: 1px 5px;
  border-radius: var(--radius-pill);
  background: var(--surface-3);
  color: var(--text-3);
  font-family: var(--font-num);
  font-size: 9.5px;
  line-height: 1.4;
}
.tab:hover {
  color: var(--text);
}
.is-line {
  border-bottom: 1px solid var(--border);
  gap: 20px;
}
.is-line .tab {
  height: 38px;
  padding: 0 1px;
}
.is-line .tab.is-active {
  color: var(--brand);
  font-weight: 600;
}
.is-line .tab.is-active::after {
  position: absolute;
  right: 0;
  bottom: -1px;
  left: 0;
  height: 2px;
  border-radius: 2px;
  background: var(--brand);
  content: '';
}
.is-pill {
  gap: 4px;
}
.is-pill .tab {
  height: 26px;
  padding: 0 10px;
  border-radius: var(--radius-pill);
  font-size: 11.5px;
}
.is-pill .tab.is-active {
  background: var(--surface-2);
  color: var(--text);
}
.is-pill.is-sm .tab {
  height: 24px;
  padding: 0 9px;
  font-size: 11px;
}
</style>

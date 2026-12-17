<script setup lang="ts">
import { computed, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    modelValue: string
    items: { value: string; label: string }[]
    limit?: number
    moreLabel?: string
    collapseLabel?: string
  }>(),
  {
    limit: 12,
    moreLabel: '',
    collapseLabel: '收起分类',
  },
)

const emit = defineEmits<{ 'update:modelValue': [value: string]; change: [value: string] }>()
const expanded = ref(false)

const visible = computed(() => {
  if (!props.limit || expanded.value) return props.items
  return props.items.slice(0, props.limit)
})
const canExpand = computed(() => props.limit > 0 && props.items.length > props.limit)
const moreText = computed(() =>
  expanded.value
    ? props.collapseLabel
    : props.moreLabel || `更多分类 (${props.items.length})`,
)

function select(value: string) {
  if (value === props.modelValue) return
  emit('update:modelValue', value)
  emit('change', value)
}
</script>

<template>
  <div class="chip-row">
    <button
      v-for="item in visible"
      :key="item.value"
      class="chip"
      :class="{ 'is-active': item.value === modelValue }"
      type="button"
      @click="select(item.value)"
    >
      {{ item.label }}
    </button>
    <button
      v-if="canExpand"
      class="chip is-more"
      type="button"
      @click="expanded = !expanded"
    >
      {{ moreText }}
    </button>
  </div>
</template>

<style scoped>
.chip-row {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}
.chip {
  height: 29px;
  padding: 0 13px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text-2);
  font-size: 12px;
  transition:
    color var(--dur-fast) var(--ease),
    border-color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease);
}
.chip:hover {
  border-color: var(--border-strong);
  color: var(--text);
}
.chip.is-active {
  border-color: transparent;
  background: var(--brand-soft);
  color: var(--brand);
  font-weight: 600;
}
.chip.is-more {
  border-style: dashed;
  color: var(--text-3);
}
</style>

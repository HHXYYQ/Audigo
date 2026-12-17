<script setup lang="ts">
withDefaults(
  defineProps<{
    items: { label: string; value: string | number }[]
    columns?: number
  }>(),
  { columns: 4 },
)
</script>

<template>
  <div
    class="stat-grid"
    :style="{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }"
  >
    <div v-for="item in items" :key="item.label" class="stat">
      <span class="value num">{{ item.value }}</span>
      <span class="label">{{ item.label }}</span>
    </div>
  </div>
</template>

<style scoped>
.stat-grid {
  display: grid;
  gap: 10px;
}
.stat {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 3px;
}
.value {
  font-size: 22px;
  font-weight: 650;
  color: var(--brand);
  line-height: 1.2;
}
.label {
  font-size: 11px;
  color: var(--text-3);
}
</style>

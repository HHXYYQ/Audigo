<script setup lang="ts">
withDefaults(
  defineProps<{
    title: string
    subtitle?: string
    more?: string
    compact?: boolean
  }>(),
  { subtitle: '', more: '', compact: false },
)

const emit = defineEmits<{ more: [] }>()
</script>

<template>
  <header class="section-header" :class="{ 'is-compact': compact }">
    <div class="section-title-group">
      <h2 class="section-title">{{ title }}</h2>
      <span v-if="subtitle" class="section-sub">{{ subtitle }}</span>
    </div>
    <slot name="actions">
      <button v-if="more" class="section-more" type="button" @click="emit('more')">
        {{ more }}
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M9 6l6 6-6 6" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
    </slot>
  </header>
</template>

<style scoped>
.section-header {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  margin: 28px 0 14px;
}
.section-header.is-compact {
  margin: 0 0 12px;
}
.section-title-group {
  display: flex;
  align-items: baseline;
  gap: 10px;
}
.section-title {
  font-size: 18px;
  font-weight: 600;
  letter-spacing: 0.2px;
}
.section-sub {
  font-size: 12px;
  color: var(--text-3);
}
.section-more {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font-size: 12px;
  color: var(--text-3);
  transition: color var(--dur-fast) var(--ease);
}
.section-more:hover {
  color: var(--brand);
}
</style>

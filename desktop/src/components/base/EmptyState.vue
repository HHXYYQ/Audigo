<script setup lang="ts">
import Icon from './Icon.vue'
import type { IconName } from './icons'

withDefaults(
  defineProps<{
    icon?: IconName
    title: string
    description?: string
  }>(),
  { icon: 'music' },
)
</script>

<template>
  <div class="empty">
    <div class="empty-icon">
      <Icon :name="icon" :size="30" />
    </div>
    <p class="empty-title">{{ title }}</p>
    <p v-if="description" class="empty-desc">{{ description }}</p>
    <div class="empty-action">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 56px 24px;
  text-align: center;
}
.empty-icon {
  display: grid;
  place-items: center;
  width: 64px;
  height: 64px;
  border-radius: var(--radius-lg);
  background: var(--surface-2);
  color: var(--text-3);
  margin-bottom: 4px;
}
.empty-title {
  font-size: 15px;
  color: var(--text);
}
.empty-desc {
  font-size: 13px;
  color: var(--text-3);
  max-width: 320px;
}
.empty-action:not(:empty) {
  margin-top: 8px;
}
</style>

<script setup lang="ts">
import AppButton from './AppButton.vue'
import EmptyState from './EmptyState.vue'
import type { IconName } from './icons'

const props = withDefaults(
  defineProps<{
    kind?: 'loading' | 'error' | 'empty'
    icon?: IconName
    title?: string
    description?: string
    actionLabel?: string
    compact?: boolean
  }>(),
  {
    kind: 'loading',
    icon: undefined,
    title: '',
    description: '',
    actionLabel: '',
    compact: false,
  },
)

const emit = defineEmits<{ action: [] }>()

const icon = (): IconName => props.icon ?? (props.kind === 'error' ? 'info' : 'music')
const fallbackTitle = () =>
  props.kind === 'error'
    ? '加载失败，检查一下网络'
    : props.kind === 'empty'
      ? '这里还没有内容'
      : '正在加载…'
</script>

<template>
  <div v-if="kind === 'loading'" class="loading" :class="{ 'is-compact': compact }">
    <span class="spinner" aria-hidden="true" />
    <p>{{ title || fallbackTitle() }}</p>
  </div>
  <EmptyState
    v-else
    :icon="icon()"
    :title="title || fallbackTitle()"
    :description="description"
  >
    <AppButton
      v-if="actionLabel"
      variant="secondary"
      size="sm"
      @click="emit('action')"
    >
      {{ actionLabel }}
    </AppButton>
  </EmptyState>
</template>

<style scoped>
.loading {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 56px 24px;
  color: var(--text-3);
  font-size: 12.5px;
}
.loading.is-compact {
  padding: 28px 16px;
}
.spinner {
  width: 22px;
  height: 22px;
  border: 2px solid var(--border-strong);
  border-top-color: var(--brand);
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>

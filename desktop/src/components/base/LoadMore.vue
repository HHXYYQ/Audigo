<script setup lang="ts">
import AppButton from './AppButton.vue'

withDefaults(
  defineProps<{
    hasMore: boolean
    loading?: boolean
    label?: string
    endText?: string
  }>(),
  { loading: false, label: '加载更多', endText: '' },
)

const emit = defineEmits<{ load: [] }>()
</script>

<template>
  <div v-if="hasMore || endText" class="load-more">
    <AppButton
      v-if="hasMore"
      variant="secondary"
      size="sm"
      :loading="loading"
      @click="emit('load')"
    >
      {{ loading ? '加载中…' : label }}
    </AppButton>
    <span v-else-if="endText" class="end">{{ endText }}</span>
  </div>
</template>

<style scoped>
.load-more {
  display: flex;
  justify-content: center;
  padding: 24px 0 4px;
}
.end {
  font-size: 11px;
  color: var(--text-3);
}
</style>

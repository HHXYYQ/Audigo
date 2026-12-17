<script setup lang="ts">
import { useRouter } from 'vue-router'
import Icon from './Icon.vue'

const props = withDefaults(
  defineProps<{
    label?: string
    to?: string
  }>(),
  { label: '返回', to: '' },
)

const router = useRouter()
const emit = defineEmits<{ back: [] }>()

function goBack() {
  emit('back')
  if (props.to) void router.push(props.to)
  else router.back()
}
</script>

<template>
  <button class="back-link" type="button" @click="goBack">
    <Icon name="chevron-left" :size="16" />
    {{ label }}
  </button>
</template>

<style scoped>
.back-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 10px;
  margin-left: -10px;
  border-radius: var(--radius-pill);
  color: var(--text-3);
  font-size: 12px;
  transition:
    color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease);
}
.back-link:hover {
  background: var(--surface-2);
  color: var(--text);
}
</style>

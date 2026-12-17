<script setup lang="ts">
import CoverImage from './CoverImage.vue'

withDefaults(
  defineProps<{
    name: string
    avatar?: string | null
    seed?: string
    meta?: string
    size?: 'sm' | 'md' | 'lg'
  }>(),
  { avatar: null, seed: '', meta: '', size: 'md' },
)

const emit = defineEmits<{ open: [] }>()
</script>

<template>
  <button class="artist-chip" :class="`is-${size}`" type="button" @click="emit('open')">
    <CoverImage
      :seed="seed || name"
      :src="avatar || null"
      :alt="name"
      rounded="full"
    />
    <span class="name ellipsis">{{ name }}</span>
    <span v-if="meta" class="meta ellipsis">{{ meta }}</span>
  </button>
</template>

<style scoped>
.artist-chip {
  display: flex;
  width: 100%;
  min-width: 0;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  color: var(--text-2);
  font-size: 12px;
}
.artist-chip :deep(.cover) {
  width: 76px;
  height: 76px;
  border-radius: 50%;
  transition: transform var(--dur) var(--ease);
}
.artist-chip:hover :deep(.cover) {
  transform: translateY(-2px);
}
.artist-chip:hover {
  color: var(--text);
}
.artist-chip.is-sm {
  width: 64px;
  gap: 6px;
  font-size: 11px;
}
.artist-chip.is-sm :deep(.cover) {
  width: 50px;
  height: 50px;
}
.artist-chip.is-lg {
  gap: 10px;
  font-size: 13px;
}
.artist-chip.is-lg :deep(.cover) {
  width: 104px;
  height: 104px;
}
.name {
  max-width: 100%;
}
.meta {
  max-width: 100%;
  color: var(--text-3);
  font-size: 11px;
}
.artist-chip.is-lg .meta {
  font-size: 11.5px;
}
</style>

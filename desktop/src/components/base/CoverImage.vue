<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Icon from './Icon.vue'

const props = withDefaults(
  defineProps<{
    seed?: string | number | null
    alt?: string
    rounded?: 'sm' | 'md' | 'lg' | 'xl' | 'full'
    /** 真实封面地址（asset:// 或 http） */
    src?: string | null
  }>(),
  { seed: null, alt: '', rounded: 'md', src: null },
)

/** 封面 404 / 证书失败时退到渐变占位，不把 alt 文字露出来 */
const failed = ref(false)
watch(
  () => props.src,
  () => {
    failed.value = false
  },
)

/** 根据 seed 生成稳定的双色渐变，作为无封面时的占位 */
const gradient = computed(() => {
  const raw = String(props.seed ?? props.alt ?? 'audigo')
  let h = 0
  for (let i = 0; i < raw.length; i++) h = (h * 31 + raw.charCodeAt(i)) % 360
  const h1 = h
  const h2 = (h + 48) % 360
  return `linear-gradient(135deg, hsl(${h1} 55% 32%), hsl(${h2} 62% 18%))`
})
</script>

<template>
  <div class="cover" :class="`is-${rounded}`" :style="{ background: gradient }">
    <img v-if="src && !failed" :src="src" :alt="alt" loading="lazy" @error="failed = true" />
    <Icon v-else name="music" :size="28" class="cover-icon" />
  </div>
</template>

<style scoped>
.cover {
  position: relative;
  overflow: hidden;
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
  background: var(--surface-2);
}
.cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.cover-icon {
  color: rgba(255, 255, 255, 0.34);
}
.is-sm {
  border-radius: var(--radius-xs);
}
.is-md {
  border-radius: var(--radius-sm);
}
.is-lg {
  border-radius: var(--radius-md);
}
.is-xl {
  border-radius: var(--radius-lg);
}
.is-full {
  border-radius: 50%;
}
</style>

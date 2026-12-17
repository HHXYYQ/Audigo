<script setup lang="ts">
import { computed } from 'vue'
import CoverImage from './CoverImage.vue'

const props = withDefaults(
  defineProps<{
    kind: string
    title: string
    subtitle?: string
    description?: string
    image?: string | null
    seed?: string
    round?: boolean
    loading?: boolean
  }>(),
  {
    subtitle: '',
    description: '',
    image: null,
    seed: '',
    round: false,
    loading: false,
  },
)

/** 头图用封面本身放大模糊，没有再退回渐变 */
const backdrop = computed(() =>
  props.image
    ? { backgroundImage: `url("${props.image.replace(/"/g, '\\"')}")` }
    : undefined,
)
</script>

<template>
  <section class="hero">
    <div class="hero-bg" :style="backdrop" />
    <div class="hero-veil" />
    <div class="hero-inner">
      <div class="hero-art" :class="{ 'is-round': round }">
        <CoverImage
          :seed="seed || title"
          :src="image || null"
          :alt="title"
          :rounded="round ? 'full' : 'lg'"
        />
      </div>
      <div class="hero-info">
        <p class="kicker">酷狗概念版 · {{ kind }}</p>
        <h1 class="title">{{ title || (loading ? '加载中…' : kind) }}</h1>
        <p v-if="subtitle" class="subtitle">{{ subtitle }}</p>
        <p v-if="description" class="intro line-clamp-2">{{ description }}</p>
        <div class="hero-actions">
          <slot />
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.hero {
  position: relative;
  margin: 14px 0 20px;
  border-radius: var(--radius-xl);
  overflow: hidden;
  border: 1px solid var(--border);
  background: var(--surface-2);
  isolation: isolate;
}
.hero-bg {
  position: absolute;
  inset: -40px;
  background-size: cover;
  background-position: center;
  filter: blur(46px) saturate(1.25) brightness(0.62);
  transform: scale(1.18);
  z-index: 0;
}
.hero-veil {
  position: absolute;
  inset: 0;
  z-index: 1;
  background:
    linear-gradient(90deg, rgba(8, 8, 10, 0.88) 0%, rgba(8, 8, 10, 0.55) 55%, rgba(8, 8, 10, 0.2) 100%),
    linear-gradient(0deg, rgba(8, 8, 10, 0.72), transparent 60%);
}
.hero-inner {
  position: relative;
  z-index: 2;
  display: flex;
  align-items: flex-end;
  gap: 24px;
  padding: 30px 30px 26px;
  min-height: 214px;
}
.hero-art {
  width: 156px;
  height: 156px;
  flex: none;
  border-radius: var(--radius-lg);
  overflow: hidden;
  box-shadow: 0 18px 44px rgba(0, 0, 0, 0.55);
  border: 1px solid rgba(255, 255, 255, 0.12);
}
.hero-art.is-round {
  width: 136px;
  height: 136px;
  border-radius: 50%;
  align-self: center;
}
.hero-info {
  min-width: 0;
  flex: 1;
  padding-bottom: 2px;
}
.kicker {
  font-size: 11px;
  letter-spacing: 1.2px;
  color: rgba(255, 255, 255, 0.55);
}
.title {
  margin-top: 7px;
  font-size: 28px;
  line-height: 1.22;
  font-weight: 700;
  color: #fff;
  text-shadow: 0 2px 18px rgba(0, 0, 0, 0.35);
}
.subtitle {
  margin-top: 8px;
  font-size: 12.5px;
  color: rgba(255, 255, 255, 0.72);
}
.intro {
  margin-top: 8px;
  max-width: 760px;
  font-size: 12px;
  line-height: 1.65;
  color: rgba(255, 255, 255, 0.45);
}
.hero-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 16px;
}
</style>

<script setup lang="ts">
import CoverImage from './CoverImage.vue'
import Icon from './Icon.vue'
import type { IconName } from './icons'
import { formatCount } from '@/utils'

withDefaults(
  defineProps<{
    title: string
    subtitle?: string
    image?: string | null
    seed?: string
    shape?: 'square' | 'round'
    video?: boolean
    playable?: boolean
    playTitle?: string
    badge?: string
    badgeIcon?: IconName
    rightBadge?: string
    playCount?: number
  }>(),
  {
    subtitle: '',
    image: null,
    seed: '',
    shape: 'square',
    video: false,
    playable: false,
    playTitle: '播放',
    badge: '',
    badgeIcon: 'play',
    rightBadge: '',
    playCount: 0,
  },
)

const emit = defineEmits<{ open: []; play: [] }>()
</script>

<template>
  <article
    class="media-card"
    :class="[`is-${shape}`, { 'is-video': video }]"
    @click="emit('open')"
  >
    <div class="art">
      <CoverImage
        :seed="seed || title"
        :src="image || null"
        :alt="title"
        :rounded="shape === 'round' ? 'full' : 'lg'"
      />
      <span v-if="badge" class="badge">
        <Icon :name="badgeIcon" :size="11" />
        {{ badge }}
      </span>
      <span v-else-if="playCount > 0" class="plays">
        <Icon name="headphones" :size="11" />
        {{ formatCount(playCount) }}
      </span>
      <span v-if="rightBadge" class="badge is-right">{{ rightBadge }}</span>
      <button
        v-if="playable"
        class="play"
        type="button"
        :title="playTitle"
        @click.stop="emit('play')"
      >
        <Icon name="play" :size="15" />
      </button>
    </div>
    <p class="title ellipsis">{{ title }}</p>
    <p v-if="subtitle" class="sub ellipsis">{{ subtitle }}</p>
  </article>
</template>

<style scoped>
.media-card {
  min-width: 0;
  cursor: pointer;
}
.art {
  position: relative;
  aspect-ratio: 1;
  border-radius: var(--radius-lg);
  overflow: hidden;
  background: var(--surface-2);
  transition: transform var(--dur) var(--ease);
}
.media-card:hover .art {
  transform: translateY(-3px);
}
.media-card.is-video .art {
  aspect-ratio: 16 / 9;
}
.media-card.is-round {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}
.media-card.is-round .art {
  width: 76px;
  height: 76px;
  aspect-ratio: auto;
  border-radius: 50%;
}
.media-card.is-round:hover .art {
  transform: translateY(-2px);
}
.badge,
.plays {
  position: absolute;
  left: 7px;
  bottom: 7px;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 3px 6px;
  border-radius: var(--radius-pill);
  background: rgba(0, 0, 0, 0.6);
  color: rgba(255, 255, 255, 0.9);
  font-size: 10px;
  line-height: 1;
}
.badge {
  background: var(--brand);
  color: #fff;
}
.badge.is-right {
  right: 7px;
  left: auto;
  background: rgba(0, 0, 0, 0.6);
  font-family: var(--font-num);
}
.play {
  position: absolute;
  right: 8px;
  bottom: 8px;
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  background: var(--brand);
  color: #fff;
  opacity: 0;
  transform: translateY(5px);
  transition:
    opacity var(--dur) var(--ease),
    transform var(--dur) var(--ease);
  box-shadow: 0 5px 14px var(--brand-glow);
}
.media-card:hover .play {
  opacity: 1;
  transform: translateY(0);
}
.title {
  margin-top: 8px;
  font-size: 12.5px;
  font-weight: 500;
}
.is-round .title {
  max-width: 100%;
  font-size: 12px;
  color: var(--text-2);
}
.media-card.is-round:hover .title {
  color: var(--text);
}
.sub {
  margin-top: 2px;
  font-size: 11px;
  color: var(--text-3);
}
</style>

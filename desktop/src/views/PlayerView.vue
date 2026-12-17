<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { usePlayerStore } from '@/stores/player'
import { useLyricsStore } from '@/stores/lyrics'
import { useFavoritesStore } from '@/stores/favorites'
import { useUiStore } from '@/stores/ui'
import CoverImage from '@/components/base/CoverImage.vue'
import LyricScroller from '@/components/lyrics/LyricScroller.vue'
import IconButton from '@/components/base/IconButton.vue'
import Icon from '@/components/base/Icon.vue'
import AppButton from '@/components/base/AppButton.vue'
import { qualityLabel } from '@/utils'

const router = useRouter()
const player = usePlayerStore()
const lyrics = useLyricsStore()
const favorites = useFavoritesStore()
const ui = useUiStore()

const track = computed(() => player.current)
const lines = computed(() => lyrics.doc?.lines ?? [])
const quality = computed(() => (track.value ? qualityLabel(track.value) : ''))
const liked = computed(() => favorites.isFavorite(track.value?.hash))

function toggleFavorite() {
  if (!track.value) {
    ui.toast('还没有在播放的歌曲', 'info')
    return
  }
  void favorites.toggle(track.value)
}

function addToQueue() {
  if (!track.value) {
    ui.toast('还没有在播放的歌曲', 'info')
    return
  }
  player.enqueue(track.value)
  ui.toast('已加入队列', 'success')
}
</script>

<template>
  <div class="player-view">
    <div class="pv-bg">
      <div class="pv-blob b1" />
      <div class="pv-blob b2" />
      <div class="pv-noise" />
    </div>

    <header class="pv-head">
      <IconButton name="chevron-down" :size="20" title="收起" @click="router.back()" />
      <div class="pv-head-right">
        <span v-if="quality" class="pv-quality">{{ quality }}</span>
      </div>
    </header>

    <div class="pv-body">
      <section class="pv-left">
        <div class="pv-cover">
          <CoverImage
            :seed="track?.title ?? 'audigo'"
            :alt="track?.title ?? ''"
            :src="track?.coverUrl || null"
            rounded="xl"
          />
        </div>
        <div class="pv-meta">
          <h1 class="pv-title">{{ track?.title ?? '未在播放' }}</h1>
          <p class="pv-sub">
            {{ track ? `${track.artist} · ${track.album}` : '从曲库选择一首开始' }}
          </p>
          <div class="pv-actions">
            <AppButton
              variant="hero"
              size="sm"
              :icon="liked ? 'heart-fill' : 'heart'"
              :active="liked"
              @click="toggleFavorite"
            >
              {{ liked ? '已收藏' : '收藏' }}
            </AppButton>
            <AppButton
              variant="hero"
              size="sm"
              icon="queue"
              @click="ui.toggleRightPanel('queue')"
            >
              队列
            </AppButton>
            <AppButton variant="hero" size="sm" icon="queue-add" @click="addToQueue">
              加入队列
            </AppButton>
          </div>
        </div>
      </section>

      <section class="pv-lyrics">
        <LyricScroller
          v-if="lines.length"
          :lines="lines"
          :active-index="lyrics.activeIndex"
          :focus-index="lyrics.focusIndex"
          @seek="player.seek"
        />
        <div v-else class="pv-no-lyric">
          <Icon name="lyrics" :size="30" />
          <p>暂无歌词</p>
          <span>播放带歌词的歌曲后自动加载</span>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.player-view {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
}
.pv-bg {
  position: absolute;
  inset: 0;
  z-index: 0;
  overflow: hidden;
  background: var(--bg);
}
.pv-blob {
  position: absolute;
  border-radius: 50%;
  filter: blur(90px);
  opacity: 0.5;
}
.b1 {
  width: 620px;
  height: 620px;
  left: -160px;
  top: -180px;
  background: radial-gradient(circle, rgba(0, 166, 255, 0.55), transparent 62%);
}
.b2 {
  width: 560px;
  height: 560px;
  right: -120px;
  bottom: -160px;
  background: radial-gradient(circle, rgba(123, 92, 255, 0.45), transparent 62%);
}
.pv-noise {
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, rgba(0, 0, 0, 0.12), rgba(0, 0, 0, 0.5));
}
.pv-head {
  position: relative;
  z-index: 2;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 18px 22px;
  flex: none;
}
.pv-head-right {
  margin-left: auto;
}
.pv-quality {
  padding: 3px 8px;
  border-radius: 4px;
  border: 1px solid var(--brand);
  color: var(--brand);
  font-size: 10px;
  font-family: var(--font-num);
}
.pv-body {
  position: relative;
  z-index: 2;
  display: grid;
  grid-template-columns: minmax(280px, 420px) 1fr;
  gap: 48px;
  flex: 1;
  min-height: 0;
  padding: 0 56px 28px;
  align-items: center;
  max-width: 1280px;
  width: 100%;
  margin: 0 auto;
}
.pv-left {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.pv-cover {
  width: 100%;
  aspect-ratio: 1;
  border-radius: var(--radius-xl);
  overflow: hidden;
  box-shadow: 0 40px 100px rgba(0, 0, 0, 0.55);
}
.pv-meta {
  margin-top: 24px;
}
.pv-title {
  font-size: 28px;
  font-weight: 700;
  letter-spacing: 0.4px;
}
.pv-sub {
  margin-top: 8px;
  font-size: 13px;
  color: rgba(255, 255, 255, 0.5);
}
.pv-actions {
  display: flex;
  gap: 8px;
  margin-top: 18px;
}
.pv-lyrics {
  height: 100%;
  min-height: 0;
}
.pv-no-lyric {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  height: 100%;
  color: rgba(255, 255, 255, 0.42);
}
.pv-no-lyric p {
  font-size: 14px;
  color: rgba(255, 255, 255, 0.62);
}
.pv-no-lyric span {
  font-size: 12px;
}
</style>

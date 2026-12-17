<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { usePlayerStore } from '@/stores/player'
import { useFavoritesStore } from '@/stores/favorites'
import { useUiStore } from '@/stores/ui'
import { useSettingsStore } from '@/stores/settings'
import { useLyricsStore } from '@/stores/lyrics'
import Icon from '@/components/base/Icon.vue'
import IconButton from '@/components/base/IconButton.vue'
import type { IconName } from '@/components/base/icons'
import CoverImage from '@/components/base/CoverImage.vue'
import ProgressBar from './ProgressBar.vue'
import VolumeControl from './VolumeControl.vue'
import { qualityLabel } from '@/utils'

const player = usePlayerStore()
const ui = useUiStore()
const favorites = useFavoritesStore()
const settings = useSettingsStore()
const lyrics = useLyricsStore()
const router = useRouter()

const track = computed(() => player.current)
const quality = computed(() => (track.value ? qualityLabel(track.value) : ''))
const playIcon = computed(() => (player.isPlaying ? 'pause' : 'play'))
const liked = computed(() => favorites.isFavorite(track.value?.hash))

const modeIcon = computed<IconName>(() => {
  switch (player.playMode) {
    case 'one':
      return 'repeat-1'
    case 'off':
      return 'order'
    case 'shuffle':
      return 'shuffle'
    default:
      return 'repeat'
  }
})

const modeLabel = computed(() => {
  switch (player.playMode) {
    case 'one':
      return '单曲循环'
    case 'off':
      return '顺序播放'
    case 'shuffle':
      return '随机播放'
    default:
      return '列表循环'
  }
})

function toggleFavorite() {
  if (track.value) void favorites.toggle(track.value)
}

/** 词按钮 = 歌词窗口开关（桌面/任务栏二选一）：关掉当前模式，再点按当前模式重新打开 */
async function toggleLyricsWindow() {
  // 恢复会话/歌词请求失败时 doc 可能是空的，点开歌词前再兜底取一次
  if (track.value && !lyrics.hasLyrics) void lyrics.load(track.value.id, true)
  const mode = settings.settings.showTaskbarLyrics ? 'taskbar' : 'desktop'
  const open = mode === 'taskbar' ? settings.settings.showTaskbarLyrics : settings.settings.showDesktopLyrics
  try {
    await settings.setLyricsWindow(mode, !open)
    ui.toast(!open ? '歌词窗口已开启' : '歌词窗口已关闭', 'success')
  } catch {
    ui.toast('歌词窗口需要在 Tauri 环境使用', 'info')
  }
}
</script>

<template>
  <footer class="player-bar">
    <div class="pb-left" title="打开播放页" @click="router.push('/player')">
      <div class="pb-cover" :class="{ 'is-empty': !track }">
        <CoverImage
          v-if="track"
          :seed="track.title"
          :alt="track.title"
          :src="track.coverUrl || null"
          rounded="md"
        />
        <Icon v-else name="music" :size="20" />
      </div>
      <div class="pb-meta">
        <p class="pb-title ellipsis">{{ track?.title ?? '未在播放' }}</p>
        <p class="pb-artist ellipsis">{{ track?.artist ?? '选一首歌开始' }}</p>
      </div>
    </div>

    <div class="pb-center">
      <div class="pb-controls">
        <IconButton
          :name="liked ? 'heart-fill' : 'heart'"
          :size="17"
          :title="liked ? '取消收藏' : '收藏到「我喜欢」'"
          :class="{ 'is-liked': liked }"
          :disabled="!track"
          @click="toggleFavorite"
        />
        <IconButton name="skip-back" :size="18" title="上一首" :disabled="!track" @click="player.prev()" />
        <button class="pb-play" type="button" :disabled="!track" @click="player.toggle()">
          <Icon :name="playIcon" :size="20" />
        </button>
        <IconButton name="skip-forward" :size="18" title="下一首" :disabled="!track" @click="player.next()" />
        <IconButton
          :name="modeIcon"
          :size="17"
          :title="modeLabel"
          :active="player.playMode !== 'off'"
          @click="player.cycleMode()"
        />
      </div>
      <ProgressBar :duration-ms="player.state.durationMs" @seek="player.seek($event)" />
    </div>

    <div class="pb-right">
      <span v-if="quality" class="pb-quality">{{ quality }}</span>
      <button
        class="lyric-btn"
        :class="{ 'is-active': settings.settings.showDesktopLyrics || settings.settings.showTaskbarLyrics }"
        type="button"
        title="桌面歌词"
        @click="toggleLyricsWindow"
      >
        词
      </button>
      <IconButton
        name="queue"
        :size="17"
        title="播放队列"
        :active="ui.rightPanelOpen && ui.rightTab === 'queue'"
        @click="ui.toggleRightPanel('queue')"
      />
      <VolumeControl />
    </div>
  </footer>
</template>

<style scoped>
.player-bar {
  position: relative;
  z-index: 40;
  display: grid;
  grid-template-columns: minmax(220px, 1fr) minmax(360px, 1.6fr) minmax(220px, 1fr);
  align-items: center;
  gap: 20px;
  height: var(--player-h);
  padding: 0 18px;
  flex: none;
  background: var(--glass);
  backdrop-filter: blur(28px) saturate(170%);
  border-top: 1px solid var(--border);
}
.pb-left {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
  cursor: pointer;
}
.pb-cover {
  width: 46px;
  height: 46px;
  flex: none;
  border-radius: var(--radius-md);
  overflow: hidden;
  background: var(--surface-2);
}
.pb-cover.is-empty {
  display: grid;
  place-items: center;
  color: var(--text-3);
}
.pb-meta {
  min-width: 0;
  flex: 1;
}
.pb-title {
  font-size: 13.5px;
  font-weight: 600;
}
.pb-artist {
  font-size: 11.5px;
  color: var(--text-3);
}
.is-liked {
  color: #ff4d6a;
}
.pb-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  justify-self: center;
  width: min(560px, 100%);
}
.pb-controls {
  display: flex;
  align-items: center;
  gap: 6px;
}
.pb-play {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  margin: 0 4px;
  border-radius: 50%;
  background: var(--brand);
  color: #fff;
  box-shadow: 0 6px 18px var(--brand-glow);
  transition:
    transform var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease);
}
.pb-play:hover:not(:disabled) {
  background: var(--brand-hover);
  transform: scale(1.05);
}
.pb-play:active:not(:disabled) {
  transform: scale(0.96);
}
.pb-play:disabled {
  opacity: 0.4;
  cursor: default;
  box-shadow: none;
}
.pb-right {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
}
.pb-quality {
  margin-right: 6px;
  padding: 2px 7px;
  border-radius: 4px;
  border: 1px solid var(--brand);
  color: var(--brand);
  font-size: 10px;
  font-family: var(--font-num);
  letter-spacing: 0.2px;
}
/* 桌面歌词开关：保留明确的「词」字，和两侧图标按钮同高 */
.lyric-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border-radius: var(--radius-sm);
  color: var(--text-2);
  font-size: 14px;
  font-weight: 700;
  line-height: 1;
  transition:
    color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease),
    transform var(--dur-fast) var(--ease);
}
.lyric-btn:hover {
  color: var(--text);
  background: var(--surface-hover);
}
.lyric-btn:active {
  transform: scale(0.94);
}
.lyric-btn.is-active {
  color: var(--brand);
  background: var(--brand-soft);
}
</style>

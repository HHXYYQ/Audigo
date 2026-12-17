<script setup lang="ts">
import { computed } from 'vue'
import { usePlayerStore } from '@/stores/player'
import { useLyricsStore } from '@/stores/lyrics'
import { useUiStore } from '@/stores/ui'
import Icon from '@/components/base/Icon.vue'
import IconButton from '@/components/base/IconButton.vue'
import CoverImage from '@/components/base/CoverImage.vue'
import TabBar from '@/components/base/TabBar.vue'
import LyricScroller from '@/components/lyrics/LyricScroller.vue'
import { formatDuration } from '@/utils'

const player = usePlayerStore()
const lyrics = useLyricsStore()
const ui = useUiStore()

const lines = computed(() => lyrics.doc?.lines ?? [])
const rightTabs = computed<{ value: string; label: string; badge?: number }[]>(() => [
  { value: 'queue', label: '播放队列', badge: player.queue.length || undefined },
  { value: 'lyrics', label: '歌词' },
])

function onRightTab(value: string) {
  ui.rightTab = value as 'queue' | 'lyrics'
}

function playAt(i: number) {
  void player.playAt(player.queue, i)
}
</script>

<template>
  <aside class="right-panel">
    <header class="rp-header">
      <TabBar
        :model-value="ui.rightTab"
        :items="rightTabs"
        variant="pill"
        size="sm"
        @change="onRightTab"
      />
      <IconButton name="x" :size="16" title="收起" @click="ui.rightPanelOpen = false" />
    </header>

    <div v-if="ui.rightTab === 'queue'" class="rp-body">
      <div v-if="player.queue.length === 0" class="rp-empty">
        <Icon name="queue" :size="26" />
        <p>队列是空的</p>
        <span>从曲库中挑一首开始播放</span>
      </div>
      <ul v-else class="queue-list">
        <li
          v-for="(track, i) in player.queue"
          :key="`${track.id}-${i}`"
          class="queue-item"
          :class="{ 'is-current': i === player.index }"
          @dblclick="playAt(i)"
        >
          <span class="qi-index">
            <Icon v-if="i === player.index" name="playing" :size="14" />
            <template v-else>{{ i + 1 }}</template>
          </span>
          <div class="qi-cover">
            <CoverImage :seed="track.title" :alt="track.title" rounded="sm" />
          </div>
          <div class="qi-meta">
            <p class="qi-title ellipsis">{{ track.title }}</p>
            <p class="qi-artist ellipsis">{{ track.artist }}</p>
          </div>
          <span class="qi-duration num">{{ formatDuration(track.durationMs) }}</span>
        </li>
      </ul>
    </div>

    <div v-else class="rp-body rp-lyrics">
      <LyricScroller
        v-if="lines.length"
        :lines="lines"
        :active-index="lyrics.activeIndex"
        :focus-index="lyrics.focusIndex"
        compact
        @seek="player.seek"
      />
      <div v-else class="rp-empty">
        <Icon name="lyrics" :size="26" />
        <p>暂无歌词</p>
        <span>播放歌曲后自动加载</span>
      </div>
    </div>
  </aside>
</template>

<style scoped>
.right-panel {
  display: flex;
  flex-direction: column;
  width: var(--right-panel-w);
  flex: none;
  background: var(--surface);
  border-left: 1px solid var(--border);
}
.rp-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 48px;
  padding: 0 10px 0 16px;
  border-bottom: 1px solid var(--border);
}
.rp-body {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}
.rp-lyrics {
  display: flex;
}
.rp-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 80px 20px;
  color: var(--text-3);
  text-align: center;
}
.rp-empty p {
  font-size: 13px;
  color: var(--text-2);
}
.rp-empty span {
  font-size: 12px;
}
.queue-list {
  height: 100%;
  overflow-y: auto;
  padding: 6px;
}
.queue-item {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 6px;
  border-radius: var(--radius-sm);
  transition: background-color var(--dur-fast) var(--ease);
  cursor: default;
}
.queue-item:hover {
  background: var(--surface-hover);
}
.queue-item.is-current {
  background: var(--brand-soft);
}
.qi-index {
  width: 18px;
  text-align: center;
  font-size: 11px;
  color: var(--text-3);
  font-family: var(--font-num);
}
.queue-item.is-current .qi-index {
  color: var(--brand);
}
.qi-cover {
  width: 34px;
  height: 34px;
  flex: none;
}
.qi-meta {
  min-width: 0;
  flex: 1;
}
.qi-title {
  font-size: 12.5px;
}
.queue-item.is-current .qi-title {
  color: var(--brand);
}
.qi-artist {
  font-size: 11px;
  color: var(--text-3);
}
.qi-duration {
  font-size: 11px;
  color: var(--text-3);
}
</style>

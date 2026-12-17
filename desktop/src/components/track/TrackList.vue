<script setup lang="ts">
import type { Track } from '@/api/types'
import VirtualList from '@/components/base/VirtualList.vue'
import EmptyState from '@/components/base/EmptyState.vue'
import TrackRow from './TrackRow.vue'

withDefaults(
  defineProps<{
    tracks: Track[]
    activeId?: number | null
    playing?: boolean
    showAlbum?: boolean
    playlistId?: string
    /** 嵌入卡片时按行数给定高度；不传则撑满父容器 */
    rows?: number
  }>(),
  { activeId: null, playing: false, showAlbum: true, playlistId: undefined, rows: undefined },
)

const emit = defineEmits<{ play: [index: number] }>()
</script>

<template>
  <div
    class="track-list"
    :style="rows ? { height: `${rows * 56 + 54}px` } : undefined"
  >
    <div class="list-head" :class="{ 'no-album': !showAlbum }">
      <span class="lh-index">#</span>
      <span />
      <span>标题</span>
      <span v-if="showAlbum">专辑</span>
      <span class="lh-right">时长</span>
      <span />
    </div>
    <div class="list-body">
      <VirtualList v-if="tracks.length" :count="tracks.length" :item-height="56">
        <template #default="{ index }">
          <TrackRow
            :track="tracks[index]"
            :index="index"
            :active="tracks[index]?.id === activeId"
            :playing="playing"
            :show-album="showAlbum"
            :playlist-id="playlistId"
            @play="emit('play', $event)"
          />
        </template>
      </VirtualList>
      <EmptyState
        v-else
        icon="music"
        title="这里还没有歌"
        description="扫描本地文件夹，或换一个筛选条件试试"
      />
    </div>
  </div>
</template>

<style scoped>
.track-list {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}
.list-head {
  display: grid;
  grid-template-columns: 34px 40px minmax(140px, 2.2fr) minmax(90px, 1.4fr) 52px 62px;
  gap: 10px;
  align-items: center;
  height: 36px;
  padding: 0 10px;
  border-bottom: 1px solid var(--border);
  font-size: 11.5px;
  color: var(--text-3);
  flex: none;
}
.list-head span:nth-child(2) {
  min-width: 0;
}
.list-head.no-album {
  grid-template-columns: 34px 40px minmax(160px, 1fr) 52px 62px;
}
.lh-index {
  text-align: center;
}
.lh-right {
  text-align: right;
}
.list-body {
  flex: 1;
  min-height: 0;
  padding: 6px 0 12px;
}
</style>

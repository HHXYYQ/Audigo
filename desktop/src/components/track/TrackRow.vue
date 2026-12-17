<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { api } from '@/api'
import type { Track } from '@/api/types'
import CoverImage from '@/components/base/CoverImage.vue'
import IconButton from '@/components/base/IconButton.vue'
import { useContextMenu } from '@/composables/useContextMenu'
import { usePlayerStore } from '@/stores/player'
import { useFavoritesStore } from '@/stores/favorites'
import { useDownloadsStore } from '@/stores/downloads'
import { useUiStore } from '@/stores/ui'
import { formatDuration } from '@/utils'

const props = defineProps<{
  track: Track
  index: number
  active?: boolean
  playing?: boolean
  showAlbum?: boolean
  /** 当前查看的云歌单；传了才显示「从歌单移除」 */
  playlistId?: string
}>()

const emit = defineEmits<{ play: [index: number] }>()

const player = usePlayerStore()
const ui = useUiStore()
const menu = useContextMenu()
const favorites = useFavoritesStore()
const downloads = useDownloadsStore()
const router = useRouter()

function openArtist() {
  if (props.track.artistId) router.push(`/artist/${props.track.artistId}`)
}

function openAlbum() {
  if (props.track.albumId) router.push(`/album/${props.track.albumId}`)
}

const liked = computed(() => favorites.isFavorite(props.track.hash))

function onHeart() {
  void favorites.toggle(props.track)
}

/** 本地曲目直接定位原文件；在线曲目只有下载完成才有文件可定位。 */
async function revealTrack() {
  const path =
    props.track.path ||
    downloads.items.find((item) => item.hash === props.track.hash)?.path
  if (!path) {
    ui.toast('先下载到本地，才能在文件夹中显示', 'info')
    return
  }
  try {
    await api.revealFile(path)
  } catch (e) {
    ui.toast(`打不开文件夹：${e}`, 'error')
  }
}

function onMenu(e: MouseEvent) {
  menu.open(e, [
    { label: '播放', icon: 'play', action: () => emit('play', props.index) },
    {
      label: '下一首播放',
      icon: 'skip-forward',
      action: () => {
        player.playNext(props.track)
        ui.toast('已插到下一首播放', 'success')
      },
    },
    {
      label: '添加队列',
      icon: 'plus',
      action: () => {
        player.enqueue(props.track)
        ui.toast('已加入队列', 'success')
      },
    },
    ...(props.track.source === 'kugou' && props.track.hash
      ? [
          {
            label: '歌曲信息 / 更多版本',
            icon: 'info' as const,
            action: () => ui.openSongInfo(props.track),
          },
        ]
      : []),
    { divider: true, label: '' },
    {
      label: liked.value ? '取消收藏' : '收藏到「我喜欢」',
      icon: 'heart',
      action: () => void favorites.toggle(props.track),
    },
    ...(props.playlistId
      ? [
          {
            label: '从当前歌单移除',
            icon: 'minus' as const,
            action: () =>
              void favorites.removeFromPlaylist(props.track, props.playlistId as string),
          },
        ]
      : []),
    {
      label: '收藏到歌单…',
      icon: 'list',
      action: () => {
        if (props.track.source !== 'kugou' || !props.track.hash) {
          ui.toast('本地歌曲暂不支持收藏到酷狗账号', 'info')
          return
        }
        ui.openPlaylistPicker(props.track)
      },
    },
    {
      label:
        props.track.hash && downloads.progress[props.track.hash]?.status === 'downloading'
          ? '下载中…'
          : '下载到本地',
      icon: 'download',
      action: () => {
        if (props.track.source !== 'kugou') {
          ui.toast('本地歌曲本来就在硬盘上', 'info')
          return
        }
        void downloads.download(props.track)
      },
    },
    {
      label: '在文件夹中显示',
      icon: 'folder-open',
      action: () => void revealTrack(),
    },
  ])
}
</script>

<template>
  <div
    class="track-row"
    :class="{ 'is-active': active, 'no-album': !showAlbum }"
    @dblclick="emit('play', index)"
    @contextmenu="onMenu"
  >
    <div class="tr-index">
      <span v-if="!active" class="num">{{ String(index + 1).padStart(2, '0') }}</span>
      <IconButton
        v-else
        class="tr-play"
        dense
        :name="playing ? 'volume' : 'play'"
        :size="15"
        @click.stop="emit('play', index)"
      />
    </div>

    <div class="tr-cover">
      <CoverImage
        :seed="track.title"
        :alt="track.title"
        :src="track.coverUrl || null"
        rounded="sm"
      />
    </div>

    <div class="tr-main">
      <p class="tr-title ellipsis">{{ track.title }}</p>
      <p class="tr-artist ellipsis">
        <button
          v-if="track.artistId"
          class="tr-link"
          type="button"
          @click.stop="openArtist"
        >
          {{ track.artist }}
        </button>
        <span v-else>{{ track.artist }}</span>
      </p>
    </div>

    <p v-if="showAlbum" class="tr-album ellipsis">
      <button v-if="track.albumId" class="tr-link" type="button" @click.stop="openAlbum">
        {{ track.album }}
      </button>
      <span v-else>{{ track.album }}</span>
    </p>

    <span class="tr-duration num">{{ formatDuration(track.durationMs) }}</span>

    <div class="tr-actions">
      <IconButton
        class="tr-heart"
        dense
        :active="liked"
        :name="liked ? 'heart-fill' : 'heart'"
        :size="15"
        :title="liked ? '取消收藏' : '收藏到「我喜欢」'"
        @click.stop="onHeart"
      />
      <IconButton
        dense
        name="more"
        :size="15"
        title="更多"
        @click.stop="onMenu"
      />
    </div>
  </div>
</template>

<style scoped>
.track-row {
  display: grid;
  grid-template-columns: 34px 40px minmax(140px, 2.2fr) minmax(90px, 1.4fr) 52px 62px;
  align-items: center;
  gap: 10px;
  height: 100%;
  padding: 0 10px;
  border-radius: var(--radius-sm);
  cursor: default;
  transition: background-color var(--dur-fast) var(--ease);
}
.track-row:hover {
  background: var(--surface-hover);
}
.track-row.is-active {
  background: var(--brand-soft);
}
.track-row.no-album {
  grid-template-columns: 34px 40px minmax(160px, 1fr) 52px 62px;
}
.tr-index {
  text-align: center;
  font-size: 12px;
  color: var(--text-3);
}
.tr-play {
  border-radius: var(--radius-pill);
  color: var(--brand);
}
.tr-cover {
  width: 40px;
  height: 40px;
}
.tr-main {
  min-width: 0;
}
.tr-title {
  font-size: 13.5px;
  color: var(--text);
}
.track-row.is-active .tr-title {
  color: var(--brand);
  font-weight: 600;
}
.tr-artist {
  font-size: 12px;
  color: var(--text-3);
}
.tr-album {
  font-size: 12px;
  color: var(--text-2);
}
.tr-link {
  color: inherit;
  text-align: left;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tr-link:hover {
  color: var(--brand);
  text-decoration: underline;
}
.tr-duration {
  font-size: 12px;
  color: var(--text-3);
  text-align: right;
}
.tr-actions {
  display: flex;
  justify-content: flex-end;
  gap: 2px;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease);
}
.track-row:hover .tr-actions {
  opacity: 1;
}
.tr-actions :deep(.icon-btn.is-active) {
  color: #ff4d6a;
}
</style>

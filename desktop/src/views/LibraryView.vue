<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { api } from '@/api'
import type { HistoryTrack, SortKey } from '@/api/types'
import { useAccountStore } from '@/stores/account'
import { useFavoritesStore } from '@/stores/favorites'
import { useDownloadsStore } from '@/stores/downloads'
import { useLibraryStore } from '@/stores/library'
import { usePlayerStore } from '@/stores/player'
import { useSettingsStore } from '@/stores/settings'
import { useUiStore } from '@/stores/ui'
import TrackList from '@/components/track/TrackList.vue'
import RecentList from '@/components/track/RecentList.vue'
import DownloadsList from '@/components/track/DownloadsList.vue'
import IconButton from '@/components/base/IconButton.vue'
import Icon from '@/components/base/Icon.vue'
import PageHeader from '@/components/base/PageHeader.vue'
import AppButton from '@/components/base/AppButton.vue'
import TabBar from '@/components/base/TabBar.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import LoadMore from '@/components/base/LoadMore.vue'
import PromptDialog from '@/components/base/PromptDialog.vue'

const route = useRoute()
const library = useLibraryStore()
const player = usePlayerStore()
const settings = useSettingsStore()
const ui = useUiStore()
const account = useAccountStore()
const favorites = useFavoritesStore()
const downloads = useDownloadsStore()

const preset = computed(() => String(route.params.preset ?? 'all'))
const isFavorites = computed(() => preset.value === 'favorites')

const meta = computed(() => {
  switch (preset.value) {
    case 'recent':
      return { title: '最近播放', desc: '本机与账号的播放记录 · 按时间倒序' }
    case 'favorites':
      return { title: '我的收藏', desc: '酷狗账号「我喜欢」· 云端同步' }
    case 'downloads':
      return { title: '下载管理', desc: '离线可用的歌曲' }
    default:
      return { title: '本地音乐', desc: '只显示本机扫描到的音乐文件' }
  }
})

/** 收藏页当前看的是哪个云歌单：默认「我喜欢」，也可以切到账号里的其它歌单 */
const viewingOtherList = computed(
  () =>
    isFavorites.value &&
    !!favorites.currentPlaylist &&
    favorites.currentPlaylist.listId !== favorites.favoriteListId,
)

const pageTitle = computed(() => {
  if (viewingOtherList.value) return favorites.currentPlaylist?.name ?? '歌单'
  return meta.value.title
})

/** 系统歌单「默认收藏」只读；「我喜欢」走红心，不走这里 */
const manageableList = computed(() => {
  const list = favorites.currentPlaylist
  return viewingOtherList.value && !!list && !list.name.includes('默认收藏')
})

const pageDesc = computed(() => {
  if (viewingOtherList.value) return '酷狗账号云歌单 · 云端同步'
  return meta.value.desc
})

const pickerOpen = ref(false)
const plWrap = ref<HTMLElement | null>(null)
const renameOpen = ref(false)
const renameBusy = ref(false)
const createOpen = ref(false)
const createBusy = ref(false)
const deleteArmed = ref(false)
let deleteTimer: number | null = null
const downloadArmed = ref(false)
let downloadTimer: number | null = null

function onDocClick(e: MouseEvent) {
  if (!plWrap.value?.contains(e.target as Node)) pickerOpen.value = false
}

function chooseList(id: string) {
  pickerOpen.value = false
  void favorites.selectList(id)
}

const sorts: Array<{ key: SortKey; label: string }> = [
  { key: 'added', label: '最近添加' },
  { key: 'title', label: '标题' },
  { key: 'artist', label: '歌手' },
  { key: 'played', label: '播放最多' },
]
const sortTabs = sorts.map((s) => ({ value: s.key, label: s.label }))

const busy = ref(false)

/* 播放历史 */
const recent = ref<HistoryTrack[]>([])
const recentLoaded = ref(false)
const recentLoading = ref(false)

async function loadRecent() {
  if (recentLoading.value) return
  recentLoading.value = true
  try {
    recent.value = await api.recentTracks(200)
    recentLoaded.value = true
  } catch (err) {
    ui.toast(`播放记录没读出来：${String(err)}`, 'error')
  } finally {
    recentLoading.value = false
  }
}

async function clearRecent() {
  try {
    await api.clearHistory()
    recent.value = []
    ui.toast('已清空播放记录', 'info')
  } catch (err) {
    ui.toast(`清空失败：${String(err)}`, 'error')
  }
}

const shown = computed(() => {
  if (isFavorites.value) return favorites.tracks
  if (preset.value === 'recent') return recent.value
  if (preset.value === 'downloads') return []
  return library.tracks
})

const countText = computed(() => {
  if (isFavorites.value) return favorites.total
  if (preset.value === 'downloads') return downloads.items.length
  return shown.value.length
})

const showSort = computed(() => preset.value === 'all')

const progressText = computed(() => {
  const p = library.progress
  if (!p) return ''
  if (p.phase === 'done') return '扫描完成'
  return `正在扫描 ${p.done}/${p.total || '…'}`
})

const progressPercent = computed(() => {
  const p = library.progress
  if (!p || !p.total) return 0
  return Math.min(100, Math.round((p.done / p.total) * 100))
})

async function scan() {
  if (busy.value) return
  busy.value = true
  try {
    if (settings.settings.musicDirs.length === 0) {
      const dir = await settings.addMusicFolder()
      if (!dir) {
        ui.toast('先选择一个音乐文件夹', 'info')
        return
      }
    }
    await library.scan(settings.settings.musicDirs)
    ui.toast(`扫描完成，共 ${library.total} 首`, 'success')
  } catch (err) {
    ui.toast(`扫描失败：${String(err)}`, 'error')
  } finally {
    busy.value = false
  }
}

function playIndex(i: number) {
  void player.playAt(shown.value, i)
}

function playAll() {
  if (!shown.value.length) return
  void player.playAt(shown.value, 0)
}

function onSortChange(value: string) {
  library.setSort(value as SortKey)
}

const batchBusy = computed(() => !!downloads.batch?.active)
const batchText = computed(() => {
  const b = downloads.batch
  if (b?.active) return `下载中 ${b.done}/${b.total}`
  if (downloadArmed.value) return `确认下载 ${shown.value.length} 首`
  return '下载当前列表'
})

function openRename() {
  if (manageableList.value) renameOpen.value = true
}

async function submitCreate(name: string) {
  if (createBusy.value) return
  createBusy.value = true
  try {
    const created = await favorites.createPlaylist(name)
    if (created) {
      createOpen.value = false
      if (preset.value === 'favorites') await favorites.selectList(created.listId)
    }
  } finally {
    createBusy.value = false
  }
}

async function submitRename(name: string) {
  const list = favorites.currentPlaylist
  if (!list || renameBusy.value) return
  renameBusy.value = true
  try {
    const ok = await favorites.renamePlaylist(list.listId, name)
    if (ok) renameOpen.value = false
  } finally {
    renameBusy.value = false
  }
}

function askDelete() {
  if (!manageableList.value || !favorites.currentPlaylist) return
  if (!deleteArmed.value) {
    deleteArmed.value = true
    ui.toast('再点一次「确认删除」会删掉整个歌单', 'info')
    if (deleteTimer) window.clearTimeout(deleteTimer)
    deleteTimer = window.setTimeout(() => {
      deleteArmed.value = false
      deleteTimer = null
    }, 4000)
    return
  }
  if (deleteTimer) window.clearTimeout(deleteTimer)
  deleteTimer = null
  deleteArmed.value = false
  const list = favorites.currentPlaylist
  if (list) void favorites.deletePlaylist(list.listId)
}

async function downloadAll() {
  if (batchBusy.value || !shown.value.length) return
  if (!downloadArmed.value && shown.value.length > 20) {
    downloadArmed.value = true
    ui.toast(`将下载当前列表 ${shown.value.length} 首，再点一次确认`, 'info')
    if (downloadTimer) window.clearTimeout(downloadTimer)
    downloadTimer = window.setTimeout(() => {
      downloadArmed.value = false
      downloadTimer = null
    }, 4000)
    return
  }
  if (downloadTimer) window.clearTimeout(downloadTimer)
  downloadTimer = null
  downloadArmed.value = false
  const result = await downloads.batchDownload(shown.value)
  if (!result.total) {
    ui.toast('当前列表都已经下载过了', 'info')
    return
  }
  const bits = [`成功 ${result.done} 首`]
  if (result.existing) bits.push(`已有 ${result.existing} 首`)
  if (result.failed) {
    const reason = result.lastError ? `（${result.lastError.slice(0, 60)}）` : ''
    bits.push(`失败 ${result.failed} 首${reason}`)
  }
  if (isFavorites.value && favorites.hasMore) bits.push('还有更多歌曲，滚动加载后可继续')
  ui.toast(`批量下载结束：${bits.join('，')}`, result.failed ? 'info' : 'success')
}

onMounted(() => {
  document.addEventListener('click', onDocClick)
  if (!library.tracks.length) void library.loadAll()
  if (isFavorites.value && account.loggedIn && !favorites.loaded) void favorites.loadSongs()
  if (preset.value === 'recent') void loadRecent()
})

onBeforeUnmount(() => {
  document.removeEventListener('click', onDocClick)
  if (deleteTimer) window.clearTimeout(deleteTimer)
  if (downloadTimer) window.clearTimeout(downloadTimer)
})

watch(preset, (p) => {
  if (p === 'favorites' && account.loggedIn && !favorites.loaded) void favorites.loadSongs()
  if (p === 'recent') void loadRecent()
})

watch(
  () => favorites.listId,
  () => {
    deleteArmed.value = false
    downloadArmed.value = false
  },
)
</script>

<template>
  <div class="library">
    <PageHeader
      class="lib-head"
      :title="pageTitle"
      :description="`${pageDesc} · 共 ${countText} 首`"
    >
      <template #actions>
        <div class="lib-actions">
        <div v-if="isFavorites && account.loggedIn" ref="plWrap" class="pl-select">
          <button class="pl-btn" type="button" @click.stop="pickerOpen = !pickerOpen">
            <Icon name="list" :size="14" />
            <span class="pl-current ellipsis">{{ favorites.currentPlaylist?.name ?? '我喜欢' }}</span>
            <Icon name="chevron-down" :size="12" />
          </button>
          <Transition name="fade">
            <div v-if="pickerOpen" class="pl-menu" @click.stop>
              <button
                v-for="list in favorites.orderedPlaylists"
                :key="list.listId"
                class="pl-item"
                :class="{ 'is-active': list.listId === favorites.listId }"
                type="button"
                @click="chooseList(list.listId)"
              >
                <Icon
                  :name="list.listId === favorites.favoriteListId ? 'heart-fill' : 'list'"
                  :size="14"
                  class="pl-item-icon"
                  :class="{ 'is-fav': list.listId === favorites.favoriteListId }"
                />
                <span class="pl-item-name ellipsis">{{ list.name }}</span>
                <span class="pl-item-count num">{{ list.count }}</span>
                <Icon v-if="list.listId === favorites.listId" name="check" :size="14" />
              </button>
              <p v-if="!favorites.playlists.length" class="pl-hint">正在读取账号歌单…</p>
            </div>
          </Transition>
        </div>
        <AppButton
          v-if="isFavorites && account.loggedIn"
          variant="secondary"
          size="sm"
          icon="plus"
          @click="createOpen = true"
        >
          新建歌单
        </AppButton>
        <AppButton
          v-if="isFavorites && account.loggedIn && shown.length"
          :variant="downloadArmed ? 'soft' : 'secondary'"
          size="sm"
          icon="download"
          :loading="batchBusy"
          :disabled="!shown.length"
          @click="downloadAll"
        >
          {{ batchText }}
        </AppButton>
        <AppButton
          v-if="isFavorites || preset === 'recent'"
          variant="primary"
          size="sm"
          icon="play"
          :disabled="!shown.length"
          @click="playAll"
        >
          播放全部
        </AppButton>
        <template v-if="manageableList && favorites.currentPlaylist">
          <AppButton variant="secondary" size="sm" icon="edit" @click="openRename">
            重命名
          </AppButton>
          <AppButton
            :variant="deleteArmed ? 'soft' : 'secondary'"
            size="sm"
            icon="trash"
            @click="askDelete"
          >
            {{ deleteArmed ? '确认删除' : '删除歌单' }}
          </AppButton>
        </template>
        <AppButton
          v-if="preset === 'recent'"
          variant="secondary"
          size="sm"
          icon="trash"
          :disabled="!shown.length"
          @click="clearRecent"
        >
          清空记录
        </AppButton>
        <TabBar
          v-if="showSort"
          :model-value="library.sort"
          :items="sortTabs"
          variant="pill"
          size="sm"
          @change="onSortChange"
        />
        <AppButton
          v-if="preset === 'all'"
          variant="primary"
          size="sm"
          icon="folder-open"
          :loading="library.scanning"
          :disabled="busy"
          @click="scan"
        >
          {{ library.scanning ? '扫描中…' : '扫描文件夹' }}
        </AppButton>
        <IconButton name="settings" :size="17" title="设置" @click="$router.push('/settings')" />
      </div>
      </template>
    </PageHeader>

    <div v-if="library.scanning" class="scan-bar">
      <div class="scan-fill" :style="{ width: `${progressPercent}%` }" />
      <span class="scan-text">{{ progressText }}</span>
    </div>

    <div class="lib-body">
      <StatusPanel
        v-if="isFavorites && !account.loggedIn"
        kind="empty"
        icon="user"
        title="登录后同步收藏"
        description="「我的收藏」读的是酷狗账号里的「我喜欢」，换电脑登录也在"
        action-label="去登录"
        @action="$router.push('/account')"
      />
      <StatusPanel
        v-else-if="isFavorites && favorites.loaded && !shown.length"
        kind="empty"
        icon="heart"
        :title="viewingOtherList ? '这个歌单还是空的' : '还没有收藏'"
        :description="
          viewingOtherList
            ? '在在线歌曲上右键「收藏到歌单…」，就能放进这个歌单'
            : '在任意在线歌曲上点红心，就会收藏到这个账号'
        "
      />
      <StatusPanel
        v-else-if="isFavorites && favorites.loading && !shown.length"
        kind="loading"
        compact
        :title="viewingOtherList ? '正在读取歌单…' : '正在同步「我喜欢」…'"
      />
      <StatusPanel
        v-else-if="preset === 'recent' && recentLoaded && !shown.length"
        kind="empty"
        icon="clock"
        title="还没有播放记录"
        description="播放超过 5 秒的歌会自动记在这里，本机和在线都记"
      />
      <StatusPanel
        v-else-if="preset === 'recent' && recentLoading && !shown.length"
        kind="loading"
        compact
        title="正在读取播放记录…"
      />
      <DownloadsList v-else-if="preset === 'downloads'" />
      <template v-else>
        <RecentList
          v-if="preset === 'recent'"
          :tracks="recent"
          :active-id="player.state.trackId"
          :playing="player.isPlaying"
          @play="playIndex"
        />
        <TrackList
          v-else
          :tracks="shown"
          :active-id="player.state.trackId"
          :playing="player.isPlaying"
          :playlist-id="manageableList ? favorites.currentPlaylist?.listId : undefined"
          @play="playIndex"
        />
        <LoadMore
          v-if="isFavorites"
          :has-more="favorites.hasMore"
          :loading="favorites.loading"
          @load="favorites.loadMore()"
        />
      </template>
    </div>

    <PromptDialog
      :open="renameOpen"
      title="重命名歌单"
      description="改名会同步到酷狗账号，其它设备登录也会看到"
      :initial="favorites.currentPlaylist?.name ?? ''"
      placeholder="输入新的歌单名"
      confirm-text="保存"
      :busy="renameBusy"
      @close="renameOpen = false"
      @submit="submitRename"
    />

    <PromptDialog
      :open="createOpen"
      title="新建歌单"
      description="歌单会创建在酷狗账号里，换电脑登录也还在"
      placeholder="输入歌单名"
      confirm-text="创建"
      :busy="createBusy"
      @close="createOpen = false"
      @submit="submitCreate"
    />
  </div>
</template>

<style scoped>
.library {
  display: flex;
  flex-direction: column;
  height: 100%;
  padding: 20px 32px 0;
}
.lib-head {
  flex: none;
}
.lib-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 8px;
  margin-left: auto;
}
.lib-actions > * {
  flex: none;
}
.pl-select {
  position: relative;
}
.pl-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  max-width: 190px;
  padding: 0 11px;
  border-radius: var(--radius-pill);
  background: var(--surface-2);
  border: 1px solid var(--border);
  color: var(--text-2);
  font-size: 12.5px;
  white-space: nowrap;
}
.pl-btn:hover {
  color: var(--text);
  border-color: var(--surface-3);
}
.pl-current {
  max-width: 118px;
}
.pl-menu {
  position: absolute;
  right: 0;
  top: calc(100% + 8px);
  z-index: 70;
  width: 250px;
  max-height: 360px;
  overflow-y: auto;
  padding: 5px;
  border-radius: var(--radius-md);
  background: var(--glass);
  backdrop-filter: blur(24px) saturate(160%);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
}
.pl-item {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 8px 10px;
  border-radius: var(--radius-xs);
  font-size: 12.5px;
  color: var(--text);
  text-align: left;
}
.pl-item:hover {
  background: var(--surface-hover);
}
.pl-item.is-active {
  color: var(--brand);
  font-weight: 600;
}
.pl-item-icon {
  color: var(--text-3);
  flex: none;
}
.pl-item-icon.is-fav {
  color: #ff4d6a;
}
.pl-item-name {
  flex: 1;
  min-width: 0;
}
.pl-item-count {
  font-size: 10.5px;
  color: var(--text-3);
  flex: none;
}
.pl-hint {
  padding: 14px 10px;
  font-size: 11.5px;
  color: var(--text-3);
  text-align: center;
}
.scan-bar {
  position: relative;
  height: 2px;
  margin: 0 0 8px;
  border-radius: 2px;
  background: var(--surface-3);
  overflow: hidden;
  flex: none;
}
.scan-fill {
  height: 100%;
  background: var(--brand);
  transition: width var(--dur) var(--ease);
}
.scan-text {
  position: absolute;
  right: 0;
  top: 6px;
  font-size: 10.5px;
  color: var(--text-3);
}
.lib-body {
  flex: 1;
  min-height: 0;
  padding: 0 0 12px;
  display: flex;
  flex-direction: column;
}
.lib-body :deep(.track-list) {
  flex: 1;
  min-height: 0;
  height: auto;
}
</style>

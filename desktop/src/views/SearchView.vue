<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { Album, Artist, Mv, PublicPlaylist, Track } from '@/api/types'
import { useAccountStore } from '@/stores/account'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import TrackList from '@/components/track/TrackList.vue'
import Icon from '@/components/base/Icon.vue'
import TabBar from '@/components/base/TabBar.vue'
import ArtistChip from '@/components/base/ArtistChip.vue'
import MediaCard from '@/components/base/MediaCard.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import { formatCount, formatDuration } from '@/utils'

const route = useRoute()
const router = useRouter()
const player = usePlayerStore()
const account = useAccountStore()
const ui = useUiStore()

type OnlineType = 'songs' | 'artists' | 'albums' | 'playlists' | 'mvs'

const typeTabs: { value: OnlineType; label: string }[] = [
  { value: 'songs', label: '歌曲' },
  { value: 'artists', label: '歌手' },
  { value: 'albums', label: '专辑' },
  { value: 'playlists', label: '歌单' },
  { value: 'mvs', label: 'MV' },
]

const HISTORY_KEY = 'audigo.search.history'
const onlineType = ref<OnlineType>('songs')
const keyword = ref(String(route.query.q ?? ''))
const activeQuery = ref('')
const tracks = ref<Track[]>([])
const artists = ref<Artist[]>([])
const albums = ref<Album[]>([])
const playlists = ref<PublicPlaylist[]>([])
const mvs = ref<Mv[]>([])
const searching = ref(false)
const history = ref<string[]>(loadHistory())
const hot = ref<string[]>([])
const suggestions = ref<string[]>([])
const suggestOpen = ref(false)
const hotLoading = ref(false)

let inputTimer = 0
let suggestTimer = 0
// 请求序号：网络慢时先发出的请求可能后返回，只有最新一次的结果能写入界面
let searchSeq = 0
let suggestSeq = 0

const hasQuery = computed(() => keyword.value.trim().length > 0)
const typeLabel = computed(
  () =>
    ({
      songs: '歌曲',
      artists: '歌手',
      albums: '专辑',
      playlists: '歌单',
      mvs: 'MV',
    })[onlineType.value],
)
const count = computed(() => {
  if (onlineType.value === 'songs') return tracks.value.length
  if (onlineType.value === 'artists') return artists.value.length
  if (onlineType.value === 'albums') return albums.value.length
  if (onlineType.value === 'playlists') return playlists.value.length
  return mvs.value.length
})

function loadHistory(): string[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY)
    return raw ? (JSON.parse(raw) as string[]).slice(0, 10) : []
  } catch {
    return []
  }
}

function remember(q: string) {
  const value = q.trim()
  if (!value) return
  history.value = [value, ...history.value.filter((h) => h !== value)].slice(0, 10)
  localStorage.setItem(HISTORY_KEY, JSON.stringify(history.value))
}

function clearHistory() {
  history.value = []
  localStorage.removeItem(HISTORY_KEY)
}

function resetResults() {
  tracks.value = []
  artists.value = []
  albums.value = []
  playlists.value = []
  mvs.value = []
}

async function runSearch(q: string, keepSuggest = false) {
  const query = q.trim()
  const seq = ++searchSeq
  activeQuery.value = query
  if (!keepSuggest) suggestOpen.value = false
  if (!query) {
    resetResults()
    searching.value = false
    return
  }
  searching.value = true
  try {
    let songs: Awaited<ReturnType<typeof api.kugouSearch>> | null = null
    let artistPage: Awaited<ReturnType<typeof api.kugouSearchArtists>> | null = null
    let albumPage: Awaited<ReturnType<typeof api.kugouSearchAlbums>> | null = null
    let playlistPage: Awaited<ReturnType<typeof api.kugouSearchPlaylists>> | null = null
    let mvPage: Awaited<ReturnType<typeof api.kugouSearchMvs>> | null = null
    if (onlineType.value === 'songs') {
      songs = await api.kugouSearch(query, 1, 50)
    } else if (onlineType.value === 'artists') {
      artistPage = await api.kugouSearchArtists(query, 1, 40)
    } else if (onlineType.value === 'albums') {
      albumPage = await api.kugouSearchAlbums(query, 1, 40)
    } else if (onlineType.value === 'playlists') {
      playlistPage = await api.kugouSearchPlaylists(query, 1, 40)
    } else {
      mvPage = await api.kugouSearchMvs(query, 1, 40)
    }
    // 请求已过期：本次结果（含失败提示）全部丢弃，避免旧词覆盖新词
    if (seq !== searchSeq) return
    resetResults()
    if (songs) tracks.value = songs.map(onlineToTrack)
    if (artistPage) artists.value = artistPage.items
    if (albumPage) albums.value = albumPage.items
    if (playlistPage) playlists.value = playlistPage.items
    if (mvPage) mvs.value = mvPage.items
    remember(query)
  } catch (e) {
    if (seq !== searchSeq) return
    resetResults()
    ui.toast(`搜索失败：${e}`, 'error')
  } finally {
    if (seq === searchSeq) searching.value = false
  }
}

function switchType(next: OnlineType) {
  if (onlineType.value === next) return
  onlineType.value = next
  resetResults()
  void runSearch(keyword.value)
}

function onInput() {
  window.clearTimeout(inputTimer)
  window.clearTimeout(suggestTimer)
  suggestSeq++
  suggestOpen.value = hasQuery.value
  if (keyword.value.trim()) {
    suggestTimer = window.setTimeout(async () => {
      const query = keyword.value.trim()
      const seq = ++suggestSeq
      try {
        const next = await api.kugouSearchSuggest(query)
        if (seq === suggestSeq) suggestions.value = next
      } catch {
        if (seq === suggestSeq) suggestions.value = []
      }
    }, 240)
  } else {
    suggestions.value = []
  }
  inputTimer = window.setTimeout(() => {
    void router.replace({ query: hasQuery.value ? { q: keyword.value.trim() } : {} })
    void runSearch(keyword.value, true)
  }, 420)
}

function submit(q?: string) {
  if (q !== undefined) keyword.value = q
  window.clearTimeout(inputTimer)
  window.clearTimeout(suggestTimer)
  suggestSeq++
  suggestOpen.value = false
  void router.replace({ query: hasQuery.value ? { q: keyword.value.trim() } : {} })
  void runSearch(keyword.value)
}

function pickHistory(q: string) {
  submit(q)
}

async function loadHot() {
  hotLoading.value = true
  try {
    hot.value = await api.kugouHotSearch()
  } catch {
    hot.value = []
  } finally {
    hotLoading.value = false
  }
}

async function playIndex(i: number) {
  try {
    await player.playAt(tracks.value, i)
  } catch (e) {
    ui.toast(String(e instanceof Error ? e.message : e), 'error')
  }
}

function openArtist(id: string) {
  if (id) router.push(`/artist/${id}`)
}

function openAlbum(id: string) {
  if (id) router.push(`/album/${id}`)
}

function openPlaylist(gid: string) {
  if (gid) router.push(`/playlist/${gid}`)
}

function openMv(mv: Mv) {
  router.push({
    path: `/mv/${mv.mvHash}`,
    query: { title: mv.name, artist: mv.artist, cover: mv.coverUrl, mvId: mv.mvId },
  })
}

function artistMeta(a: Artist): string {
  const parts = [a.fans ? `${formatCount(a.fans)} 粉丝` : '歌手']
  if (a.songCount) parts.push(`${a.songCount} 首`)
  return parts.join(' · ')
}

watch(
  () => route.query.q,
  (q) => {
    const next = String(q ?? '')
    if (next !== keyword.value) {
      keyword.value = next
      void runSearch(next)
    }
  },
)

onMounted(async () => {
  await account.refresh()
  void loadHot()
  void runSearch(keyword.value)
})
</script>

<template>
  <div class="search">
    <div class="search-hero">
      <div class="search-box">
        <Icon name="search" :size="22" class="sb-icon" />
        <input
          v-model="keyword"
          class="sb-input"
          type="text"
          placeholder="搜索歌曲、歌手、专辑、歌单、MV"
          spellcheck="false"
          autofocus
          @input="onInput"
          @focus="suggestOpen = hasQuery && suggestions.length > 0"
          @keydown.enter="submit()"
        />
        <button v-if="hasQuery" class="sb-clear" type="button" @click="keyword = ''; submit('')">
          <Icon name="x" :size="16" />
        </button>

        <div v-if="suggestOpen && suggestions.length" class="suggest">
          <button
            v-for="s in suggestions"
            :key="s"
            class="suggest-row"
            type="button"
            @mousedown.prevent="submit(s)"
          >
            <Icon name="search" :size="13" />
            <span class="ellipsis">{{ s }}</span>
          </button>
        </div>
      </div>

      <TabBar
        class="search-tabs"
        :model-value="onlineType"
        :items="typeTabs"
        variant="line"
        @change="switchType($event as OnlineType)"
      />

      <p class="search-hint">
        {{
          hasQuery
            ? searching
              ? '正在找…'
              : `找到 ${count} 个结果 · 在线曲库`
            : '在线曲库 · 搜歌、歌手、专辑、歌单和 MV'
        }}
      </p>

      <div v-if="!hasQuery && history.length" class="history">
        <span class="history-label">最近搜索</span>
        <button
          v-for="h in history"
          :key="h"
          class="history-chip"
          type="button"
          @click="pickHistory(h)"
        >
          {{ h }}
        </button>
        <button class="history-clear" type="button" @click="clearHistory">清空</button>
      </div>
    </div>

    <div class="search-body">
      <template v-if="!hasQuery">
        <div class="hot-section">
          <div class="hot-head">
            <span class="hot-title"><Icon name="chart" :size="15" /> 酷狗热搜</span>
            <span v-if="hotLoading" class="hot-loading">加载中…</span>
          </div>
          <div class="hot-grid">
            <button
              v-for="(w, i) in hot"
              :key="w"
              class="hot-card"
              type="button"
              @click="pickHistory(w)"
            >
              <span class="hot-rank" :class="{ 'is-top': i < 3 }">{{ i + 1 }}</span>
              <span class="ellipsis">{{ w }}</span>
            </button>
          </div>
        </div>
      </template>

      <template v-else>
        <TrackList
          v-if="onlineType === 'songs' && tracks.length"
          :tracks="tracks"
          :active-id="player.state.trackId"
          :playing="player.isPlaying"
          @play="playIndex"
        />

        <div v-else-if="onlineType === 'artists' && artists.length" class="card-grid artists">
          <ArtistChip
            v-for="a in artists"
            :key="a.authorId"
            :name="a.name"
            :avatar="a.avatarUrl"
            :meta="artistMeta(a)"
            size="lg"
            @open="openArtist(a.authorId)"
          />
        </div>

        <div v-else-if="onlineType === 'albums' && albums.length" class="card-grid">
          <MediaCard
            v-for="a in albums"
            :key="a.albumId"
            :title="a.name"
            :subtitle="a.artist + (a.publishDate ? ` · ${a.publishDate.slice(0, 4)}` : '')"
            :seed="a.name"
            :image="a.coverUrl"
            @open="openAlbum(a.albumId)"
          />
        </div>

        <div
          v-else-if="onlineType === 'playlists' && playlists.length"
          class="card-grid"
        >
          <MediaCard
            v-for="p in playlists"
            :key="p.globalCollectionId"
            :title="p.name"
            :subtitle="`${p.creator || '酷狗歌单'} · ${p.count} 首`"
            :seed="p.name"
            :image="p.coverUrl"
            :play-count="p.playCount"
            @open="openPlaylist(p.globalCollectionId)"
          />
        </div>

        <div v-else-if="onlineType === 'mvs' && mvs.length" class="card-grid">
          <MediaCard
            v-for="mv in mvs"
            :key="mv.mvHash"
            :title="mv.name"
            :subtitle="mv.artist"
            :seed="mv.name"
            :image="mv.coverUrl"
            video
            badge="MV"
            :right-badge="mv.durationSec ? formatDuration(mv.durationSec * 1000) : ''"
            @open="openMv(mv)"
          />
        </div>

        <StatusPanel
          v-else-if="!searching"
          kind="empty"
          icon="search"
          :title="`没有找到匹配的${typeLabel}`"
          description="换个关键词，或者切到别的类型看看"
        />

        <StatusPanel
          v-if="searching"
          kind="loading"
          compact
          :title="`正在搜索「${activeQuery}」…`"
        />
      </template>
    </div>
  </div>
</template>

<style scoped>
.search {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.search-hero {
  padding: 40px 32px 8px;
  flex: none;
}
.search-box {
  position: relative;
  display: flex;
  align-items: center;
  gap: 12px;
  width: min(620px, 100%);
  height: 52px;
  padding: 0 16px;
  border-radius: var(--radius-lg);
  background: var(--surface-2);
  border: 1px solid transparent;
  transition: border-color var(--dur) var(--ease);
}
.search-box:focus-within {
  border-color: var(--brand);
  background: var(--surface);
  box-shadow: 0 0 0 3px var(--brand-softer);
}
.sb-icon {
  color: var(--text-3);
}
.sb-input {
  flex: 1;
  font-size: 17px;
  letter-spacing: 0.3px;
}
.sb-input::placeholder {
  color: var(--text-3);
}
.sb-clear {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: var(--surface-3);
  color: var(--text-3);
}
.suggest {
  position: absolute;
  left: 0;
  right: 0;
  top: calc(100% + 6px);
  z-index: 30;
  padding: 6px;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.suggest-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border-radius: var(--radius-xs);
  font-size: 12.5px;
  color: var(--text-2);
  text-align: left;
}
.suggest-row:hover {
  background: var(--surface-hover);
  color: var(--text);
}
.search-tabs {
  margin-top: 12px;
}
.search-hint {
  margin-top: 10px;
  font-size: 12px;
  color: var(--text-3);
  padding-left: 4px;
}
.history {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 16px;
}
.history-label {
  font-size: 12px;
  color: var(--text-3);
  margin-right: 4px;
}
.history-chip {
  height: 26px;
  padding: 0 12px;
  border-radius: var(--radius-pill);
  background: var(--surface-2);
  font-size: 12px;
  color: var(--text-2);
}
.history-chip:hover {
  color: var(--brand);
  background: var(--brand-soft);
}
.history-clear {
  font-size: 11.5px;
  color: var(--text-3);
  text-decoration: underline;
}
.search-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 10px 24px 32px;
}
.hot-section {
  padding: 10px 8px;
}
.hot-head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;
}
.hot-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 600;
}
.hot-loading {
  font-size: 11.5px;
  color: var(--text-3);
}
.hot-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
  gap: 8px;
}
.hot-card {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 42px;
  padding: 0 12px;
  border-radius: var(--radius-md);
  background: var(--surface-2);
  font-size: 12.5px;
  color: var(--text-2);
  text-align: left;
  transition:
    background-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease);
}
.hot-card:hover {
  background: var(--brand-soft);
  color: var(--brand);
}
.hot-rank {
  width: 18px;
  flex: none;
  font-family: var(--font-num);
  font-size: 12px;
  color: var(--text-3);
  text-align: center;
}
.hot-rank.is-top {
  color: var(--brand);
  font-weight: 700;
}
.card-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 18px;
  padding: 8px;
}
.card-grid.artists {
  grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
}
</style>

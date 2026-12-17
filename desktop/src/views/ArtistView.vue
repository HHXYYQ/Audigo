<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { Album, Artist, Mv, Track } from '@/api/types'
import { useAccountStore } from '@/stores/account'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import AppButton from '@/components/base/AppButton.vue'
import BackLink from '@/components/base/BackLink.vue'
import DetailHero from '@/components/base/DetailHero.vue'
import LoadMore from '@/components/base/LoadMore.vue'
import MediaCard from '@/components/base/MediaCard.vue'
import PageView from '@/components/base/PageView.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import TabBar from '@/components/base/TabBar.vue'
import TrackList from '@/components/track/TrackList.vue'
import { formatCount } from '@/utils'

const route = useRoute()
const router = useRouter()
const player = usePlayerStore()
const ui = useUiStore()
const account = useAccountStore()

const PAGE = 50
const artist = ref<Artist | null>(null)
const tracks = ref<Track[]>([])
const albums = ref<Album[]>([])
const mvs = ref<Mv[]>([])
const total = ref(0)
const page = ref(1)
const sort = ref<'hot' | 'new'>('hot')
const tab = ref<'songs' | 'albums' | 'mvs'>('songs')
const loading = ref(false)
const loadingMore = ref(false)
const tabLoading = ref(false)
const albumPage = ref(1)
const albumHasMore = ref(false)
const mvPage = ref(1)
const mvHasMore = ref(false)
const failed = ref(false)
const followed = ref(false)
const followBusy = ref(false)
// 切换歌手/排序时旧请求可能晚返回，只有最新一次的响应能写入列表
let loadSeq = 0

const tabItems = [
  { value: 'songs', label: '热门歌曲' },
  { value: 'albums', label: '专辑' },
  { value: 'mvs', label: 'MV' },
]
const sortItems = [
  { value: 'hot', label: '最热' },
  { value: 'new', label: '最新' },
]

const authorId = computed(() => String(route.params.id ?? ''))
const hasMore = computed(() => total.value > tracks.value.length)
const fansText = computed(() =>
  artist.value?.fans ? `${formatCount(artist.value.fans)} 粉丝` : '',
)
const heroImage = computed(
  () => artist.value?.avatarUrl || tracks.value[0]?.coverUrl || null,
)
const heroSubtitle = computed(() => {
  const bits = [fansText.value]
  if (artist.value?.songCount) bits.push(`${artist.value.songCount} 首单曲`)
  if (artist.value?.albumCount) bits.push(`${artist.value.albumCount} 张专辑`)
  return bits.filter(Boolean).join(' · ')
})

async function load(id: string) {
  const seq = ++loadSeq
  loading.value = true
  failed.value = false
  artist.value = null
  tracks.value = []
  albums.value = []
  mvs.value = []
  albumPage.value = 1
  albumHasMore.value = false
  mvPage.value = 1
  mvHasMore.value = false
  tab.value = 'songs'
  page.value = 1
  try {
    const [detail, songs] = await Promise.all([
      api.kugouArtist(id),
      api.kugouArtistSongs(id, 1, PAGE, sort.value),
    ])
    if (seq !== loadSeq) return
    artist.value = detail
    tracks.value = songs.songs.map(onlineToTrack)
    total.value = Math.max(songs.total, tracks.value.length)
    if (account.loggedIn) {
      api
        .kugouArtistFollowed(id)
        .then((value) => {
          if (seq === loadSeq) followed.value = value
        })
        .catch(() => {
          if (seq === loadSeq) followed.value = false
        })
    } else {
      followed.value = false
    }
  } catch {
    if (seq === loadSeq) failed.value = true
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function loadAlbums(reset = false) {
  const seq = loadSeq
  if (reset) {
    albumPage.value = 1
    albums.value = []
  }
  tabLoading.value = true
  try {
    const res = await api.kugouArtistAlbums(authorId.value, albumPage.value, 30, 'new')
    if (seq !== loadSeq) return
    albums.value = reset ? res.items : albums.value.concat(res.items)
    albumHasMore.value = res.items.length >= 30
  } catch {
    if (seq === loadSeq) ui.toast('专辑没加载出来', 'error')
  } finally {
    if (seq === loadSeq) tabLoading.value = false
  }
}

async function loadMvs(reset = false) {
  const seq = loadSeq
  if (reset) {
    mvPage.value = 1
    mvs.value = []
  }
  tabLoading.value = true
  try {
    const res = await api.kugouArtistMvs(authorId.value, mvPage.value, 30)
    if (seq !== loadSeq) return
    mvs.value = reset ? res.items : mvs.value.concat(res.items)
    mvHasMore.value = res.items.length >= 30
  } catch {
    if (seq === loadSeq) ui.toast('MV 没加载出来', 'error')
  } finally {
    if (seq === loadSeq) tabLoading.value = false
  }
}

async function changeTab(next: 'songs' | 'albums' | 'mvs') {
  if (tab.value === next) return
  tab.value = next
  if (next === 'albums' && !albums.value.length) await loadAlbums(true)
  if (next === 'mvs' && !mvs.value.length) await loadMvs(true)
}

function onTabChange(value: string) {
  if (value === 'songs' || value === 'albums' || value === 'mvs') {
    void changeTab(value)
  }
}

async function loadMoreAlbums() {
  if (tabLoading.value) return
  albumPage.value += 1
  await loadAlbums()
}

async function loadMoreMvs() {
  if (tabLoading.value) return
  mvPage.value += 1
  await loadMvs()
}

async function toggleFollow() {
  if (!account.loggedIn) {
    ui.openLoginDialog()
    return
  }
  if (followBusy.value) return
  followBusy.value = true
  try {
    followed.value = await api.kugouSetArtistFollow(authorId.value, !followed.value)
    ui.toast(followed.value ? '已关注歌手' : '已取消关注', 'success')
  } catch (e) {
    ui.toast(`关注失败：${e}`, 'error')
  } finally {
    followBusy.value = false
  }
}

function openAlbum(albumId: string) {
  if (albumId) router.push(`/album/${albumId}`)
}

function openMv(mv: Mv) {
  if (!mv.mvHash) return
  router.push({
    path: `/mv/${mv.mvHash}`,
    query: {
      mvId: mv.mvId,
      title: mv.name,
      artist: mv.artist || artist.value?.name || '',
      cover: mv.coverUrl || '',
    },
  })
}

async function changeSort(next: 'hot' | 'new') {
  if (sort.value === next) return
  sort.value = next
  await load(authorId.value)
}

function onSortChange(value: string) {
  if (value === 'hot' || value === 'new') void changeSort(value)
}

async function loadMore() {
  if (loadingMore.value || !hasMore.value) return
  const seq = loadSeq
  loadingMore.value = true
  try {
    const next = page.value + 1
    const res = await api.kugouArtistSongs(authorId.value, next, PAGE, sort.value)
    if (seq !== loadSeq) return
    if (!res.songs.length) {
      total.value = tracks.value.length
      return
    }
    page.value = next
    tracks.value = tracks.value.concat(res.songs.map(onlineToTrack))
    if (res.total) total.value = res.total
  } catch {
    if (seq === loadSeq) ui.toast('加载更多失败', 'error')
  } finally {
    if (seq === loadSeq) loadingMore.value = false
  }
}

function playAll() {
  if (tracks.value.length) void player.playAt(tracks.value, 0)
}

function playAt(i: number) {
  void player.playAt(tracks.value, i)
}

onMounted(() => void load(authorId.value))
watch(authorId, (id) => id && void load(id))
</script>

<template>
  <PageView>
    <BackLink />

    <DetailHero
      kind="歌手"
      :title="artist?.name ?? ''"
      :subtitle="heroSubtitle"
      :description="artist?.intro || ''"
      :image="heroImage"
      :seed="artist?.name ?? authorId"
      :loading="loading"
      round
    >
      <AppButton
        variant="primary"
        icon="play"
        :disabled="!tracks.length"
        @click="playAll"
      >
        播放热门
      </AppButton>
      <AppButton
        variant="hero"
        :active="followed"
        :icon="followed ? 'check' : 'plus'"
        :disabled="followBusy"
        @click="toggleFollow"
      >
        {{ followed ? '已关注' : '关注' }}
      </AppButton>
      <TabBar
        v-if="tab === 'songs'"
        :model-value="sort"
        :items="sortItems"
        variant="pill"
        size="sm"
        @change="onSortChange"
      />
      <span class="count">
        {{ tab === 'songs' ? `共 ${total || tracks.length} 首` : tab === 'albums' ? `共 ${artist?.albumCount || albums.length} 张专辑` : `共 ${mvs.length} 个 MV` }}
      </span>
    </DetailHero>

    <div class="tabs-wrap">
      <TabBar
        :model-value="tab"
        :items="tabItems"
        variant="line"
        @change="onTabChange"
      />
    </div>

    <StatusPanel
      v-if="failed"
      kind="error"
      title="歌手页没加载出来"
      description="检查一下网络后重试。"
      action-label="重新加载"
      @action="load(authorId)"
    />
    <StatusPanel
      v-else-if="loading"
      kind="loading"
      title="正在取歌手歌曲…"
    />
    <template v-else-if="tab === 'songs'">
      <TrackList
        :tracks="tracks"
        :rows="tracks.length"
        :active-id="player.state.trackId"
        :playing="player.isPlaying"
        @play="playAt"
      />
      <LoadMore
        :has-more="hasMore"
        :loading="loadingMore"
        label="加载更多歌曲"
        @load="loadMore"
      />
    </template>

    <template v-else-if="tab === 'albums'">
      <StatusPanel
        v-if="tabLoading && !albums.length"
        kind="loading"
        title="正在加载专辑…"
        compact
      />
      <StatusPanel
        v-else-if="!albums.length"
        kind="empty"
        title="这位歌手暂时没有专辑数据"
      />
      <template v-else>
        <div class="media-grid">
          <MediaCard
            v-for="item in albums"
            :key="item.albumId"
            :title="item.name"
            :subtitle="item.publishDate || '专辑'"
            :image="item.coverUrl || null"
            :seed="item.name"
            @open="openAlbum(item.albumId)"
          />
        </div>
        <LoadMore
          :has-more="albumHasMore"
          :loading="tabLoading"
          label="加载更多专辑"
          @load="loadMoreAlbums"
        />
      </template>
    </template>

    <template v-else>
      <StatusPanel
        v-if="tabLoading && !mvs.length"
        kind="loading"
        title="正在加载 MV…"
        compact
      />
      <StatusPanel
        v-else-if="!mvs.length"
        kind="empty"
        title="这位歌手暂时没有 MV 数据"
      />
      <template v-else>
        <div class="media-grid">
          <MediaCard
            v-for="item in mvs"
            :key="item.mvHash"
            :title="item.name"
            :subtitle="item.artist || artist?.name"
            :image="item.coverUrl || null"
            :seed="item.name"
            badge="MV"
            video
            @open="openMv(item)"
          />
        </div>
        <LoadMore
          :has-more="mvHasMore"
          :loading="tabLoading"
          label="加载更多 MV"
          @load="loadMoreMvs"
        />
      </template>
    </template>
  </PageView>
</template>

<style scoped>
.count {
  font-size: 12px;
  color: rgba(255, 255, 255, 0.55);
}
.tabs-wrap {
  margin: 18px 0 14px;
}
.media-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(142px, 1fr));
  gap: 18px;
  padding-bottom: 10px;
}
</style>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { Album, Track } from '@/api/types'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import AppButton from '@/components/base/AppButton.vue'
import BackLink from '@/components/base/BackLink.vue'
import DetailHero from '@/components/base/DetailHero.vue'
import LoadMore from '@/components/base/LoadMore.vue'
import PageView from '@/components/base/PageView.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import TrackList from '@/components/track/TrackList.vue'

const route = useRoute()
const player = usePlayerStore()
const ui = useUiStore()

const PAGE = 50
const album = ref<Album | null>(null)
const tracks = ref<Track[]>([])
const total = ref(0)
const page = ref(1)
const loading = ref(false)
const loadingMore = ref(false)
const failed = ref(false)
// 切换专辑时旧请求可能晚返回，只有最新一次的响应能写入列表
let loadSeq = 0

const albumId = computed(() => String(route.params.id ?? ''))
const hasMore = computed(() => total.value > tracks.value.length)
const heroImage = computed(() => album.value?.coverUrl || tracks.value[0]?.coverUrl || null)
const heroSubtitle = computed(() => {
  const bits = [album.value?.artist || '未知歌手']
  if (album.value?.publishDate) bits.push(album.value.publishDate.slice(0, 10))
  if (total.value) bits.push(`${total.value} 首`)
  return bits.filter(Boolean).join(' · ')
})

async function load(id: string) {
  const seq = ++loadSeq
  loading.value = true
  failed.value = false
  album.value = null
  tracks.value = []
  page.value = 1
  try {
    const [detail, songs] = await Promise.all([
      api.kugouAlbum(id),
      api.kugouAlbumSongs(id, 1, PAGE),
    ])
    if (seq !== loadSeq) return
    album.value = detail
    tracks.value = songs.songs.map(onlineToTrack)
    total.value = Math.max(songs.total, tracks.value.length)
  } catch {
    if (seq === loadSeq) failed.value = true
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function loadMore() {
  if (loadingMore.value || !hasMore.value) return
  const seq = loadSeq
  const id = albumId.value
  loadingMore.value = true
  try {
    const next = page.value + 1
    const res = await api.kugouAlbumSongs(id, next, PAGE)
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

onMounted(() => void load(albumId.value))
watch(albumId, (id) => id && void load(id))
</script>

<template>
  <PageView>
    <BackLink />

    <DetailHero
      kind="专辑"
      :title="album?.name ?? ''"
      :subtitle="heroSubtitle"
      :description="album?.intro || ''"
      :image="heroImage"
      :seed="album?.name ?? albumId"
      :loading="loading"
    >
      <AppButton
        variant="primary"
        icon="play"
        :disabled="!tracks.length"
        @click="playAll"
      >
        播放全部
      </AppButton>
      <span class="count">共 {{ total || tracks.length }} 首</span>
    </DetailHero>

    <StatusPanel
      v-if="failed"
      kind="error"
      title="专辑没加载出来"
      description="检查一下网络后重试。"
      action-label="重新加载"
      @action="load(albumId)"
    />
    <StatusPanel v-else-if="loading" kind="loading" title="正在取专辑…" />
    <template v-else>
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
  </PageView>
</template>

<style scoped>
.count {
  font-size: 12px;
  color: rgba(255, 255, 255, 0.55);
}
</style>

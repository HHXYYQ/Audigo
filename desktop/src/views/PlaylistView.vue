<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { PublicPlaylist, Track } from '@/api/types'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import AppButton from '@/components/base/AppButton.vue'
import BackLink from '@/components/base/BackLink.vue'
import DetailHero from '@/components/base/DetailHero.vue'
import LoadMore from '@/components/base/LoadMore.vue'
import MediaCard from '@/components/base/MediaCard.vue'
import PageView from '@/components/base/PageView.vue'
import SectionHeader from '@/components/base/SectionHeader.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import TrackList from '@/components/track/TrackList.vue'
import { formatCount } from '@/utils'

const route = useRoute()
const router = useRouter()
const player = usePlayerStore()
const ui = useUiStore()

const PAGE = 100
const playlist = ref<PublicPlaylist | null>(null)
const tracks = ref<Track[]>([])
const similar = ref<PublicPlaylist[]>([])
const total = ref(0)
const page = ref(1)
const loading = ref(false)
const loadingMore = ref(false)
const failed = ref(false)
// 切换歌单时旧请求可能晚返回，只有最新一次的响应能写入列表
let loadSeq = 0

const gid = computed(() => String(route.params.gid ?? ''))
const hasMore = computed(() => total.value > tracks.value.length)
const playText = computed(() =>
  playlist.value?.playCount ? `${formatCount(playlist.value.playCount)} 次播放` : '',
)
const heroImage = computed(() => playlist.value?.coverUrl || tracks.value[0]?.coverUrl || null)
const heroSubtitle = computed(() => {
  const bits = [playlist.value?.creator || '酷狗用户', playText.value]
  if (playlist.value?.count) bits.push(`${playlist.value.count} 首`)
  return bits.filter(Boolean).join(' · ')
})

async function load(id: string) {
  const seq = ++loadSeq
  loading.value = true
  failed.value = false
  playlist.value = null
  tracks.value = []
  similar.value = []
  page.value = 1
  try {
    const [detail, songs] = await Promise.all([
      api.kugouPublicPlaylist(id),
      api.kugouPublicPlaylistSongs(id, 1, PAGE),
    ])
    if (seq !== loadSeq) return
    playlist.value = detail
    tracks.value = songs.songs.map(onlineToTrack)
    total.value = Math.max(songs.total, tracks.value.length)
    api
      .kugouSimilarPlaylists(id)
      .then((res) => {
        if (seq !== loadSeq) return
        similar.value = res.items.filter((x) => x.globalCollectionId !== id).slice(0, 8)
      })
      .catch(() => {
        if (seq === loadSeq) similar.value = []
      })
  } catch {
    if (seq === loadSeq) failed.value = true
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function loadMore() {
  if (loadingMore.value || !hasMore.value) return
  const seq = loadSeq
  const id = gid.value
  loadingMore.value = true
  try {
    const next = page.value + 1
    const res = await api.kugouPublicPlaylistSongs(id, next, PAGE)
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

function openPlaylist(id: string) {
  if (id) router.push(`/playlist/${id}`)
}

onMounted(() => void load(gid.value))
watch(gid, (id) => id && void load(id))
</script>

<template>
  <PageView>
    <BackLink />

    <DetailHero
      kind="歌单"
      :title="playlist?.name ?? ''"
      :subtitle="heroSubtitle"
      :description="playlist?.intro || ''"
      :image="heroImage"
      :seed="playlist?.name ?? gid"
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
      title="歌单没加载出来"
      description="可能已被删除或设为私密。"
      action-label="重试"
      @action="load(gid)"
    />
    <StatusPanel v-else-if="loading" kind="loading" title="正在取歌单…" />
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

    <template v-if="similar.length">
      <SectionHeader title="相似歌单" subtitle="根据当前歌单推荐" />
      <div class="similar-grid">
        <MediaCard
          v-for="item in similar"
          :key="item.globalCollectionId"
          :title="item.name"
          :subtitle="item.creator || '酷狗歌单'"
          :image="item.coverUrl || null"
          :seed="item.name"
          @open="openPlaylist(item.globalCollectionId)"
        />
      </div>
    </template>
  </PageView>
</template>

<style scoped>
.count {
  font-size: 12px;
  color: rgba(255, 255, 255, 0.55);
}
.similar-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(138px, 1fr));
  gap: 16px;
  padding-bottom: 24px;
}
</style>

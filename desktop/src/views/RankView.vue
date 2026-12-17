<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import { mergeRanks, rankName } from '@/api/ranks'
import type { Rank, Track } from '@/api/types'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import AppButton from '@/components/base/AppButton.vue'
import BackLink from '@/components/base/BackLink.vue'
import DetailHero from '@/components/base/DetailHero.vue'
import LoadMore from '@/components/base/LoadMore.vue'
import PageView from '@/components/base/PageView.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import TrackList from '@/components/track/TrackList.vue'
import { formatCount } from '@/utils'

const route = useRoute()
const player = usePlayerStore()
const ui = useUiStore()

const PAGE_SIZE = 100

const rank = ref<Rank | null>(null)
const tracks = ref<Track[]>([])
const page = ref(1)
const total = ref(0)
const loading = ref(false)
const loadingMore = ref(false)
const failed = ref(false)
// 切换榜单时旧请求可能晚返回，只有最新一次的响应能写入列表
let loadSeq = 0

const rankId = computed(() => Number(route.params.id))
const hasMore = computed(() => tracks.value.length < total.value)
const subtitle = computed(() => {
  const r = rank.value
  if (!r) return ''
  const bits = [r.update, r.playTimes ? `${formatCount(r.playTimes)} 次播放` : '']
  return bits.filter(Boolean).join(' · ')
})

async function load(id: number) {
  const seq = ++loadSeq
  loading.value = true
  failed.value = false
  page.value = 1
  tracks.value = []
  total.value = 0
  rank.value = null
  try {
    const [list, pageData] = await Promise.all([
      api.kugouRanks(),
      api.kugouRankSongs(id, 1, PAGE_SIZE),
    ])
    if (seq !== loadSeq) return
    rank.value = mergeRanks(list).find((r) => r.rankId === id) ?? null
    tracks.value = pageData.songs.map(onlineToTrack)
    total.value = pageData.total
  } catch {
    if (seq === loadSeq) failed.value = true
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function loadMore() {
  if (loadingMore.value || !hasMore.value) return
  const seq = loadSeq
  const id = rankId.value
  loadingMore.value = true
  try {
    const next = page.value + 1
    const res = await api.kugouRankSongs(id, next, PAGE_SIZE)
    if (seq !== loadSeq) return
    if (!res.songs.length) {
      total.value = tracks.value.length
      return
    }
    page.value = next
    tracks.value = tracks.value.concat(res.songs.map(onlineToTrack))
    if (res.total) total.value = res.total
  } catch {
    if (seq === loadSeq) ui.toast('加载更多失败，稍后再试', 'error')
  } finally {
    if (seq === loadSeq) loadingMore.value = false
  }
}

function playAt(index: number) {
  void player.playAt(tracks.value, index)
}

function playAll() {
  if (!tracks.value.length) return
  void player.playAt(tracks.value, 0)
}

onMounted(() => {
  void load(rankId.value)
})

watch(rankId, (id) => {
  if (id) void load(id)
})
</script>

<template>
  <PageView>
    <BackLink />

    <DetailHero
      kind="榜单"
      :title="rank?.name ?? rankName(rankId)"
      :subtitle="subtitle || (loading ? '加载中…' : '实时更新')"
      :description="rank?.intro || ''"
      :image="rank?.coverUrl || null"
      :seed="rank?.name ?? `rank-${rankId}`"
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
      <span class="rank-count">共 {{ total || tracks.length }} 首</span>
    </DetailHero>

    <StatusPanel
      v-if="failed"
      kind="error"
      title="榜单没加载出来"
      description="检查一下网络后重试。"
      action-label="重新加载"
      @action="load(rankId)"
    />
    <StatusPanel v-else-if="loading" kind="loading" title="正在取榜单…" />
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
.rank-count {
  font-size: 12px;
  color: rgba(255, 255, 255, 0.55);
}
</style>

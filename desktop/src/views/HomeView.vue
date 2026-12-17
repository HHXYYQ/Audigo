<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import { mergeRanks } from '@/api/ranks'
import type { Album, HistoryTrack, OnlineSong, Rank, Track } from '@/api/types'
import { useLibraryStore } from '@/stores/library'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import CoverImage from '@/components/base/CoverImage.vue'
import AppButton from '@/components/base/AppButton.vue'
import MediaCard from '@/components/base/MediaCard.vue'
import SectionHeader from '@/components/base/SectionHeader.vue'
import TrackRow from '@/components/track/TrackRow.vue'
import Icon from '@/components/base/Icon.vue'
import { formatCount, formatRelative } from '@/utils'

const library = useLibraryStore()
const player = usePlayerStore()
const ui = useUiStore()
const router = useRouter()

/** 飙升榜：每日推荐拿不到时的兜底 */
const DAILY_RANK = 6666
const DAILY_SIZE = 30

const ranks = ref<Rank[]>([])
const picks = ref<Track[]>([])
const loadingRank = ref(true)
const rankError = ref(false)
const history = ref<HistoryTrack[]>([])
const newSongs = ref<OnlineSong[]>([])
const newAlbums = ref<Album[]>([])
const fmBusy = ref(false)
const aiBusy = ref(false)
const freshLoading = ref(true)

const recent = computed(() => library.tracks.slice(0, 6))
const top = computed(() => library.tracks.slice(0, 8))
const isEmpty = computed(() => !library.loading && library.total === 0)
const rankCards = computed(() => ranks.value.slice(0, 12))

const heroTitle = computed(() => {
  if (picks.value.length) return '今天为你\n挑了这些歌'
  if (isEmpty.value) return '先把本地音乐\n倒进来'
  return `按你的口味，\n挑了 ${Math.min(library.total, 30)} 首`
})

const heroDesc = computed(() => {
  if (picks.value.length) {
    return `每日推荐 · ${picks.value.length} 首 · 登录酷狗账号后每天更新`
  }
  if (isEmpty.value) {
    return '支持 MP3 / FLAC / M4A / WAV / OGG，扫描后自动读标签和同名歌词'
  }
  return '根据最近播放生成，也可以去榜单里找点新的'
})

/** 三张堆叠卡：优先用今日推荐的真实封面，同专辑的只取一张 */
const stackCovers = computed(() => {
  const picked: { seed: string; src: string | null; alt: string }[] = []
  const seen = new Set<string>()
  for (const t of picks.value) {
    const key = t.coverUrl || t.title
    if (seen.has(key)) continue
    seen.add(key)
    picked.push({ seed: t.title, src: t.coverUrl || null, alt: t.title })
    if (picked.length === 3) break
  }
  while (picked.length < 3) {
    picked.push({ seed: `daily-${picked.length + 1}`, src: null, alt: '' })
  }
  return picked
})

async function loadDiscovery() {
  loadingRank.value = true
  rankError.value = false
  const [daily, rankList, freshSongs, freshAlbums] = await Promise.allSettled([
    api.kugouDaily(),
    api.kugouRanks(),
    api.kugouNewSongs(0, 1, 12),
    api.kugouNewAlbums(1, 12),
  ])

  if (daily.status === 'fulfilled' && daily.value.length) {
    picks.value = daily.value.map(onlineToTrack)
  } else {
    // 没登录或每日推荐挂了，用飙升榜兜底，首页不至于空着
    try {
      const page = await api.kugouRankSongs(DAILY_RANK, 1, DAILY_SIZE)
      picks.value = page.songs.map(onlineToTrack)
    } catch {
      rankError.value = true
    }
  }

  if (rankList.status === 'fulfilled') {
    ranks.value = mergeRanks(rankList.value)
    void fillRankCovers()
  } else {
    rankError.value = true
  }

  if (freshSongs.status === 'fulfilled') newSongs.value = freshSongs.value.songs
  if (freshAlbums.status === 'fulfilled') newAlbums.value = freshAlbums.value.items
  freshLoading.value = false
  loadingRank.value = false
}

/**
 * TOP500 / 飙升 / 新歌 / 内地这四个榜不在 v3 列表里，没有官方封面；
 * 用榜内第一首的专辑封面补位，比渐变占位好看得多。
 */
async function fillRankCovers() {
  const used = new Set(ranks.value.map((r) => r.coverUrl).filter(Boolean))
  const missing = ranks.value.filter((r) => !r.coverUrl)
  for (const r of missing) {
    try {
      const page = await api.kugouRankSongs(r.rankId, 1, 10)
      const cover =
        page.songs.map((s) => s.coverUrl).find((c) => c && !used.has(c)) ??
        page.songs[0]?.coverUrl
      if (!cover) continue
      used.add(cover)
      r.coverUrl = cover
    } catch {
      // 拿不到就继续用渐变占位
    }
  }
}

function playDaily() {
  if (picks.value.length) {
    void player.playAt(picks.value, 0)
    return
  }
  if (!library.tracks.length) {
    ui.toast('本地音乐还是空的，先扫描一个文件夹', 'info')
    return
  }
  void player.playAt(library.tracks, 0)
}

function playIndex(i: number) {
  void player.playAt(library.tracks, i)
}

function playHistory(i: number) {
  void player.playAt(history.value, i)
}

function openRank(rankId: number) {
  router.push(`/rank/${rankId}`)
}

function primaryAction() {
  if (picks.value.length || !isEmpty.value) {
    playDaily()
    return
  }
  router.push('/library/all')
}

async function playFm() {
  if (fmBusy.value) return
  fmBusy.value = true
  try {
    const songs = await api.kugouFm()
    if (!songs.length) {
      ui.toast('私人 FM 暂时没有返回歌曲', 'info')
      return
    }
    await player.startFm(songs.map(onlineToTrack))
    ui.toast('私人 FM 已开始，播完会自动续', 'success')
  } catch (e) {
    ui.toast(`私人 FM 启动失败：${e}`, 'error')
  } finally {
    fmBusy.value = false
  }
}

async function playAi() {
  if (aiBusy.value) return
  aiBusy.value = true
  try {
    const songs = await api.kugouAiRecommend()
    if (!songs.length) {
      ui.toast('AI 推荐暂时没有返回歌曲', 'info')
      return
    }
    await player.playAt(songs.map(onlineToTrack), 0)
  } catch (e) {
    ui.toast(`AI 推荐加载失败：${e}`, 'error')
  } finally {
    aiBusy.value = false
  }
}

function playNewSong(i: number) {
  void player.playAt(newSongs.value.map(onlineToTrack), i)
}

function openAlbum(id: string) {
  if (id) router.push(`/album/${id}`)
}

onMounted(() => {
  if (!library.tracks.length) void library.loadAll()
  void loadDiscovery()
  void api
    .recentTracks(5)
    .then((list) => {
      history.value = list
    })
    .catch(() => {
      /* 历史读不到就不显示继续听 */
    })
})
</script>

<template>
  <div class="home">
    <section class="hero">
      <div class="hero-glow" />
      <div class="hero-content">
        <h1 class="hero-title">{{ heroTitle }}</h1>
        <p class="hero-desc">{{ heroDesc }}</p>
        <div class="hero-actions">
          <AppButton
            variant="primary"
            size="lg"
            :icon="picks.length || !isEmpty ? 'play' : 'folder-open'"
            @click="primaryAction"
          >
            {{ picks.length ? '播放今日推荐' : isEmpty ? '去扫描音乐' : '立即播放' }}
          </AppButton>
          <AppButton
            v-if="picks.length"
            variant="hero"
            size="lg"
            @click="openRank(DAILY_RANK)"
          >
            查看飙升榜
          </AppButton>
          <AppButton
            v-else
            variant="hero"
            size="lg"
            @click="router.push('/library/all')"
          >
            浏览曲库
          </AppButton>
        </div>
      </div>
      <div class="hero-stack">
        <div class="stack-card c1">
          <CoverImage :seed="stackCovers[0].seed" :src="stackCovers[0].src" rounded="lg" />
        </div>
        <div class="stack-card c2">
          <CoverImage :seed="stackCovers[1].seed" :src="stackCovers[1].src" rounded="lg" />
        </div>
        <div class="stack-card c3">
          <CoverImage :seed="stackCovers[2].seed" :src="stackCovers[2].src" rounded="lg" />
        </div>
      </div>
    </section>

    <div class="mode-cards">
      <button class="mode-card is-daily" type="button" @click="router.push('/daily')">
        <span class="mode-icon"><Icon name="music" :size="20" /></span>
        <span class="mode-text">
          <span class="mode-title">每日推荐</span>
          <span class="mode-desc">歌单形态 · 每天更新</span>
        </span>
        <span class="mode-go"><Icon name="chevron-right" :size="15" /></span>
      </button>
      <button class="mode-card is-fm" type="button" :disabled="fmBusy" @click="playFm">
        <span class="mode-icon"><Icon name="headphones" :size="20" /></span>
        <span class="mode-text">
          <span class="mode-title">{{ fmBusy ? '正在打开…' : '私人 FM' }}</span>
          <span class="mode-desc">不用选歌 · 一直播下去</span>
        </span>
        <span class="mode-go"><Icon name="play" :size="15" /></span>
      </button>
      <button class="mode-card is-ai" type="button" :disabled="aiBusy" @click="playAi">
        <span class="mode-icon"><Icon name="sparkles" :size="20" /></span>
        <span class="mode-text">
          <span class="mode-title">{{ aiBusy ? '正在算…' : 'AI 推荐' }}</span>
          <span class="mode-desc">换一批 · 算法猜你想听</span>
        </span>
        <span class="mode-go"><Icon name="play" :size="15" /></span>
      </button>
      <button class="mode-card is-playlist" type="button" @click="router.push('/discover')">
        <span class="mode-icon"><Icon name="list" :size="20" /></span>
        <span class="mode-text">
          <span class="mode-title">歌单广场</span>
          <span class="mode-desc">分类 · 场景 · 编辑精选</span>
        </span>
        <span class="mode-go"><Icon name="chevron-right" :size="15" /></span>
      </button>
    </div>

    <template v-if="newSongs.length">
      <SectionHeader title="新歌速递" subtitle="酷狗概念版 · 每天上新" />
      <div class="fresh-grid">
        <MediaCard
          v-for="(song, i) in newSongs"
          :key="song.hash || song.id"
          :title="song.title"
          :subtitle="song.artist"
          :seed="song.title"
          :image="song.coverUrl"
          playable
          @open="playNewSong(i)"
          @play="playNewSong(i)"
        />
      </div>
    </template>

    <template v-if="newAlbums.length">
      <SectionHeader title="新碟上架" subtitle="新专辑 · 点开看完整曲目" />
      <div class="fresh-grid">
        <MediaCard
          v-for="album in newAlbums"
          :key="album.albumId"
          :title="album.name"
          :subtitle="album.artist"
          :seed="album.name"
          :image="album.coverUrl"
          :right-badge="album.publishDate.slice(5, 10)"
          @open="openAlbum(album.albumId)"
        />
      </div>
    </template>

    <div v-if="freshLoading && !newSongs.length && !newAlbums.length" class="fresh-loading">
      正在取今天的推荐和新碟…
    </div>

    <template v-if="history.length">
      <SectionHeader
        title="继续听"
        subtitle="最近播放 · 从上次停下的地方接着来"
        more="全部记录"
        @more="router.push('/library/recent')"
      />
      <div class="home-list">
        <TrackRow
          v-for="(track, i) in history"
          :key="track.id"
          :track="track"
          :index="i"
          :active="track.id === player.state.trackId"
          :playing="player.isPlaying"
          :show-album="true"
          @play="playHistory"
        />
      </div>
    </template>

    <template v-if="rankCards.length">
      <SectionHeader
        title="热门榜单"
        :subtitle="`酷狗概念版 · ${ranks.length} 个榜单实时更新`"
      />
      <div class="rank-grid">
        <MediaCard
          v-for="rank in rankCards"
          :key="rank.rankId"
          :title="rank.name"
          :subtitle="rank.update || '实时更新'"
          :seed="rank.name"
          :image="rank.coverUrl"
          :badge="rank.playTimes ? formatCount(rank.playTimes) : ''"
          badge-icon="chart"
          @open="openRank(rank.rankId)"
        />
      </div>
    </template>

    <div v-else-if="rankError && !loadingRank" class="rank-error">
      <span>榜单没加载出来，检查一下网络</span>
      <AppButton variant="secondary" size="sm" @click="loadDiscovery">重试</AppButton>
    </div>

    <SectionHeader
      title="最近添加"
      :subtitle="`共 ${library.total} 首`"
      more="全部"
      @more="router.push('/library/all')"
    />

    <div v-if="isEmpty" class="empty-card">
      <div class="empty-orb"><Icon name="library" :size="26" /></div>
      <div class="empty-text">
        <p class="empty-title">本地音乐还是空的</p>
        <p class="empty-desc">到「本地音乐」里添加一个文件夹，扫描完就能在这里看到封面墙</p>
      </div>
      <AppButton variant="primary" @click="router.push('/library/all')">
        去添加
      </AppButton>
    </div>

    <div v-else class="card-grid">
      <MediaCard
        v-for="(track, i) in recent"
        :key="track.id"
        :title="track.title"
        :subtitle="`${track.artist} · ${formatRelative(track.addedAt)}`"
        :seed="track.title"
        :image="track.coverUrl"
        playable
        @open="playIndex(i)"
        @play="playIndex(i)"
      />
    </div>

    <template v-if="!isEmpty">
      <SectionHeader title="为你精选" subtitle="从曲库随机抽取" />
      <div class="home-list">
        <TrackRow
          v-for="(track, i) in top"
          :key="track.id"
          :track="track"
          :index="i"
          :active="track.id === player.state.trackId"
          :playing="player.isPlaying"
          :show-album="true"
          @play="playIndex"
        />
      </div>
    </template>
  </div>
</template>

<style scoped>
.home {
  height: 100%;
  overflow-y: auto;
  padding: 24px 32px 40px;
}
.hero {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 236px;
  padding: 34px 40px;
  border-radius: var(--radius-xl);
  overflow: hidden;
  background: linear-gradient(120deg, #0c2338 0%, #101620 55%, #16121f 100%);
  border: 1px solid var(--border);
}
.hero-glow {
  position: absolute;
  left: -80px;
  top: -120px;
  width: 420px;
  height: 420px;
  border-radius: 50%;
  background: radial-gradient(circle, rgba(0, 166, 255, 0.32), transparent 65%);
  filter: blur(10px);
}
.hero-content {
  position: relative;
  z-index: 2;
}
.hero-title {
  font-size: 34px;
  line-height: 1.2;
  font-weight: 700;
  letter-spacing: 0.5px;
  white-space: pre-line;
}
.hero-desc {
  margin-top: 10px;
  font-size: 13px;
  color: rgba(255, 255, 255, 0.55);
}
.hero-actions {
  display: flex;
  gap: 10px;
  margin-top: 22px;
}
.hero-stack {
  position: relative;
  width: 300px;
  height: 168px;
  flex: none;
}
.stack-card {
  position: absolute;
  width: 130px;
  height: 130px;
  border-radius: var(--radius-lg);
  overflow: hidden;
  box-shadow: var(--shadow-lg);
  transition: transform var(--dur-slow) var(--ease);
}
.stack-card.c1 {
  left: 0;
  top: 26px;
  transform: rotate(-8deg);
  z-index: 1;
}
.stack-card.c2 {
  left: 86px;
  top: 8px;
  transform: rotate(3deg);
  z-index: 3;
}
.stack-card.c3 {
  left: 168px;
  top: 34px;
  transform: rotate(11deg);
  z-index: 2;
}
.hero:hover .c1 {
  transform: rotate(-12deg) translateY(-4px);
}
.hero:hover .c2 {
  transform: rotate(0) translateY(-6px);
}
.hero:hover .c3 {
  transform: rotate(15deg) translateY(-4px);
}
.rank-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(148px, 1fr));
  gap: 18px;
}
.rank-error {
  display: flex;
  align-items: center;
  gap: 12px;
  margin: 18px 0 0;
  padding: 14px 18px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-lg);
  font-size: 12.5px;
  color: var(--text-2);
}
.card-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(148px, 1fr));
  gap: 18px;
}
.empty-card {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 22px 24px;
  border: 1px dashed var(--border-strong, var(--border));
  border-radius: var(--radius-lg);
  background: var(--surface);
}
.empty-orb {
  display: grid;
  place-items: center;
  width: 46px;
  height: 46px;
  flex: none;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--brand);
}
.empty-text {
  flex: 1;
  min-width: 0;
}
.empty-title {
  font-size: 14px;
  font-weight: 600;
}
.empty-desc {
  margin-top: 4px;
  font-size: 12.5px;
  color: var(--text-2);
}
.home-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-bottom: 20px;
}
.mode-cards {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 14px;
  margin: 18px 0 4px;
}
.mode-card {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 16px;
  border-radius: var(--radius-lg);
  border: 1px solid var(--border);
  text-align: left;
  transition:
    transform var(--dur) var(--ease),
    border-color var(--dur) var(--ease);
}
.mode-card:hover:not(:disabled) {
  transform: translateY(-2px);
  border-color: var(--border-strong, var(--border));
}
.mode-card:disabled {
  opacity: 0.6;
}
.mode-card.is-daily {
  background: linear-gradient(120deg, rgba(0, 166, 255, 0.16), var(--surface));
}
.mode-card.is-fm {
  background: linear-gradient(120deg, rgba(255, 112, 67, 0.14), var(--surface));
}
.mode-card.is-ai {
  background: linear-gradient(120deg, rgba(168, 85, 247, 0.16), var(--surface));
}
.mode-card.is-playlist {
  background: linear-gradient(120deg, rgba(53, 199, 124, 0.14), var(--surface));
}
.mode-icon {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  flex: none;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.07);
  color: var(--brand);
}
.mode-card.is-fm .mode-icon {
  color: #ff7043;
}
.mode-card.is-ai .mode-icon {
  color: #c084fc;
}
.mode-text {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  flex: 1;
}
.mode-title {
  font-size: 13.5px;
  font-weight: 600;
}
.mode-desc {
  font-size: 11px;
  color: var(--text-3);
}
.mode-go {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  flex: none;
  border-radius: 50%;
  border: 1px solid var(--border);
  color: var(--text-2);
}
.fresh-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(148px, 1fr));
  gap: 16px;
}
.fresh-loading {
  margin: 18px 0;
  padding: 22px;
  border: 1px dashed var(--border);
  border-radius: var(--radius-lg);
  text-align: center;
  font-size: 12.5px;
  color: var(--text-3);
}
</style>

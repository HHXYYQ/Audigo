<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { api } from '@/api'
import type { Artist, PlaylistTag, PublicPlaylist } from '@/api/types'
import AppButton from '@/components/base/AppButton.vue'
import ArtistChip from '@/components/base/ArtistChip.vue'
import FilterChips from '@/components/base/FilterChips.vue'
import LoadMore from '@/components/base/LoadMore.vue'
import MediaCard from '@/components/base/MediaCard.vue'
import PageHeader from '@/components/base/PageHeader.vue'
import PageView from '@/components/base/PageView.vue'
import SectionHeader from '@/components/base/SectionHeader.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'

const router = useRouter()
const tags = ref<PlaylistTag[]>([])
const activeTag = ref('0')
const playlists = ref<PublicPlaylist[]>([])
const themes = ref<PublicPlaylist[]>([])
const effects = ref<PublicPlaylist[]>([])
const artists = ref<Artist[]>([])
const loading = ref(true)
const loadingMore = ref(false)
const page = ref(1)
const hasMore = ref(true)
const error = ref('')
// 切换标签时旧请求可能晚返回，只有最新一次的响应能写入列表
let loadSeq = 0

// ===== 本地持久化：推荐歌单只在点「换一批」时重新拉，切页面/重启都恢复上次的结果 =====
interface CacheEntry {
  items: PublicPlaylist[]
  page: number
  hasMore: boolean
  updatedAt: number
}
interface DiscoverCache {
  tag: string
  byTag: Record<string, CacheEntry>
  themes: PublicPlaylist[]
  effects: PublicPlaylist[]
  artists: Artist[]
}

const CACHE_KEY = 'audigo.discover.playlists.v2'
let cache: DiscoverCache = { tag: '0', byTag: {}, themes: [], effects: [], artists: [] }

function readCache() {
  try {
    const raw = localStorage.getItem(CACHE_KEY)
    if (!raw) return
    const parsed = JSON.parse(raw) as Partial<DiscoverCache>
    cache = {
      tag: typeof parsed.tag === 'string' ? parsed.tag : '0',
      byTag: parsed.byTag && typeof parsed.byTag === 'object' ? parsed.byTag : {},
      themes: parsed.themes ?? [],
      effects: parsed.effects ?? [],
      artists: parsed.artists ?? [],
    }
  } catch {
    /* 坏缓存直接忽略，走网络 */
  }
}

function saveCache() {
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(cache))
  } catch {
    /* 存储失败不影响浏览 */
  }
}

function cached(tag: string): CacheEntry | null {
  const entry = cache.byTag[tag]
  return entry && entry.items.length ? entry : null
}

function applyEntry(entry: CacheEntry) {
  playlists.value = entry.items
  page.value = entry.page
  hasMore.value = entry.hasMore
  loading.value = false
  error.value = ''
}

function rememberCurrent() {
  cache.byTag[activeTag.value] = {
    items: playlists.value,
    page: page.value,
    hasMore: hasMore.value,
    updatedAt: Date.now(),
  }
  cache.tag = activeTag.value
  saveCache()
}

const tagName = computed(
  () => tags.value.find((t) => t.tagId === activeTag.value)?.name ?? '推荐',
)

const chips = computed(() => {
  const hidden = new Set(['0', '5', '主题', '语种', '风格', '心情', '年代'])
  const items = tags.value
    .filter((t) => !hidden.has(t.tagId) && !hidden.has(t.name))
    .map((t) => ({ value: t.tagId, label: t.name }))
  return [{ value: '0', label: '推荐' }, ...items]
})

async function load(reset = true, force = false) {
  const tag = activeTag.value
  if (reset) {
    // 有缓存就直接用，只有「换一批」才会绕过缓存重新请求
    if (!force) {
      const hit = cached(tag)
      if (hit) {
        loadSeq++
        applyEntry(hit)
        return
      }
    }
    page.value = 1
    hasMore.value = true
    loading.value = true
    error.value = ''
    if (force) playlists.value = []
  }
  const seq = ++loadSeq
  try {
    const res = await api.kugouDiscoverPlaylists(Number(tag), page.value, 24)
    if (seq !== loadSeq || tag !== activeTag.value) return
    playlists.value = reset ? res.items : playlists.value.concat(res.items)
    hasMore.value = res.items.length >= 24
    if (playlists.value.length) rememberCurrent()
  } catch (e) {
    if (seq === loadSeq) error.value = String(e)
  } finally {
    if (seq === loadSeq) {
      loading.value = false
      loadingMore.value = false
    }
  }
}

async function refresh() {
  delete cache.byTag[activeTag.value]
  saveCache()
  await load(true, true)
}

async function loadMore() {
  if (loadingMore.value || !hasMore.value) return
  loadingMore.value = true
  page.value += 1
  await load(false)
}

async function selectTag(tagId: string) {
  if (activeTag.value === tagId) return
  activeTag.value = tagId
  const hit = cached(tagId)
  if (hit) {
    applyEntry(hit)
    cache.tag = tagId
    saveCache()
    return
  }
  await load()
}

function openPlaylist(gid: string) {
  if (gid) router.push(`/playlist/${gid}`)
}

function openArtist(authorId: string) {
  if (authorId) router.push(`/artist/${authorId}`)
}

/** 主题/音效/热门歌手只在第一次进页面时取，之后一直用缓存，跟着「换一批」不动 */
async function loadSections() {
  const [themeRes, effectRes, artistRes] = await Promise.allSettled([
    api.kugouThemePlaylists(),
    api.kugouEffectPlaylists(1, 12),
    api.kugouArtists(0, 0),
  ])
  if (themeRes.status === 'fulfilled') themes.value = themeRes.value.items
  if (effectRes.status === 'fulfilled') effects.value = effectRes.value.items
  if (artistRes.status === 'fulfilled') artists.value = artistRes.value.items.slice(0, 12)
  cache.themes = themes.value
  cache.effects = effects.value
  cache.artists = artists.value
  saveCache()
}

onMounted(async () => {
  readCache()
  if (cache.tag && cached(cache.tag)) activeTag.value = cache.tag
  themes.value = cache.themes
  effects.value = cache.effects
  artists.value = cache.artists

  const tagRes = await api.kugouPlaylistTags().catch(() => [] as PlaylistTag[])
  tags.value = tagRes
  if (!cache.themes.length && !cache.effects.length && !cache.artists.length) {
    await loadSections()
  }
  await load()
})
</script>

<template>
  <PageView>
    <PageHeader
      title="歌单广场"
      description="按场景和分类找歌单，收录酷狗概念版的公开歌单"
    >
      <template #actions>
        <AppButton variant="secondary" size="sm" icon="refresh" @click="refresh()">
          换一批
        </AppButton>
      </template>
    </PageHeader>

    <div class="filters">
      <FilterChips
        :model-value="activeTag"
        :items="chips"
        :limit="12"
        @change="selectTag"
      />
    </div>

    <StatusPanel
      v-if="error"
      kind="error"
      title="歌单没加载出来"
      :description="error"
      action-label="重试"
      @action="load(true, true)"
    />
    <StatusPanel v-else-if="loading" kind="loading" title="正在取歌单…" />
    <template v-else>
      <div class="media-grid">
        <MediaCard
          v-for="item in playlists"
          :key="item.globalCollectionId"
          :title="item.name"
          :subtitle="`${item.creator || '酷狗歌单'}${item.count ? ` · ${item.count} 首` : ''}`"
          :image="item.coverUrl || null"
          :seed="item.name"
          :play-count="item.playCount"
          playable
          play-title="打开歌单"
          @open="openPlaylist(item.globalCollectionId)"
          @play="openPlaylist(item.globalCollectionId)"
        />
      </div>
      <LoadMore
        :has-more="hasMore"
        :loading="loadingMore"
        label="加载更多歌单"
        :end-text="playlists.length ? `「${tagName}」已到底` : ''"
        @load="loadMore"
      />
    </template>

    <template v-if="themes.length">
      <SectionHeader title="主题歌单" subtitle="按主题整理的推荐集合" />
      <div class="media-grid is-compact">
        <MediaCard
          v-for="item in themes"
          :key="item.globalCollectionId"
          :title="item.name"
          :image="item.coverUrl || null"
          :seed="item.name"
          @open="openPlaylist(item.globalCollectionId)"
        />
      </div>
    </template>

    <template v-if="effects.length">
      <SectionHeader title="音效歌单" subtitle="适合车载、通勤和氛围场景" />
      <div class="media-grid is-compact">
        <MediaCard
          v-for="item in effects"
          :key="item.globalCollectionId"
          :title="item.name"
          :image="item.coverUrl || null"
          :seed="item.name"
          @open="openPlaylist(item.globalCollectionId)"
        />
      </div>
    </template>

    <template v-if="artists.length">
      <SectionHeader title="热门歌手" subtitle="进入歌手页查看专辑与 MV" />
      <div class="artist-grid">
        <ArtistChip
          v-for="item in artists"
          :key="item.authorId"
          :name="item.name"
          :avatar="item.avatarUrl || null"
          @open="openArtist(item.authorId)"
        />
      </div>
    </template>
  </PageView>
</template>

<style scoped>
.filters {
  margin: -2px 0 20px;
}
.media-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(158px, 1fr));
  gap: 20px 16px;
}
.media-grid.is-compact {
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  margin-bottom: 18px;
}
.artist-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(88px, 1fr));
  gap: 18px 16px;
  padding-bottom: 10px;
}
</style>

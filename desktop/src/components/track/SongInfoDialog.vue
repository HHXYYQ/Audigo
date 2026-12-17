<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { SongClimax, SongPage, SongQuality, Track } from '@/api/types'
import CoverImage from '@/components/base/CoverImage.vue'
import AppButton from '@/components/base/AppButton.vue'
import Icon from '@/components/base/Icon.vue'
import IconButton from '@/components/base/IconButton.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'

const props = defineProps<{ track: Track }>()
const emit = defineEmits<{ close: [] }>()
const player = usePlayerStore()
const ui = useUiStore()

const climax = ref<SongClimax | null>(null)
const quality = ref<SongQuality | null>(null)
const versions = ref<SongPage | null>(null)
const loading = ref(true)
const versionBusy = ref(false)

async function load() {
  loading.value = true
  const [climaxRes, qualityRes, versionsRes] = await Promise.allSettled([
    props.track.hash ? api.kugouSongClimax(props.track.hash) : Promise.resolve(null),
    props.track.hash ? api.kugouSongQuality(props.track.hash) : Promise.resolve(null),
    props.track.albumAudioId
      ? api.kugouSongVersions(props.track.albumAudioId, 1, 12)
      : Promise.resolve(null),
  ])
  climax.value = climaxRes.status === 'fulfilled' ? climaxRes.value : null
  quality.value = qualityRes.status === 'fulfilled' ? qualityRes.value : null
  versions.value = versionsRes.status === 'fulfilled' ? versionsRes.value : null
  loading.value = false
}

async function playClimax() {
  if (!climax.value) return
  if (player.state.trackId !== props.track.id) {
    await player.playAt([props.track], 0)
  }
  await player.seek(climax.value.startMs)
  ui.toast('已跳到歌曲高潮', 'success')
}

async function playVersion(index: number) {
  if (!versions.value || versionBusy.value) return
  versionBusy.value = true
  try {
    await player.playAt(versions.value.songs.map(onlineToTrack), index)
  } catch (e) {
    ui.toast(`版本播放失败：${e}`, 'error')
  } finally {
    versionBusy.value = false
  }
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') emit('close')
}

onMounted(() => {
  void load()
  window.addEventListener('keydown', onKey)
})
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <Teleport to="body">
    <div class="song-info-mask" @click.self="emit('close')">
      <section class="song-info" role="dialog" aria-modal="true">
        <IconButton class="close" name="x" :size="17" title="关闭" @click="emit('close')" />

        <header class="head">
          <CoverImage
            :seed="track.title"
            :src="track.coverUrl || null"
            :alt="track.title"
            rounded="lg"
            class="cover"
          />
          <div class="meta">
            <h2 class="title">{{ track.title }}</h2>
            <p class="sub">{{ track.artist }}<template v-if="track.album"> · {{ track.album }}</template></p>
            <div class="tags">
              <span v-for="item in quality?.options.filter((o) => o.exists)" :key="item.quality" class="tag">
                {{ item.label }}
                <b v-if="item.obtainable" class="ok">可播</b>
                <b v-else class="vip">VIP</b>
              </span>
            </div>
          </div>
        </header>

        <StatusPanel v-if="loading" kind="loading" title="正在取歌曲详情…" compact />

        <template v-else>
          <section v-if="climax" class="row">
            <div>
              <p class="row-title">高潮片段</p>
              <p class="row-sub">
                {{ Math.floor(climax.startMs / 60000) }}:{{ String(Math.floor((climax.startMs % 60000) / 1000)).padStart(2, '0') }}
                – {{ Math.floor(climax.endMs / 60000) }}:{{ String(Math.floor((climax.endMs % 60000) / 1000)).padStart(2, '0') }}
              </p>
            </div>
            <AppButton variant="primary" size="sm" icon="play" @click="playClimax">
              跳到高潮
            </AppButton>
          </section>

          <section v-if="quality" class="row is-stacked">
            <div>
              <p class="row-title">音质权益</p>
              <p class="row-sub">
                {{ quality.freeSong ? '免费歌曲' : '会员歌曲' }}
                <template v-if="quality.bestFreeQuality"> · 当前可播 {{ quality.bestFreeQuality }}</template>
              </p>
            </div>
            <div class="quality-list">
              <span v-for="item in quality.options" :key="item.quality" class="q-item">
                {{ item.label }}<em>{{ item.sizeText }}</em>
              </span>
            </div>
          </section>

          <section class="versions">
            <div class="versions-head">
              <p class="row-title">更多版本</p>
              <span>{{ versions?.total ?? 0 }} 个</span>
            </div>
            <div v-if="versions?.songs.length" class="version-list">
              <button
                v-for="(song, i) in versions.songs"
                :key="song.id"
                class="version"
                type="button"
                :disabled="versionBusy"
                @click="playVersion(i)"
              >
                <CoverImage :seed="song.title" :src="song.coverUrl || null" rounded="sm" class="v-cover" />
                <span class="v-main">
                  <span class="v-title ellipsis">{{ song.title }}</span>
                  <span class="v-sub ellipsis">{{ song.artist }} · {{ song.album || '单曲' }}</span>
                </span>
                <Icon name="play" :size="14" />
              </button>
            </div>
            <p v-else class="empty">暂时没有更多版本</p>
          </section>
        </template>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.song-info-mask {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: grid;
  place-items: center;
  background: rgba(0, 0, 0, 0.52);
  backdrop-filter: blur(3px);
}
.song-info {
  position: relative;
  width: min(520px, calc(100vw - 40px));
  max-height: min(680px, calc(100vh - 40px));
  overflow-y: auto;
  padding: 24px;
  border: 1px solid var(--border);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.close {
  position: absolute;
  top: 12px;
  right: 12px;
}
.head {
  display: flex;
  gap: 16px;
  padding-right: 26px;
}
.cover {
  width: 86px;
  height: 86px;
  flex: none;
}
.meta {
  min-width: 0;
}
.title {
  font-size: 21px;
  line-height: 1.3;
}
.sub {
  margin-top: 4px;
  font-size: 12px;
  color: var(--text-3);
}
.tags {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  margin-top: 9px;
}
.tag {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 7px;
  border: 1px solid var(--border);
  border-radius: 4px;
  font-size: 10.5px;
  color: var(--text-2);
}
.tag b {
  font-weight: 500;
  font-size: 9.5px;
}
.tag .ok {
  color: #35c77c;
}
.tag .vip {
  color: #d9a441;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  margin-top: 20px;
  padding: 13px 0;
  border-top: 1px solid var(--border);
}
.row.is-stacked {
  display: block;
}
.row-title {
  font-size: 13px;
  font-weight: 600;
}
.row-sub {
  margin-top: 3px;
  font-size: 11.5px;
  color: var(--text-3);
}
.quality-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  justify-content: flex-start;
  margin-top: 10px;
}
.q-item {
  display: inline-flex;
  align-items: baseline;
  gap: 4px;
  padding: 3px 7px;
  border-radius: var(--radius-xs);
  background: var(--surface-2);
  font-size: 10.5px;
  color: var(--text-2);
}
.q-item em {
  color: var(--text-3);
  font-style: normal;
}
.versions {
  margin-top: 10px;
  padding-top: 15px;
  border-top: 1px solid var(--border);
}
.versions-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--text-3);
  font-size: 11px;
}
.version-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-top: 7px;
}
.version {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px;
  border-radius: var(--radius-sm);
  text-align: left;
}
.version:hover:not(:disabled) {
  background: var(--surface-hover);
}
.version:disabled {
  opacity: 0.55;
}
.v-cover {
  width: 36px;
  height: 36px;
  flex: none;
}
.v-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}
.v-title {
  font-size: 12.5px;
}
.v-sub {
  font-size: 10.5px;
  color: var(--text-3);
}
.empty {
  padding: 16px 0 4px;
  text-align: center;
  font-size: 11.5px;
  color: var(--text-3);
}
</style>

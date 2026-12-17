<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { DailyPlaylist, Track } from '@/api/types'
import AppButton from '@/components/base/AppButton.vue'
import BackLink from '@/components/base/BackLink.vue'
import DetailHero from '@/components/base/DetailHero.vue'
import PageView from '@/components/base/PageView.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import TrackList from '@/components/track/TrackList.vue'
import { usePlayerStore } from '@/stores/player'

const player = usePlayerStore()

const daily = ref<DailyPlaylist | null>(null)
const tracks = ref<Track[]>([])
const loading = ref(true)
const error = ref('')

async function load() {
  loading.value = true
  error.value = ''
  try {
    const res = await api.kugouDailyPlaylist()
    daily.value = res
    tracks.value = res.songs.map(onlineToTrack)
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

function playAll() {
  if (tracks.value.length) void player.playAt(tracks.value, 0)
}

function playAt(i: number) {
  void player.playAt(tracks.value, i)
}

onMounted(() => void load())
</script>

<template>
  <PageView>
    <BackLink />

    <DetailHero
      kind="每日推荐歌单"
      :title="daily?.name || '每日推荐'"
      :subtitle="daily ? `按你的口味每天更新 · ${daily.total} 首` : '按你的口味每天更新'"
      :image="daily?.coverUrl || null"
      :seed="daily?.name || '每日推荐'"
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
      <AppButton variant="secondary" icon="refresh" @click="load">
        换一批
      </AppButton>
    </DetailHero>

    <StatusPanel v-if="loading" kind="loading" title="正在生成今天的推荐歌单…" />
    <StatusPanel
      v-else-if="error"
      kind="error"
      title="每日推荐没加载出来"
      :description="error"
      action-label="重试"
      @action="load"
    />
    <StatusPanel
      v-else-if="!tracks.length"
      kind="empty"
      title="今天暂时没有推荐"
      description="登录酷狗账号后再试，或者稍后刷新一批。"
      action-label="重新加载"
      @action="load"
    />
    <TrackList
      v-else
      :tracks="tracks"
      :rows="tracks.length"
      :active-id="player.state.trackId"
      :playing="player.isPlaying"
      @play="playAt"
    />
  </PageView>
</template>

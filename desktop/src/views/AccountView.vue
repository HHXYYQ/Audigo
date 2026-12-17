<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { Album, Artist, OnlineSong, Track } from '@/api/types'
import { useAccountStore } from '@/stores/account'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import AppButton from '@/components/base/AppButton.vue'
import ArtistChip from '@/components/base/ArtistChip.vue'
import Icon from '@/components/base/Icon.vue'
import PageHeader from '@/components/base/PageHeader.vue'
import PageView from '@/components/base/PageView.vue'
import SectionHeader from '@/components/base/SectionHeader.vue'
import StatGrid from '@/components/base/StatGrid.vue'
import TrackList from '@/components/track/TrackList.vue'
import { formatCount } from '@/utils'

const account = useAccountStore()
const player = usePlayerStore()
const ui = useUiStore()
const router = useRouter()
const claiming = ref(false)

const cloudHistory = ref<Track[]>([])
const continueList = ref<Track[]>([])
const rankList = ref<Track[]>([])
const followedArtists = ref<Artist[]>([])
const purchasedSongs = ref<OnlineSong[]>([])
const purchasedAlbums = ref<Album[]>([])
const listenTotal = ref(0)
const cloudLoading = ref(false)

const cloudStats = computed(() => [
  { label: '累计听歌', value: formatCount(listenTotal.value) },
  { label: '关注歌手', value: followedArtists.value.length },
  { label: '已购单曲', value: purchasedSongs.value.length },
  { label: '已购专辑', value: purchasedAlbums.value.length },
])

async function claim() {
  if (claiming.value) return
  claiming.value = true
  try {
    const hours = await account.claimVip()
    ui.toast(hours > 0 ? `已领取 ${hours} 小时畅听` : '暂时没有可领取的时长', 'success')
  } catch (e) {
    ui.toast(`领取失败：${e}`, 'error')
  } finally {
    claiming.value = false
  }
}

async function logout() {
  await account.logout()
  ui.toast('已退出登录', 'info')
}

function openLogin() {
  ui.openLoginDialog()
}

async function loadCloud() {
  if (!account.loggedIn || cloudLoading.value) return
  cloudLoading.value = true
  const [history, cont, follows, songs, albums, total, rank] = await Promise.allSettled([
    api.kugouCloudHistory(30),
    api.kugouContinuePlaying(10),
    api.kugouFollowedArtists(),
    api.kugouPurchasedSongs(1, 20),
    api.kugouPurchasedAlbums(1, 20),
    api.kugouListenTotal(),
    api.kugouListenRank(1),
  ])
  cloudHistory.value =
    history.status === 'fulfilled' ? history.value.map(onlineToTrack) : []
  continueList.value =
    cont.status === 'fulfilled' ? cont.value.map(onlineToTrack) : []
  followedArtists.value =
    follows.status === 'fulfilled' ? follows.value.items : []
  purchasedSongs.value = songs.status === 'fulfilled' ? songs.value : []
  purchasedAlbums.value = albums.status === 'fulfilled' ? albums.value.items : []
  listenTotal.value = total.status === 'fulfilled' ? total.value.listenTotal : 0
  rankList.value = rank.status === 'fulfilled' ? rank.value.map(onlineToTrack) : []
  cloudLoading.value = false
}

function playCloud(i: number) {
  void player.playAt(cloudHistory.value, i)
}

function playContinue(i: number) {
  void player.playAt(continueList.value, i)
}

function playRank(i: number) {
  void player.playAt(rankList.value, i)
}

function openArtist(id: string) {
  if (id) router.push(`/artist/${id}`)
}

watch(
  () => account.loggedIn,
  (logged) => {
    if (logged) void loadCloud()
  },
)

onMounted(async () => {
  await account.refresh()
  void loadCloud()
})
</script>

<template>
  <PageView narrow>
    <PageHeader
      title="账号"
      description="登录后即可搜索、播放酷狗概念版曲库，凭据只存在这台电脑上"
    />

    <div class="ac-body">
      <section v-if="account.loggedIn" class="ac-card is-in">
        <div class="ac-avatar">
          <img
            v-if="account.session.avatarUrl"
            :src="account.session.avatarUrl"
            :alt="account.displayName"
          />
          <Icon v-else name="user" :size="34" />
        </div>
        <div class="ac-info">
          <p class="ac-name">{{ account.displayName }}</p>
          <p class="ac-meta num">UID {{ account.session.userId }}</p>
          <div class="ac-badges">
            <span class="badge" :class="{ 'is-on': account.session.vipUntil * 1000 > Date.now() }">
              <Icon name="sparkles" :size="12" />
              畅听剩余 {{ account.vipText }}
            </span>
            <span class="badge">
              <Icon name="check" :size="12" />
              {{ account.session.deviceReady ? '设备已登记' : '设备未登记' }}
            </span>
          </div>
        </div>
        <div class="ac-actions">
          <AppButton
            variant="primary"
            size="sm"
            icon="plus"
            :loading="claiming"
            @click="claim"
          >
            领取今日畅听
          </AppButton>
          <AppButton variant="secondary" size="sm" icon="x" @click="logout">
            退出登录
          </AppButton>
        </div>
      </section>

      <section v-else class="ac-card is-guest">
        <div class="guest-avatar">
          <Icon name="user" :size="30" />
        </div>
        <div class="guest-copy">
          <p class="guest-title">还没有登录</p>
          <p class="guest-sub">登录后即可搜索、播放酷狗概念版曲库，凭据只存在这台电脑上。</p>
        </div>
        <AppButton variant="primary" icon="user" @click="openLogin">
          登录酷狗概念版
        </AppButton>
      </section>

      <section v-if="account.loggedIn" class="ac-card is-cloud">
        <SectionHeader
          compact
          title="云端数据"
          subtitle="来自酷狗账号的听歌记录、关注和已购内容"
        >
          <template #actions>
            <AppButton
              variant="secondary"
              size="sm"
              icon="refresh"
              :loading="cloudLoading"
              @click="loadCloud"
            >
              刷新
            </AppButton>
          </template>
        </SectionHeader>

        <div class="cloud-stats">
          <StatGrid :items="cloudStats" />
        </div>

        <template v-if="cloudHistory.length">
          <div class="cloud-section">
            <p class="cloud-label">最近云端听歌</p>
            <TrackList
              :tracks="cloudHistory.slice(0, 8)"
              :rows="Math.min(8, cloudHistory.length)"
              :active-id="player.state.trackId"
              :playing="player.isPlaying"
              @play="playCloud"
            />
          </div>
        </template>
        <p v-else-if="!cloudLoading" class="cloud-empty">云端还没有听歌记录，播放几首后会同步。</p>

        <template v-if="continueList.length">
          <div class="cloud-section">
            <p class="cloud-label">继续播放</p>
            <TrackList
              :tracks="continueList.slice(0, 5)"
              :rows="Math.min(5, continueList.length)"
              :active-id="player.state.trackId"
              :playing="player.isPlaying"
              @play="playContinue"
            />
          </div>
        </template>

        <template v-if="rankList.length">
          <div class="cloud-section">
            <p class="cloud-label">累计听歌排行</p>
            <TrackList
              :tracks="rankList.slice(0, 8)"
              :rows="Math.min(8, rankList.length)"
              :active-id="player.state.trackId"
              :playing="player.isPlaying"
              @play="playRank"
            />
          </div>
        </template>

        <template v-if="followedArtists.length">
          <div class="cloud-section">
            <p class="cloud-label">关注歌手</p>
            <div class="artist-row">
              <ArtistChip
                v-for="item in followedArtists.slice(0, 12)"
                :key="item.authorId"
                :name="item.name"
                :avatar="item.avatarUrl || null"
                size="sm"
                @open="openArtist(item.authorId)"
              />
            </div>
          </div>
        </template>
      </section>

      <section class="ac-card is-tip">
        <h2 class="tip-title">关于音源</h2>
        <p class="tip-text">
          音源实现直接内置在客户端内（Rust 原生），不启动 Node 子进程、不下载额外运行时。
          账号、设备指纹、畅听到期时间都写在
          <code>%APPDATA%\com.audigo.player\kugou.json</code>，换电脑需要重新扫码。
        </p>
        <p class="tip-text">
          播放默认取最高音质：<b>flac → 320 → 128</b>。没有畅听权益时会自动静默降级，不会报错。
        </p>
      </section>
    </div>
  </PageView>
</template>

<style scoped>
.ac-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.ac-card {
  border-radius: var(--radius-lg);
  background: var(--surface);
  border: 1px solid var(--border);
}
.ac-card.is-in {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 24px 26px;
}
.ac-card.is-guest {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 24px 26px;
}
.guest-avatar {
  display: grid;
  place-items: center;
  width: 64px;
  height: 64px;
  border-radius: 50%;
  flex: none;
  background: var(--surface-2);
  border: 1px dashed var(--border-strong, var(--border));
  color: var(--text-3);
}
.guest-copy {
  min-width: 0;
}
.guest-title {
  font-size: 17px;
  font-weight: 600;
}
.guest-sub {
  margin-top: 5px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--text-3);
}
.ac-avatar {
  display: grid;
  place-items: center;
  width: 64px;
  height: 64px;
  border-radius: 50%;
  background: linear-gradient(135deg, var(--brand-soft), var(--brand-softer));
  color: var(--brand);
  flex: none;
  overflow: hidden;
}
.ac-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.ac-info {
  min-width: 0;
}
.ac-name {
  font-size: 17px;
  font-weight: 600;
}
.ac-meta {
  margin-top: 3px;
  font-size: 11.5px;
  color: var(--text-3);
}
.ac-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
}
.badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 24px;
  padding: 0 9px;
  border-radius: var(--radius-pill);
  background: var(--surface-2);
  border: 1px solid var(--border);
  font-size: 11px;
  color: var(--text-3);
}
.badge.is-on {
  color: var(--brand);
  border-color: var(--brand-soft);
  background: var(--brand-softer);
}
.ac-actions {
  margin-left: auto;
  display: flex;
  gap: 8px;
  flex: none;
}
.ac-card.is-tip {
  padding: 20px 22px;
}
.ac-card.is-cloud {
  padding: 20px 22px;
}
.cloud-stats {
  margin-top: 16px;
  padding: 14px 0;
  border-top: 1px solid var(--border);
  border-bottom: 1px solid var(--border);
}
.cloud-section {
  margin-top: 16px;
}
.cloud-label {
  margin-bottom: 6px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-2);
}
.cloud-empty {
  padding: 18px 0 6px;
  font-size: 11.5px;
  color: var(--text-3);
}
.artist-row {
  display: flex;
  gap: 14px;
  overflow-x: auto;
  padding: 4px 0 8px;
}
.tip-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-2);
  letter-spacing: 0.4px;
}
.tip-text {
  margin-top: 8px;
  font-size: 11.5px;
  line-height: 1.8;
  color: var(--text-3);
}
.tip-text code {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--surface-2);
  font-size: 11px;
}
</style>

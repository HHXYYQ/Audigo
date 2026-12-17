<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import { api } from '@/api'
import TitleBar from '@/components/layout/TitleBar.vue'
import Sidebar from '@/components/layout/Sidebar.vue'
import RightPanel from '@/components/layout/RightPanel.vue'
import PlayerBar from '@/components/player/PlayerBar.vue'
import ContextMenu from '@/components/base/ContextMenu.vue'
import ToastHost from '@/components/base/ToastHost.vue'
import PlaylistPicker from '@/components/track/PlaylistPicker.vue'
import SongInfoDialog from '@/components/track/SongInfoDialog.vue'
import LoginDialog from '@/components/account/LoginDialog.vue'
import { useUiStore } from '@/stores/ui'
import { usePlayerStore } from '@/stores/player'
import { useSettingsStore } from '@/stores/settings'
import { useAccountStore } from '@/stores/account'
import { useFavoritesStore } from '@/stores/favorites'
import { useDownloadsStore } from '@/stores/downloads'

const ui = useUiStore()
const player = usePlayerStore()
const settings = useSettingsStore()
const account = useAccountStore()
const favorites = useFavoritesStore()
const downloads = useDownloadsStore()
const route = useRoute()

const isOverlay = computed(() => route.name === 'overlay' || route.name === 'taskbar')

let media: MediaQueryList | null = null
let offMediaKey: (() => void) | null = null
let offTrayAction: (() => void) | null = null
const onSchemeChange = () => settings.applyTheme()

function onKey(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null
  if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA')) return
  if (e.code === 'Space') {
    e.preventDefault()
    void player.toggle()
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKey)
  media = window.matchMedia('(prefers-color-scheme: dark)')
  media.addEventListener('change', onSchemeChange)

  // 收藏是账号级的：启动先把登录态和「我喜欢」的 hash 拉下来，列表里红心才准
  if (!isOverlay.value) {
    void account.refresh().then(async () => {
      if (!account.loggedIn) return
      void favorites.loadHashes()
      try {
        const hours = await api.kugouEnsureVip()
        if (hours > 0) await account.refresh()
      } catch (e) {
        console.warn('[kugou] 启动自动领取畅听失败', e)
      }
    })
    void downloads.load()
    void downloads.ensureBound()
    void api.onMediaKey((action) => {
      if (action === 'next') void player.next()
      else if (action === 'prev') void player.prev()
      else if (action === 'stop') void player.pause()
      else void player.toggle()
    }).then((off) => {
      offMediaKey = off
    })
    void api.onTrayAction((action) => {
      if (action === 'next') void player.next()
      else if (action === 'prev') void player.prev()
      else if (action === 'toggle') void player.toggle()
      else if (action === 'lyrics') {
        const open = !settings.settings.showDesktopLyrics
        settings.settings.showDesktopLyrics = open
        void settings.persist()
        void api.setDesktopLyrics(open)
      } else if (action === 'taskbar-lyrics') {
        const open = !settings.settings.showTaskbarLyrics
        settings.settings.showTaskbarLyrics = open
        void settings.persist()
        void api.setTaskbarLyrics(open)
      }
    }).then((off) => {
      offTrayAction = off
    })
  }
})

watch(
  () => account.loggedIn,
  (logged) => {
    if (isOverlay.value) return
    if (logged) void favorites.loadHashes()
    else favorites.reset()
  },
)

watch(
  () => route.fullPath,
  () => {
    if (ui.songInfoTrack) ui.closeSongInfo()
  },
)

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  media?.removeEventListener('change', onSchemeChange)
  offMediaKey?.()
  offTrayAction?.()
})
</script>

<template>
  <RouterView v-if="isOverlay" />
  <div v-else class="app-shell">
    <TitleBar />
    <div class="app-body">
      <Sidebar />
      <main class="app-main">
        <RouterView v-slot="{ Component }">
          <component :is="Component" />
        </RouterView>
      </main>
      <RightPanel v-if="ui.rightPanelOpen" />
    </div>
    <PlayerBar />
    <ContextMenu />
    <PlaylistPicker />
    <SongInfoDialog
      v-if="ui.songInfoTrack"
      :track="ui.songInfoTrack"
      @close="ui.closeSongInfo"
    />
    <LoginDialog v-if="ui.loginDialogOpen" @close="ui.closeLoginDialog" />
    <ToastHost />
  </div>
</template>

<style scoped>
.app-shell {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
}
.app-body {
  display: flex;
  flex: 1;
  min-height: 0;
}
.app-main {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  background: var(--bg);
}
</style>

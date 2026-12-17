<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useUiStore } from '@/stores/ui'
import { useFavoritesStore } from '@/stores/favorites'
import { useAccountStore } from '@/stores/account'
import type { KugouPlaylist } from '@/api/types'
import Icon from '@/components/base/Icon.vue'
import CoverImage from '@/components/base/CoverImage.vue'
import PromptDialog from '@/components/base/PromptDialog.vue'
import AppButton from '@/components/base/AppButton.vue'
import IconButton from '@/components/base/IconButton.vue'

const ui = useUiStore()
const favorites = useFavoritesStore()
const account = useAccountStore()

const busyId = ref('')
const creating = ref(false)
const createBusy = ref(false)
const track = computed(() => ui.playlistPickerTrack)
const open = computed(() => !!track.value)

function close() {
  if (busyId.value) return
  ui.closePlaylistPicker()
}

async function pick(list: KugouPlaylist) {
  if (!track.value || busyId.value) return
  busyId.value = list.listId
  try {
    const done = await favorites.addTo(track.value, list)
    if (done) ui.closePlaylistPicker()
  } finally {
    busyId.value = ''
  }
}

async function create(name: string) {
  if (createBusy.value) return
  createBusy.value = true
  try {
    const created = await favorites.createPlaylist(name)
    if (created) creating.value = false
  } finally {
    createBusy.value = false
  }
}

function toLogin() {
  ui.closePlaylistPicker()
  ui.openLoginDialog()
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && !creating.value) close()
}

watch(open, (v) => {
  if (!v) return
  busyId.value = ''
  creating.value = false
  if (account.loggedIn) void favorites.loadPlaylists()
})

onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div v-if="open && track" class="pp-mask" @click.self="close">
        <section class="pp-panel" role="dialog" aria-label="收藏到歌单">
          <header class="pp-head">
            <div class="pp-head-main">
              <CoverImage
                :seed="track.title"
                :alt="track.title"
                :src="track.coverUrl || null"
                rounded="sm"
              />
              <div class="pp-head-text">
                <p class="pp-title">收藏到歌单</p>
                <p class="pp-sub ellipsis">{{ track.title }} · {{ track.artist }}</p>
              </div>
            </div>
            <AppButton
              v-if="account.loggedIn"
              variant="secondary"
              size="sm"
              icon="plus"
              @click="creating = true"
            >
              新建
            </AppButton>
            <IconButton name="x" :size="16" title="关闭" @click="close" />
          </header>

          <div v-if="!account.loggedIn" class="pp-empty">
            <Icon name="user" :size="28" />
            <p>登录酷狗账号后才能收藏到歌单</p>
            <AppButton variant="primary" size="sm" @click="toLogin">去登录</AppButton>
          </div>

          <div v-else class="pp-list">
            <button
              v-for="list in favorites.orderedPlaylists"
              :key="list.listId"
              class="pp-item"
              :class="{ 'is-busy': busyId === list.listId }"
              type="button"
              @click="pick(list)"
            >
              <CoverImage
                :seed="list.name"
                :alt="list.name"
                :src="list.cover || null"
                rounded="sm"
              />
              <span class="pp-item-text">
                <span class="pp-name ellipsis">{{ list.name }}</span>
                <span class="pp-count num">{{ list.count }} 首</span>
              </span>
              <span v-if="list.listId === favorites.favoriteListId" class="pp-tag">
                <Icon name="heart-fill" :size="11" />
                我喜欢
              </span>
              <Icon
                v-else
                :name="busyId === list.listId ? 'disc' : 'plus'"
                :size="15"
                class="pp-add"
              />
            </button>
            <p v-if="!favorites.playlistsLoaded" class="pp-hint">正在读取账号歌单…</p>
            <p v-else-if="!favorites.playlists.length" class="pp-hint">账号里还没有歌单</p>
          </div>
        </section>
      </div>
    </Transition>
    <PromptDialog
      :open="creating"
      title="新建歌单"
      description="歌单会创建在酷狗账号里，换电脑登录也还在"
      placeholder="输入歌单名"
      confirm-text="创建"
      :busy="createBusy"
      @close="creating = false"
      @submit="create"
    />
  </Teleport>
</template>

<style scoped>
.pp-mask {
  position: fixed;
  inset: 0;
  z-index: 800;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(4, 5, 8, 0.55);
  backdrop-filter: blur(4px);
}
.pp-panel {
  width: min(420px, 92vw);
  max-height: min(560px, 82vh);
  display: flex;
  flex-direction: column;
  border-radius: var(--radius-lg);
  background: var(--glass);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}
.pp-head {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 16px 12px;
  border-bottom: 1px solid var(--border);
}
.pp-head-main {
  display: flex;
  align-items: center;
  gap: 11px;
  min-width: 0;
  flex: 1;
}
.pp-head-main :deep(.cover),
.pp-head-main :deep(img) {
  width: 42px;
  height: 42px;
}
.pp-head-text {
  min-width: 0;
}
.pp-title {
  font-size: 14px;
  font-weight: 600;
}
.pp-sub {
  margin-top: 3px;
  font-size: 11.5px;
  color: var(--text-3);
}
.pp-list {
  padding: 6px;
  overflow-y: auto;
}
.pp-item {
  display: flex;
  align-items: center;
  gap: 11px;
  width: 100%;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  text-align: left;
  transition: background-color var(--dur-fast) var(--ease);
}
.pp-item:hover {
  background: var(--surface-hover);
}
.pp-item.is-busy {
  opacity: 0.6;
}
.pp-item :deep(.cover),
.pp-item :deep(img) {
  width: 40px;
  height: 40px;
  flex: none;
}
.pp-item-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}
.pp-name {
  font-size: 13px;
  color: var(--text);
}
.pp-count {
  font-size: 10.5px;
  color: var(--text-3);
}
.pp-tag {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 20px;
  padding: 0 8px;
  border-radius: var(--radius-pill);
  background: rgba(255, 77, 106, 0.12);
  color: #ff4d6a;
  font-size: 10.5px;
  flex: none;
}
.pp-add {
  color: var(--text-3);
  flex: none;
}
.pp-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  padding: 36px 20px;
  color: var(--text-3);
  font-size: 12.5px;
}
.pp-hint {
  padding: 18px 12px;
  font-size: 12px;
  color: var(--text-3);
  text-align: center;
}
</style>

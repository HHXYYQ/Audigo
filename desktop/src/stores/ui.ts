import { ref } from 'vue'
import { defineStore } from 'pinia'
import type { Track } from '@/api/types'

export type RightTab = 'queue' | 'lyrics'
export type ToastKind = 'info' | 'success' | 'error'

export interface Toast {
  id: number
  text: string
  kind: ToastKind
}

let toastSeq = 0

export const useUiStore = defineStore('ui', () => {
  const sidebarCollapsed = ref(false)
  const rightPanelOpen = ref(false)
  const rightTab = ref<RightTab>('queue')
  const toasts = ref<Toast[]>([])
  const immersive = ref(false)
  /** 「收藏到歌单」弹层要收藏的那首歌，null 表示关闭 */
  const playlistPickerTrack = ref<Track | null>(null)
  /** 登录弹窗；未登录时点标题栏「登录」直接打开，不跳账号页 */
  const loginDialogOpen = ref(false)
  /** 「歌曲信息 / 更多版本」弹窗 */
  const songInfoTrack = ref<Track | null>(null)

  function openLoginDialog() {
    loginDialogOpen.value = true
  }

  function closeLoginDialog() {
    loginDialogOpen.value = false
  }

  function openPlaylistPicker(track: Track) {
    playlistPickerTrack.value = track
  }

  function closePlaylistPicker() {
    playlistPickerTrack.value = null
  }

  function openSongInfo(track: Track) {
    songInfoTrack.value = track
  }

  function closeSongInfo() {
    songInfoTrack.value = null
  }

  function toggleRightPanel(tab?: RightTab) {
    if (tab) {
      if (rightPanelOpen.value && rightTab.value === tab) {
        rightPanelOpen.value = false
      } else {
        rightTab.value = tab
        rightPanelOpen.value = true
      }
      return
    }
    rightPanelOpen.value = !rightPanelOpen.value
  }

  function toast(text: string, kind: ToastKind = 'info') {
    const item: Toast = { id: ++toastSeq, text, kind }
    toasts.value = [...toasts.value, item]
    window.setTimeout(() => {
      toasts.value = toasts.value.filter((t) => t.id !== item.id)
    }, 2600)
  }

  return {
    sidebarCollapsed,
    rightPanelOpen,
    rightTab,
    toasts,
    immersive,
    playlistPickerTrack,
    loginDialogOpen,
    songInfoTrack,
    openPlaylistPicker,
    closePlaylistPicker,
    openSongInfo,
    closeSongInfo,
    openLoginDialog,
    closeLoginDialog,
    toggleRightPanel,
    toast,
  }
})

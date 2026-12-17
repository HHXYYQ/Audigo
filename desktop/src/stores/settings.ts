import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import { defaultSettings, type AppSettings } from '@/api/types'
import { useUiStore } from './ui'

export const useSettingsStore = defineStore('settings', () => {
  const settings = ref<AppSettings>({ ...defaultSettings })
  const loaded = ref(false)

  const isDark = computed(() => {
    if (settings.value.theme === 'system') {
      return window.matchMedia('(prefers-color-scheme: dark)').matches
    }
    return settings.value.theme === 'dark'
  })

  function applyTheme() {
    document.documentElement.dataset.theme = isDark.value ? 'dark' : 'light'
  }

  async function load() {
    // 窗口可能在 Rust 的 setup 完成前就开始执行 JS，热启动/最小化启动时
    // load_settings 会短暂失败。重试几次，避免把设置悄悄回落到默认值。
    for (let attempt = 0; attempt < 3; attempt++) {
      try {
        settings.value = await api.loadSettings()
        loaded.value = true
        applyTheme()
        return
      } catch {
        if (attempt < 2) await new Promise((resolve) => window.setTimeout(resolve, 180))
      }
    }
    settings.value = { ...defaultSettings }
    loaded.value = true
    applyTheme()
  }

  async function persist() {
    applyTheme()
    await api.saveSettings(settings.value)
  }

  /** fire-and-forget 的持久化：失败要让用户知道，否则下次启动会静默回退 */
  function persistQuietly() {
    void persist().catch((e) => {
      useUiStore().toast(`设置保存失败：${e}`, 'error')
    })
  }

  function setTheme(theme: AppSettings['theme']) {
    settings.value.theme = theme
    persistQuietly()
  }

  async function addMusicFolder() {
    const dir = await api.pickFolder()
    if (!dir) return null
    if (!settings.value.musicDirs.includes(dir)) {
      settings.value.musicDirs.push(dir)
      await persist()
    }
    return dir
  }

  function removeMusicFolder(dir: string) {
    settings.value.musicDirs = settings.value.musicDirs.filter((d) => d !== dir)
    persistQuietly()
  }

  /** 开关歌词窗口（桌面/任务栏二选一）：写入设置（本地持久化）并同步 Rust 侧窗口，失败回滚 UI 状态 */
  async function setLyricsWindow(mode: 'desktop' | 'taskbar', open: boolean) {
    const showDesktop = mode === 'desktop' && open
    const showTaskbar = mode === 'taskbar' && open
    const prevDesktop = settings.value.showDesktopLyrics
    const prevTaskbar = settings.value.showTaskbarLyrics
    settings.value.showDesktopLyrics = showDesktop
    settings.value.showTaskbarLyrics = showTaskbar
    try {
      await persist()
      await api.setDesktopLyrics(showDesktop)
      await api.setTaskbarLyrics(showTaskbar)
    } catch (e) {
      settings.value.showDesktopLyrics = prevDesktop
      settings.value.showTaskbarLyrics = prevTaskbar
      throw e
    }
  }

  return {
    settings,
    loaded,
    isDark,
    load,
    applyTheme,
    persist,
    setTheme,
    addMusicFolder,
    removeMusicFolder,
    setLyricsWindow,
  }
})

import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { getCurrentWindow } from '@tauri-apps/api/window'
import router from './router'
import App from './App.vue'
import './styles/base.css'
import { startAudioClock } from './composables/useAudioClock'
import { initApi } from './api'
import { usePlayerStore } from './stores/player'
import { useSettingsStore } from './stores/settings'
import { useLibraryStore } from './stores/library'

/** 浏览器预览时没有 Tauri 窗口对象 */
function windowLabel(): string {
  try {
    return getCurrentWindow().label
  } catch {
    return ''
  }
}

async function bootstrap() {
  await initApi()
  const app = createApp(App)
  app.use(createPinia())
  app.use(router)

  // 桌面歌词是第二个窗口，和主窗口共用同一份前端。
  // 靠窗口 label 切路由，而不是在 URL 上写 index.html#/overlay
  // （那串 hash 在 Windows 上会被编码成 %23 而 404）。
  if (windowLabel() === 'lyrics-overlay') {
    document.documentElement.dataset.overlay = '1'
    await router.replace('/overlay')
  } else if (windowLabel() === 'lyrics-taskbar') {
    document.documentElement.dataset.overlay = '1'
    document.documentElement.dataset.taskbar = '1'
    await router.replace('/taskbar')
  }

  const settings = useSettingsStore()
  try {
    await settings.load()

    const player = usePlayerStore()
    player.bindEvents()
    await player.sync()
    if (!player.state.volume) player.state.volume = settings.settings.volume
  } catch (err) {
    // 初始化某个命令失败（比如音频设备被占用）不该让整个窗口停在空白
    console.error('初始化失败', err)
  }

  const library = useLibraryStore()
  library.bindProgress()

  startAudioClock()
  app.mount('#app')
}

void bootstrap()

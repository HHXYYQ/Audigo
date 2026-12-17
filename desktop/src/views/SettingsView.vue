<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api } from '@/api'
import type { AppSettings, AudioDevice } from '@/api/types'
import { useSettingsStore } from '@/stores/settings'
import { useLibraryStore } from '@/stores/library'
import { usePlayerStore } from '@/stores/player'
import { useUiStore } from '@/stores/ui'
import Icon from '@/components/base/Icon.vue'
import IconButton from '@/components/base/IconButton.vue'
import Slider from '@/components/base/Slider.vue'
import PageView from '@/components/base/PageView.vue'
import PageHeader from '@/components/base/PageHeader.vue'
import AppButton from '@/components/base/AppButton.vue'
import SegmentedControl from '@/components/base/SegmentedControl.vue'
import ToggleSwitch from '@/components/base/ToggleSwitch.vue'

const settings = useSettingsStore()
const library = useLibraryStore()
const player = usePlayerStore()
const ui = useUiStore()

const devices = ref<AudioDevice[]>([])
const scanning = ref(false)
const downloadDir = ref('')
const cacheInfo = ref({ audioBytes: 0, mvBytes: 0, totalBytes: 0 })
const clearingCache = ref(false)

const themes = [
  { value: 'dark', label: '深色' },
  { value: 'light', label: '浅色' },
  { value: 'system', label: '跟随系统' },
] as const

const qualities = [
  { value: 'flac', label: '无损优先' },
  { value: '320', label: '320K 优先' },
  { value: '128', label: '128K' },
] as const

const cacheLimits = [128, 256, 512, 1024, 2048]

async function addFolder() {
  const dir = await settings.addMusicFolder()
  if (dir) ui.toast(`已添加 ${dir}`, 'success')
}

async function rescan() {
  if (scanning.value) return
  scanning.value = true
  try {
    await library.scan(settings.settings.musicDirs)
    ui.toast(`扫描完成，共 ${library.total} 首`, 'success')
  } finally {
    scanning.value = false
  }
}

async function onDevice(id: string) {
  settings.settings.outputDevice = id
  await settings.persist()
  try {
    await api.setAudioDevice(id)
    ui.toast('输出设备已切换', 'success')
  } catch {
    ui.toast('切换失败，已回退默认设备', 'error')
  }
}

async function onTheme(value: string) {
  if (!['dark', 'light', 'system'].includes(value)) return
  settings.setTheme(value as AppSettings['theme'])
}

function onSidebarCollapsed(value: boolean) {
  ui.sidebarCollapsed = value
}

async function onQuality(value: string) {
  if (!['flac', '320', '128'].includes(value)) return
  settings.settings.preferredQuality = value as AppSettings['preferredQuality']
  await settings.persist()
  const label = qualities.find((q) => q.value === value)?.label ?? value
  ui.toast(`在线音质已设为「${label}」`, 'success')
}

async function toggleAutoNext(value: boolean) {
  settings.settings.autoNext = value
  await settings.persist()
  ui.toast(value ? '一首播完会自动切下一首' : '一首播完会停住，不自动切歌', 'success')
}

async function toggleCache(value: boolean) {
  settings.settings.cacheEnabled = value
  await settings.persist()
  ui.toast(value ? '在线播放会边听边缓存' : '已关闭新的播放缓存', 'success')
}

async function onCacheLimit(value: string) {
  const mb = Number(value)
  if (!Number.isFinite(mb) || mb < 16) return
  settings.settings.cacheLimitMb = mb
  await settings.persist()
  ui.toast(`缓存上限已设为 ${mb} MB`, 'success')
}

async function refreshCache() {
  try {
    cacheInfo.value = await api.cacheInfo()
  } catch {
    /* 浏览器预览/后端异常时保持 0 */
  }
}

async function clearCache() {
  if (clearingCache.value) return
  clearingCache.value = true
  try {
    const freed = await api.clearCache()
    await refreshCache()
    ui.toast(`已清理 ${fmtBytes(freed)} 缓存`, 'success')
  } catch (e) {
    ui.toast(`清理失败：${e}`, 'error')
  } finally {
    clearingCache.value = false
  }
}

async function pickDownloadDir() {
  const dir = await api.pickFolder()
  if (!dir) return
  settings.settings.downloadDir = dir
  await settings.persist()
  downloadDir.value = await api.downloadsDir()
  ui.toast('下载目录已切换，只影响之后的新下载', 'success')
}

async function useDefaultDownloadDir() {
  settings.settings.downloadDir = ''
  await settings.persist()
  downloadDir.value = await api.downloadsDir()
  ui.toast('已恢复默认下载目录', 'success')
}

async function openDownloadDir() {
  try {
    await api.openDownloadsDir()
  } catch (e) {
    ui.toast(`打不开下载目录：${e}`, 'error')
  }
}

function fmtBytes(bytes: number): string {
  if (!bytes) return '0 MB'
  const mb = bytes / 1024 / 1024
  return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${mb.toFixed(1)} MB`
}

async function toggleDesktopLyrics(value: boolean) {
  try {
    await settings.setLyricsWindow('desktop', value)
    ui.toast(value ? '已切换到桌面歌词' : '歌词窗口已关闭', 'success')
  } catch {
    ui.toast('歌词窗口需要在 Tauri 环境使用', 'info')
  }
}

async function toggleTaskbarLyrics(value: boolean) {
  try {
    await settings.setLyricsWindow('taskbar', value)
    ui.toast(value ? '已切换到任务栏歌词' : '歌词窗口已关闭', 'success')
  } catch {
    ui.toast('歌词窗口需要在 Tauri 环境使用', 'info')
  }
}

async function onCloseAction(value: string) {
  if (!['ask', 'minimize', 'exit'].includes(value)) return
  settings.settings.closeAction = value as AppSettings['closeAction']
  await settings.persist()
  const text =
    value === 'minimize'
      ? '关闭窗口时会最小化到托盘'
      : value === 'exit'
        ? '关闭窗口时会直接退出'
        : '关闭窗口时会先询问'
  ui.toast(text, 'success')
}

async function toggleStartMinimized(value: boolean) {
  settings.settings.startMinimized = value
  await settings.persist()
  ui.toast(value ? '下次启动会最小化到托盘' : '下次启动会正常显示', 'success')
}

function onVolume(v: number) {
  void player.setVolume(v)
  settings.settings.volume = v
  void settings.persist()
}

onMounted(async () => {
  try {
    devices.value = await api.audioDevices()
  } catch {
    devices.value = [{ id: 'auto', description: '系统默认输出' }]
  }
  try {
    downloadDir.value = await api.downloadsDir()
  } catch {
    downloadDir.value = settings.settings.downloadDir || '默认目录'
  }
  await refreshCache()
})
</script>

<template>
  <PageView narrow>
    <PageHeader title="设置" description="所有改动即时生效并保存在本地" />

    <div class="st-body">
      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="sun" :size="13" /></span>
          外观
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>主题</p>
            <span>深色更接近酷狗概念版的观感</span>
          </div>
          <SegmentedControl
            :model-value="settings.settings.theme"
            :items="themes"
            @change="onTheme"
          />
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>收起侧边栏</p>
            <span>收起后只保留图标；需要展开时回到这里关闭</span>
          </div>
          <ToggleSwitch
            label="收起侧边栏"
            :model-value="ui.sidebarCollapsed"
            @update:model-value="onSidebarCollapsed"
          />
        </div>
      </section>

      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="library" :size="13" /></span>
          音乐库
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>音乐文件夹</p>
            <span>扫描后写入本地索引，支持增量更新</span>
          </div>
          <div class="st-actions">
            <AppButton variant="secondary" size="sm" icon="plus" @click="addFolder">
              添加
            </AppButton>
            <AppButton
              variant="secondary"
              size="sm"
              icon="refresh"
              :loading="scanning"
              @click="rescan"
            >
              {{ scanning ? '扫描中…' : '重新扫描' }}
            </AppButton>
          </div>
        </div>
        <ul v-if="settings.settings.musicDirs.length" class="dir-list">
          <li v-for="dir in settings.settings.musicDirs" :key="dir" class="dir-item">
            <Icon name="folder" :size="15" />
            <span class="ellipsis">{{ dir }}</span>
            <IconButton
              dense
              name="x"
              :size="13"
              title="移除文件夹"
              @click="settings.removeMusicFolder(dir)"
            />
          </li>
        </ul>
        <p v-else class="st-hint">还没有添加文件夹</p>
      </section>

      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="volume" :size="13" /></span>
          音频
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>在线音质</p>
            <span>优先取更高音质，取不到会自动向下降级</span>
          </div>
          <SegmentedControl
            :model-value="settings.settings.preferredQuality"
            :items="qualities"
            @change="onQuality"
          />
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>自动下一首</p>
            <span>关闭后一首播完会停住；单曲循环仍然生效</span>
          </div>
          <ToggleSwitch
            label="自动下一首"
            :model-value="settings.settings.autoNext"
            @update:model-value="toggleAutoNext"
          />
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>输出设备</p>
            <span>选择 WASAPI 独占可绕过系统混音</span>
          </div>
          <select
            class="select"
            :value="settings.settings.outputDevice ?? 'auto'"
            @change="onDevice(($event.target as HTMLSelectElement).value)"
          >
            <option v-for="d in devices" :key="d.id" :value="d.id">{{ d.description }}</option>
          </select>
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>音量</p>
            <span>与播放器保持一致</span>
          </div>
          <div class="st-slider">
            <Slider :model-value="settings.settings.volume" :min="0" :max="100" @change="onVolume" />
            <span class="st-num num">{{ settings.settings.volume }}</span>
          </div>
        </div>
      </section>

      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="download" :size="13" /></span>
          下载
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>下载目录</p>
            <span class="st-path" :title="downloadDir">{{ downloadDir || '默认目录' }}</span>
          </div>
          <div class="st-actions">
            <AppButton variant="secondary" size="sm" icon="folder-open" @click="openDownloadDir">
              打开
            </AppButton>
            <AppButton variant="secondary" size="sm" @click="pickDownloadDir">
              选择目录
            </AppButton>
            <AppButton
              v-if="settings.settings.downloadDir"
              variant="secondary"
              size="sm"
              @click="useDefaultDownloadDir"
            >
              恢复默认
            </AppButton>
          </div>
        </div>
        <p class="st-hint">只影响之后的新下载，已有文件不会移动。</p>
      </section>

      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="clock" :size="13" /></span>
          缓存
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>在线播放缓存</p>
            <span>边听边缓存，完整听完后下次直接从本地读</span>
          </div>
          <ToggleSwitch
            label="在线播放缓存"
            :model-value="settings.settings.cacheEnabled"
            @update:model-value="toggleCache"
          />
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>音频缓存上限</p>
            <span>超出后按文件时间淘汰最旧的音频缓存；MV 缓存可一起手动清空</span>
          </div>
          <select
            class="select"
            :value="String(settings.settings.cacheLimitMb)"
            @change="onCacheLimit(($event.target as HTMLSelectElement).value)"
          >
            <option v-for="mb in cacheLimits" :key="mb" :value="String(mb)">{{ mb }} MB</option>
          </select>
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>缓存占用</p>
            <span>
              {{ fmtBytes(cacheInfo.totalBytes) }} · 音频 {{ fmtBytes(cacheInfo.audioBytes) }} ·
              MV {{ fmtBytes(cacheInfo.mvBytes) }}
            </span>
          </div>
          <AppButton
            variant="secondary"
            size="sm"
            icon="trash"
            :loading="clearingCache"
            @click="clearCache"
          >
            {{ clearingCache ? '清理中…' : '清空缓存' }}
          </AppButton>
        </div>
      </section>

      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="settings" :size="13" /></span>
          系统
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>关闭窗口时</p>
            <span>点标题栏 X 时的行为；最小化后从托盘图标恢复</span>
          </div>
          <select
            class="select"
            :value="settings.settings.closeAction"
            @change="onCloseAction(($event.target as HTMLSelectElement).value)"
          >
            <option value="ask">每次询问</option>
            <option value="minimize">最小化到系统托盘</option>
            <option value="exit">直接退出</option>
          </select>
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>启动时最小化</p>
            <span>下次启动生效，不弹出主窗口，只留托盘图标</span>
          </div>
          <ToggleSwitch
            label="启动时最小化"
            :model-value="settings.settings.startMinimized"
            @update:model-value="toggleStartMinimized"
          />
        </div>
      </section>

      <section class="st-card">
        <h2 class="st-section">
          <span class="st-sec-icon"><Icon name="lyrics" :size="13" /></span>
          歌词
        </h2>
        <div class="st-row">
          <div class="st-label">
            <p>桌面歌词</p>
            <span>与任务栏歌词二选一；开启会自动关闭另一个</span>
          </div>
          <ToggleSwitch
            label="桌面歌词"
            :model-value="settings.settings.showDesktopLyrics"
            @update:model-value="toggleDesktopLyrics"
          />
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>任务栏歌词</p>
            <span>贴在任务栏上方的一条歌词，鼠标穿透，不挡任务栏操作</span>
          </div>
          <ToggleSwitch
            label="任务栏歌词"
            :model-value="settings.settings.showTaskbarLyrics"
            @update:model-value="toggleTaskbarLyrics"
          />
        </div>
        <div class="st-row">
          <div class="st-label">
            <p>歌词字号</p>
            <span>桌面歌词窗口使用</span>
          </div>
          <div class="st-slider">
            <Slider
              v-model="settings.settings.lyricFontSize"
              :min="20"
              :max="72"
              @change="settings.persist()"
            />
            <span class="st-num num">{{ settings.settings.lyricFontSize }}</span>
          </div>
        </div>
      </section>
    </div>
  </PageView>
</template>

<style scoped>
.st-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.st-card {
  position: relative;
  padding: 12px 16px;
  border-radius: var(--radius-lg);
  background: var(--surface);
  border: 1px solid var(--border);
  overflow: hidden;
  transition:
    border-color var(--dur) var(--ease),
    box-shadow var(--dur) var(--ease),
    transform var(--dur) var(--ease);
}
.st-card::before {
  content: '';
  position: absolute;
  inset: 0 0 auto;
  height: 48px;
  background: linear-gradient(180deg, rgba(255, 255, 255, 0.03), transparent);
  pointer-events: none;
}
.st-card:hover {
  border-color: var(--border-strong, var(--border));
  box-shadow: 0 8px 28px rgba(0, 0, 0, 0.16);
  transform: translateY(-1px);
}
.st-section {
  position: relative;
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-2);
  margin-bottom: 4px;
  letter-spacing: 0.4px;
}
.st-sec-icon {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: 7px;
  background: var(--brand-soft);
  color: var(--brand);
  flex: none;
}
.st-row {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  padding: 7px 0;
}
.st-row + .st-row {
  background: linear-gradient(90deg, var(--border) 0%, transparent 82%) no-repeat top /
    100% 1px;
}
.st-label p {
  font-size: 13px;
  font-weight: 500;
}
.st-label span {
  display: block;
  margin-top: 1px;
  font-size: 11px;
  color: var(--text-3);
}
.st-path {
  max-width: 420px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.st-actions {
  display: flex;
  gap: 8px;
}
.dir-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-top: 4px;
}
.dir-item {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 28px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  background: var(--surface-2);
  font-size: 12px;
  color: var(--text-2);
  transition:
    background-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease);
}
.dir-item:hover {
  background: var(--surface-hover);
  color: var(--text);
}
.dir-item :deep(svg) {
  color: var(--brand);
}
.dir-item span {
  flex: 1;
  min-width: 0;
}
.st-hint {
  font-size: 12px;
  color: var(--text-3);
}
.select {
  height: 30px;
  max-width: 320px;
  padding: 0 30px 0 10px;
  border-radius: var(--radius-sm);
  background-color: var(--surface-2);
  border: 1px solid var(--border);
  color: var(--text);
  font-size: 12px;
  outline: none;
  cursor: pointer;
  appearance: none;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%23888' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M6 9l6 6 6-6'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 9px center;
  transition:
    border-color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease),
    box-shadow var(--dur-fast) var(--ease);
}
.select:hover {
  border-color: var(--border-strong, var(--border));
  background-color: var(--surface-3);
}
.select:focus {
  border-color: var(--brand);
  box-shadow: 0 0 0 3px var(--brand-soft);
}
.st-slider {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 220px;
}
.st-num {
  width: 26px;
  font-size: 11px;
  color: var(--text-3);
  text-align: right;
}
</style>

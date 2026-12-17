<script setup lang="ts">
import { computed, ref } from 'vue'
import CoverImage from '@/components/base/CoverImage.vue'
import EmptyState from '@/components/base/EmptyState.vue'
import AppButton from '@/components/base/AppButton.vue'
import IconButton from '@/components/base/IconButton.vue'
import { api } from '@/api'
import { useDownloadsStore } from '@/stores/downloads'
import { useUiStore } from '@/stores/ui'

const downloads = useDownloadsStore()
const ui = useUiStore()

const rows = computed(() => {
  const list = [...downloads.items]
  for (const p of Object.values(downloads.progress)) {
    if (p.status === 'downloading' && !list.some((d) => d.hash === p.hash)) {
      list.unshift({
        hash: p.hash,
        albumAudioId: '',
        title: p.title,
        artist: '',
        album: '',
        durationMs: 0,
        coverUrl: '',
        path: '',
        quality: '',
        bitrate: 0,
        sizeBytes: p.received,
        createdAt: Date.now(),
      })
    }
  }
  return list
})

function percent(hash: string): number {
  const p = downloads.progress[hash]
  if (!p || !p.total) return p?.status === 'done' ? 100 : 0
  return Math.min(100, Math.round((p.received / p.total) * 100))
}

function fmtSize(bytes: number): string {
  if (!bytes) return '—'
  const mb = bytes / 1024 / 1024
  return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${mb.toFixed(1)} MB`
}

function fmtDate(ts: number): string {
  const d = new Date(ts)
  return `${d.getMonth() + 1}月${d.getDate()}日`
}

const totalSize = computed(() => rows.value.reduce((sum, row) => sum + row.sizeBytes, 0))

const clearArmed = ref(false)
let clearTimer: number | null = null

async function openDir() {
  try {
    await api.openDownloadsDir()
  } catch (e) {
    ui.toast(`打不开下载目录：${e}`, 'error')
  }
}

async function askClear() {
  if (downloads.downloading.length) {
    ui.toast('还有下载任务在进行，等下载完再清空', 'info')
    return
  }
  if (!clearArmed.value) {
    clearArmed.value = true
    ui.toast('再点一次「确认清空」会删除全部下载文件', 'info')
    if (clearTimer) window.clearTimeout(clearTimer)
    clearTimer = window.setTimeout(() => {
      clearArmed.value = false
      clearTimer = null
    }, 4000)
    return
  }
  if (clearTimer) window.clearTimeout(clearTimer)
  clearTimer = null
  clearArmed.value = false
  try {
    const result = await downloads.clearAll()
    ui.toast(`已清空 ${result.removed} 首，释放 ${fmtSize(result.freedBytes)}`, 'success')
  } catch (e) {
    ui.toast(`清空失败：${e}`, 'error')
  }
}

async function remove(hash: string) {
  await downloads.remove(hash)
  ui.toast('已删除下载文件', 'success')
}

async function reveal(path: string) {
  try {
    await api.revealFile(path)
  } catch (e) {
    ui.toast(`打不开文件夹：${e}`, 'error')
  }
}
</script>

<template>
  <div class="dl-list">
    <EmptyState
      v-if="!downloads.loading && !rows.length"
      icon="download"
      title="还没有下载"
      description="在歌曲右键菜单里选「下载到本地」，下载完就能离线播放"
    />
    <template v-else>
      <div class="dl-toolbar">
        <span>共 {{ rows.length }} 首 · {{ fmtSize(totalSize) }}</span>
        <div class="dl-tools">
          <AppButton variant="secondary" size="sm" icon="folder-open" @click="openDir">
            打开目录
          </AppButton>
          <AppButton
            :variant="clearArmed ? 'soft' : 'secondary'"
            size="sm"
            icon="trash"
            :disabled="!!downloads.downloading.length"
            @click="askClear"
          >
            {{ clearArmed ? '确认清空' : '清空全部' }}
          </AppButton>
        </div>
      </div>
      <div class="dl-head">
        <span>歌曲</span>
        <span>大小</span>
        <span>时间</span>
        <span />
      </div>
      <div v-for="row in rows" :key="row.hash" class="dl-row">
        <div class="dl-main">
          <div class="dl-cover">
            <CoverImage :seed="row.title" :src="row.coverUrl || null" :alt="row.title" rounded="sm" />
          </div>
          <div class="dl-text">
            <p class="dl-title ellipsis">{{ row.title }}</p>
            <p class="dl-sub ellipsis">
              {{ row.artist || '正在下载' }}<template v-if="row.album"> · {{ row.album }}</template>
            </p>
            <div
              v-if="downloads.progress[row.hash]?.status === 'downloading'"
              class="dl-progress"
            >
              <span class="dl-bar">
                <i :style="{ width: `${percent(row.hash)}%` }" />
              </span>
              <span class="dl-pct">
                {{ percent(row.hash) }}% · {{ fmtSize(downloads.progress[row.hash].received) }}
              </span>
            </div>
          </div>
        </div>
        <span class="dl-size num">{{ fmtSize(row.sizeBytes) }}</span>
        <span class="dl-date">{{ row.createdAt ? fmtDate(row.createdAt) : '—' }}</span>
        <div class="dl-actions">
          <IconButton
            v-if="row.path"
            name="folder-open"
            :size="15"
            title="在文件夹中显示"
            @click="reveal(row.path)"
          />
          <IconButton
            v-if="row.path"
            name="play"
            :size="15"
            title="播放"
            @click="downloads.play(row)"
          />
          <IconButton name="trash" :size="15" title="删除" @click="remove(row.hash)" />
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.dl-list {
  padding: 4px 4px 24px;
}
.dl-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 4px 12px 10px;
  font-size: 12px;
  color: var(--text-3);
}
.dl-tools {
  display: flex;
  gap: 8px;
}
.dl-head,
.dl-row {
  display: grid;
  grid-template-columns: minmax(240px, 1fr) 90px 80px 118px;
  align-items: center;
  gap: 14px;
  padding: 0 12px;
}
.dl-head {
  height: 34px;
  font-size: 11.5px;
  color: var(--text-3);
  border-bottom: 1px solid var(--border);
}
.dl-row {
  min-height: 62px;
  border-radius: var(--radius-sm);
}
.dl-row:hover {
  background: var(--surface-hover);
}
.dl-main {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 8px 0;
}
.dl-cover {
  width: 44px;
  height: 44px;
  flex: none;
}
.dl-text {
  min-width: 0;
  flex: 1;
}
.dl-title {
  font-size: 13.5px;
}
.dl-sub {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--text-3);
}
.dl-progress {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
}
.dl-bar {
  flex: 1;
  height: 3px;
  border-radius: 2px;
  background: var(--surface-3);
  overflow: hidden;
}
.dl-bar i {
  display: block;
  height: 100%;
  background: var(--brand);
  transition: width 0.3s linear;
}
.dl-pct {
  font-size: 10.5px;
  color: var(--brand);
  font-family: var(--font-num);
  white-space: nowrap;
}
.dl-size,
.dl-date {
  font-size: 11.5px;
  color: var(--text-3);
}
.dl-actions {
  display: flex;
  justify-content: flex-end;
  gap: 4px;
}
</style>

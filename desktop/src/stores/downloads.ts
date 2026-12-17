import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { DownloadItem, DownloadProgress, Track } from '@/api/types'
import { usePlayerStore } from './player'
import { useUiStore } from './ui'

/** 下载队列：完成后落库，进度只在内存里。 */
export const useDownloadsStore = defineStore('downloads', () => {
  const items = ref<DownloadItem[]>([])
  const progress = ref<Record<string, DownloadProgress>>({})
  const loading = ref(false)
  const batch = ref<{
    active: boolean
    done: number
    total: number
    failed: number
    existing: number
    lastError: string
  } | null>(null)
  let bound = false

  const downloading = computed(() =>
    Object.values(progress.value).filter((p) => p.status === 'downloading'),
  )

  async function load() {
    loading.value = true
    try {
      items.value = await api.downloadsList()
    } finally {
      loading.value = false
    }
  }

  async function ensureBound() {
    if (bound) return
    bound = true
    await api.onDownloadProgress((p) => {
      const prev = progress.value[p.hash]
      progress.value = { ...progress.value, [p.hash]: p }
      if (p.status === 'done') {
        void load()
        // 保留一会儿完成态，让 UI 能看到 100%
        window.setTimeout(() => {
          const next = { ...progress.value }
          delete next[p.hash]
          progress.value = next
        }, 2500)
      } else if (p.status === 'error') {
        if (batch.value?.active) {
          batch.value.lastError = p.error
        } else {
          useUiStore().toast(`「${p.title}」下载失败：${p.error}`, 'error')
        }
        window.setTimeout(() => {
          const next = { ...progress.value }
          delete next[p.hash]
          progress.value = next
        }, 4000)
      } else if (!prev || prev.status !== 'downloading') {
        if (!batch.value?.active) useUiStore().toast(`开始下载「${p.title}」`, 'info')
      }
    })
  }

  async function download(track: Track) {
    if (track.source !== 'kugou') {
      useUiStore().toast('只有在线歌曲可以下载', 'info')
      return
    }
    try {
      await ensureBound()
      const item = await api.kugouDownload(track.id)
      if (item.path) {
        // 已存在
        if (!items.value.some((d) => d.hash === item.hash)) items.value = [item, ...items.value]
        useUiStore().toast('这首歌已经在下载列表里了', 'info')
      }
    } catch (e) {
      useUiStore().toast(`下载失败：${e}`, 'error')
    }
  }

  async function remove(hash: string) {
    await api.downloadDelete(hash)
    items.value = items.value.filter((d) => d.hash !== hash)
  }

  async function clearAll(): Promise<{ removed: number; freedBytes: number }> {
    const result = await api.clearDownloads()
    items.value = []
    progress.value = {}
    return result
  }

  /** 等一首下载结束：事件优先，列表轮询兜底。 */
  async function waitDownload(track: Track): Promise<'done' | 'existing' | 'failed' | 'timeout'> {
    await ensureBound()
    const item = await api.kugouDownload(track.id)
    if (item.path) {
      if (!items.value.some((d) => d.hash === item.hash)) items.value = [item, ...items.value]
      return 'existing'
    }
    const started = Date.now()
    let lastListCheck = 0
    while (Date.now() - started < 180_000) {
      const p = progress.value[track.hash ?? '']
      if (p?.status === 'done') return 'done'
      if (p?.status === 'error') return 'failed'
      if (Date.now() - lastListCheck > 4000) {
        lastListCheck = Date.now()
        try {
          const rows = await api.downloadsList()
          if (rows.some((r) => r.hash === track.hash)) {
            items.value = rows
            return 'done'
          }
        } catch {
          // 列表查询失败不打断下载等待
        }
      }
      await sleep(700)
    }
    return 'timeout'
  }

  /** 收藏页批量下载：两路并发，避免一次把接口打满。 */
  async function batchDownload(tracks: Track[]) {
    const seen = new Set<string>()
    const targets = tracks.filter((t) => {
      if (t.source !== 'kugou' || !t.hash || seen.has(t.hash)) return false
      if (items.value.some((d) => d.hash === t.hash)) return false
      if (progress.value[t.hash]?.status === 'downloading') return false
      seen.add(t.hash)
      return true
    })
    const result = { total: targets.length, done: 0, existing: 0, failed: 0, lastError: '' }
    batch.value = {
      active: true,
      done: 0,
      total: targets.length,
      failed: 0,
      existing: 0,
      lastError: '',
    }
    if (!targets.length) {
      batch.value.active = false
      return result
    }

    let cursor = 0
    async function worker() {
      while (cursor < targets.length) {
        const track = targets[cursor++]
        let status: Awaited<ReturnType<typeof waitDownload>>
        try {
          status = await waitDownload(track)
        } catch {
          status = 'failed'
        }
        if (status === 'done') result.done += 1
        else if (status === 'existing') result.existing += 1
        else result.failed += 1
        if (batch.value) {
          batch.value.done += 1
          batch.value.failed = result.failed
          batch.value.existing = result.existing
        }
      }
    }

    await Promise.all([worker(), worker()])
    result.lastError = batch.value?.lastError ?? ''
    if (batch.value) batch.value.active = false
    return result
  }

  async function play(item: DownloadItem) {
    const track: Track = {
      id: -Math.abs(hashCode(item.hash)) - 1,
      path: item.path,
      title: item.title,
      artist: item.artist,
      album: item.album,
      durationMs: item.durationMs,
      format: item.quality || '本地',
      sampleRate: null,
      bitDepth: null,
      bitrate: item.bitrate,
      coverHash: null,
      coverUrl: item.coverUrl,
      addedAt: item.createdAt,
      playCount: 0,
      source: 'local',
    }
    await usePlayerStore().playAt([track], 0)
  }

  return {
    items,
    progress,
    loading,
    downloading,
    batch,
    load,
    ensureBound,
    download,
    batchDownload,
    remove,
    clearAll,
    play,
  }
})

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms))
}

function hashCode(text: string): number {
  let h = 0
  for (let i = 0; i < text.length; i++) h = (h * 31 + text.charCodeAt(i)) | 0
  return h
}

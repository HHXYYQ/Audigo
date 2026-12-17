import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { LyricDoc, LyricLine } from '@/api/types'
import { useAudioClock } from '@/composables/useAudioClock'
import { activeLineIndex, findNext } from '@/utils/lyricTiming'

export const useLyricsStore = defineStore('lyrics', () => {
  const doc = ref<LyricDoc | null>(null)
  const trackId = ref<number | null>(null)
  const loading = ref(false)
  const { position } = useAudioClock()

  const activeIndex = computed(() => {
    const lines = doc.value?.lines
    return lines ? activeLineIndex(lines, position.value) : -1
  })

  /** 高亮行；处于间奏空档时为 -1（UI 不高亮），滚动则定位到即将开始的那一句 */
  const focusIndex = computed(() => {
    const lines = doc.value?.lines
    if (!lines || lines.length === 0) return -1
    if (activeIndex.value >= 0) return activeIndex.value
    return findNext(lines, position.value)
  })

  const activeLine = computed<LyricLine | null>(() =>
    activeIndex.value >= 0 ? (doc.value?.lines[activeIndex.value] ?? null) : null,
  )

  const hasLyrics = computed(() => (doc.value?.lines.length ?? 0) > 0)

  /** 在线曲目是负数 id（见 Rust 侧 online_id），其余走本地 lrc */
  function isOnline(id: number): boolean {
    return id < 0
  }

  async function load(id: number, force = false, allowRetry = true) {
    // 只有确实拿到过文档才跳过；上次失败（doc 为空）时同一首重播也要能重新取
    if (!force && trackId.value === id && doc.value) return
    trackId.value = id
    loading.value = true
    // 先清空，避免切歌瞬间还显示上一首的歌词
    doc.value = null
    const target = id
    try {
      const next = isOnline(id) ? await api.kugouLyric(id) : await api.trackLyrics(id)
      // 请求回来时可能已经切到别的歌了，别把旧结果盖上去
      if (trackId.value === target) doc.value = next
    } catch {
      if (trackId.value === target) doc.value = null
    } finally {
      if (trackId.value === target) loading.value = false
    }
    // 启动恢复会话时歌词接口偶尔还没就绪，空结果再补一次，避免歌词窗停在「暂无歌词」
    if (!hasLyrics.value && trackId.value === target && allowRetry) {
      window.setTimeout(() => {
        if (trackId.value === target && !loading.value) void load(target, true, false)
      }, 1200)
    }
  }

  function reset() {
    doc.value = null
    trackId.value = null
  }

  return { doc, trackId, loading, activeIndex, focusIndex, activeLine, hasLyrics, load, reset }
})

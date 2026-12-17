import { ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { ScanProgress, SortKey, Track } from '@/api/types'

const PAGE = 400

export const useLibraryStore = defineStore('library', () => {
  const tracks = ref<Track[]>([])
  const total = ref(0)
  const loading = ref(false)
  const scanning = ref(false)
  const sort = ref<SortKey>('added')
  const progress = ref<ScanProgress | null>(null)
  const keyword = ref('')

  async function loadAll() {
    loading.value = true
    try {
      const first = await api.pageTracks(0, PAGE, sort.value)
      tracks.value = first.items
      total.value = first.total
      while (tracks.value.length < first.total) {
        const next = await api.pageTracks(tracks.value.length, PAGE, sort.value)
        if (next.items.length === 0) break
        tracks.value = tracks.value.concat(next.items)
      }
    } finally {
      loading.value = false
    }
  }

  async function setSort(next: SortKey) {
    sort.value = next
    await loadAll()
  }

  async function scan(dirs: string[]) {
    if (scanning.value || dirs.length === 0) return
    scanning.value = true
    progress.value = { phase: 'discover', done: 0, total: 0, added: 0 }
    try {
      await api.scanLibrary(dirs)
      await loadAll()
    } finally {
      scanning.value = false
      progress.value = null
    }
  }

  async function search(kw: string): Promise<Track[]> {
    keyword.value = kw
    if (!kw.trim()) return []
    return api.searchLocal(kw, 100)
  }

  function bindProgress() {
    void api.onScanProgress((p) => {
      progress.value = p
    })
  }

  return {
    tracks,
    total,
    loading,
    scanning,
    sort,
    progress,
    keyword,
    loadAll,
    setSort,
    scan,
    search,
    bindProgress,
  }
})

import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { KugouPlaylist, Track } from '@/api/types'
import { useAccountStore } from './account'
import { useUiStore } from './ui'

const PAGE_SIZE = 100

/**
 * 账号「我喜欢」+ 云歌单。收藏是写到酷狗账号里的，换电脑登录同一账号也在。
 *
 * 红心状态按 hash 存（在线曲目 id 每次会话都重新分配，不能当身份用）。
 */
export const useFavoritesStore = defineStore('favorites', () => {
  const hashes = ref<Set<string>>(new Set())
  const tracks = ref<Track[]>([])
  const total = ref(0)
  const loading = ref(false)
  const loaded = ref(false)
  const page = ref(1)

  /** 账号里的云歌单（收藏目标） */
  const playlists = ref<KugouPlaylist[]>([])
  const playlistsLoaded = ref(false)
  /** 当前在「我的收藏」页查看的歌单；空表示还没选，默认「我喜欢」 */
  const listId = ref('')

  const favoriteListId = computed(() => {
    const lists = playlists.value
    return (
      lists.find((l) => l.name.includes('我喜欢'))?.listId ??
      lists.find((l) => l.isDefault)?.listId ??
      ''
    )
  })

  const currentPlaylist = computed(
    () => playlists.value.find((l) => l.listId === listId.value) ?? null,
  )

  /** 「我喜欢」永远排第一，其余保持接口返回顺序 */
  const orderedPlaylists = computed(() => {
    const fav = favoriteListId.value
    return [...playlists.value].sort((a, b) => {
      if (a.listId === fav) return -1
      if (b.listId === fav) return 1
      return 0
    })
  })

  const hasMore = computed(() => tracks.value.length < total.value)

  function normalize(hash: string): string {
    return hash.trim().toUpperCase()
  }

  function isFavorite(hash?: string | null): boolean {
    if (!hash) return false
    return hashes.value.has(normalize(hash))
  }

  /** 云歌单列表。登录后拉一次，收藏时才有目标可选。 */
  async function loadPlaylists() {
    const account = useAccountStore()
    if (!account.loggedIn) {
      playlists.value = []
      playlistsLoaded.value = false
      listId.value = ''
      return
    }
    try {
      playlists.value = await api.kugouPlaylists()
      playlistsLoaded.value = true
      const valid = playlists.value.some((l) => l.listId === listId.value)
      if (!valid) {
        listId.value = favoriteListId.value
        loaded.value = false
        tracks.value = []
        total.value = 0
      }
    } catch {
      // 歌单拉不到不影响红心，静默
    }
  }

  /** 启动 / 登录后拉一遍 hash，列表里的红心才能对上 */
  async function loadHashes() {
    const account = useAccountStore()
    if (!account.loggedIn) {
      hashes.value = new Set()
      return
    }
    if (!playlistsLoaded.value) await loadPlaylists()
    try {
      const list = await api.kugouFavoriteHashes()
      hashes.value = new Set(list.map(normalize))
    } catch {
      // 网络不好就先不点亮，不打扰用户
    }
  }

  async function loadSongs(reset = true) {
    const account = useAccountStore()
    const ui = useUiStore()
    if (!account.loggedIn) {
      tracks.value = []
      total.value = 0
      return
    }
    if (!playlistsLoaded.value) await loadPlaylists()

    const target = listId.value || favoriteListId.value
    if (!target) return
    const viewingFav = target === favoriteListId.value

    loading.value = true
    try {
      if (reset) {
        page.value = 1
        tracks.value = []
      }
      const res = await api.kugouPlaylistSongs(target, page.value, PAGE_SIZE)
      total.value = res.total
      const mapped = res.songs.map(onlineToTrack)
      tracks.value = reset ? mapped : tracks.value.concat(mapped)
      // 只有「我喜欢」的歌才能进红心集合
      if (viewingFav) {
        const next = new Set(hashes.value)
        res.songs.forEach((s) => next.add(normalize(s.hash)))
        hashes.value = next
      }
      loaded.value = true
    } catch (err) {
      if (reset) ui.toast(`歌单没读出来：${String(err)}`, 'error')
    } finally {
      loading.value = false
    }
  }

  async function loadMore() {
    if (!hasMore.value || loading.value) return
    page.value += 1
    await loadSongs(false)
  }

  /** 切换「我的收藏」页显示的歌单 */
  async function selectList(id: string) {
    if (id === listId.value && loaded.value) return
    listId.value = id
    loaded.value = false
    tracks.value = []
    total.value = 0
    await loadSongs(true)
  }

  /** 收藏到「我喜欢」，再点一次取消 */
  async function toggle(track: Track) {
    const ui = useUiStore()
    if (track.source !== 'kugou' || !track.hash) {
      ui.toast('本地歌曲暂不支持收藏到酷狗账号', 'info')
      return
    }
    const key = normalize(track.hash)
    const liked = hashes.value.has(key)
    const viewingFav = !listId.value || listId.value === favoriteListId.value

    // 先改 UI，失败再回滚
    if (liked) hashes.value.delete(key)
    else hashes.value.add(key)

    try {
      if (liked) {
        await api.kugouFavoriteRemove(track.id)
        if (viewingFav) {
          tracks.value = tracks.value.filter((t) => t.hash !== track.hash)
          total.value = Math.max(0, total.value - 1)
        }
        ui.toast('已从「我喜欢」移除', 'success')
      } else {
        await api.kugouFavoriteAdd(track.id)
        if (viewingFav && loaded.value && !tracks.value.some((t) => t.hash === track.hash)) {
          tracks.value = [track, ...tracks.value]
          total.value += 1
        }
        bumpPlaylist(1)
        ui.toast('已收藏到「我喜欢」', 'success')
      }
    } catch (err) {
      if (liked) hashes.value.add(key)
      else hashes.value.delete(key)
      ui.toast(`收藏失败：${String(err)}`, 'error')
    }
  }

  /** 收藏到指定云歌单；返回 true 表示成功（picker 可关闭） */
  async function addTo(track: Track, playlist: KugouPlaylist): Promise<boolean> {
    const ui = useUiStore()
    if (track.source !== 'kugou' || !track.hash) {
      ui.toast('本地歌曲暂不支持收藏到酷狗账号', 'info')
      return false
    }
    if (playlist.listId === favoriteListId.value) {
      if (isFavorite(track.hash)) {
        ui.toast(`「${playlist.name}」里已经有这首歌了`, 'info')
        return true
      }
      await toggle(track)
      return true
    }
    try {
      await api.kugouPlaylistAdd(track.id, playlist.listId)
      bumpPlaylist(1, playlist.listId)
      ui.toast(`已收藏到「${playlist.name}」`, 'success')
      return true
    } catch (err) {
      ui.toast(`收藏失败：${String(err)}`, 'error')
      return false
    }
  }

  function bumpPlaylist(delta: number, id?: string) {
    const target = id ?? favoriteListId.value
    const item = playlists.value.find((l) => l.listId === target)
    if (item) item.count = Math.max(0, item.count + delta)
  }

  /** 新建云歌单；成功后刷新列表并返回新歌单。 */
  async function createPlaylist(name: string): Promise<KugouPlaylist | null> {
    const ui = useUiStore()
    const clean = name.trim()
    if (!clean) {
      ui.toast('歌单名不能为空', 'info')
      return null
    }
    try {
      const created = await api.kugouPlaylistCreate(clean)
      await loadPlaylists()
      ui.toast(`已新建歌单「${created.name}」`, 'success')
      return created
    } catch (err) {
      ui.toast(`新建歌单失败：${String(err)}`, 'error')
      return null
    }
  }

  async function renamePlaylist(id: string, name: string): Promise<boolean> {
    const ui = useUiStore()
    const clean = name.trim()
    if (!clean) {
      ui.toast('歌单名不能为空', 'info')
      return false
    }
    if (playlists.value.find((l) => l.listId === id)?.name.includes('默认收藏')) {
      ui.toast('「默认收藏」是账号系统歌单，不能改名', 'info')
      return false
    }
    try {
      await api.kugouPlaylistRename(id, clean)
      const item = playlists.value.find((l) => l.listId === id)
      if (item) item.name = clean
      ui.toast('歌单已重命名', 'success')
      return true
    } catch (err) {
      ui.toast(`重命名失败：${String(err)}`, 'error')
      return false
    }
  }

  async function deletePlaylist(id: string): Promise<boolean> {
    const ui = useUiStore()
    if (id === favoriteListId.value) {
      ui.toast('「我喜欢」不能删除', 'info')
      return false
    }
    if (playlists.value.find((l) => l.listId === id)?.name.includes('默认收藏')) {
      ui.toast('「默认收藏」是账号系统歌单，不能删除', 'info')
      return false
    }
    try {
      await api.kugouPlaylistDelete(id)
      playlists.value = playlists.value.filter((l) => l.listId !== id)
      if (listId.value === id) {
        listId.value = favoriteListId.value
        loaded.value = false
        tracks.value = []
        total.value = 0
        await loadSongs(true)
      }
      ui.toast('歌单已删除', 'success')
      return true
    } catch (err) {
      ui.toast(`删除歌单失败：${String(err)}`, 'error')
      return false
    }
  }

  /** 从当前查看的云歌单移除一首歌。 */
  async function removeFromPlaylist(track: Track, targetListId: string): Promise<boolean> {
    const ui = useUiStore()
    if (track.source !== 'kugou' || !track.hash) {
      ui.toast('本地歌曲不在云歌单里', 'info')
      return false
    }
    try {
      await api.kugouPlaylistRemove(track.id, targetListId)
      if (listId.value === targetListId) {
        tracks.value = tracks.value.filter((t) => t.hash !== track.hash)
        total.value = Math.max(0, total.value - 1)
      }
      if (targetListId === favoriteListId.value) {
        hashes.value.delete(normalize(track.hash))
      }
      bumpPlaylist(-1, targetListId)
      ui.toast('已从歌单移除', 'success')
      return true
    } catch (err) {
      ui.toast(`移除失败：${String(err)}`, 'error')
      return false
    }
  }

  function reset() {
    hashes.value = new Set()
    tracks.value = []
    total.value = 0
    loaded.value = false
    page.value = 1
    playlists.value = []
    playlistsLoaded.value = false
    listId.value = ''
  }

  return {
    hashes,
    tracks,
    total,
    loading,
    loaded,
    hasMore,
    playlists,
    playlistsLoaded,
    listId,
    favoriteListId,
    currentPlaylist,
    orderedPlaylists,
    isFavorite,
    loadHashes,
    loadPlaylists,
    loadSongs,
    loadMore,
    selectList,
    toggle,
    addTo,
    createPlaylist,
    renamePlaylist,
    deletePlaylist,
    removeFromPlaylist,
    reset,
  }
})

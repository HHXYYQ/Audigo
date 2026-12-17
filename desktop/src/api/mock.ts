import type { DesktopApi } from './contract'
import {
  defaultSettings,
  type Album,
  type AlbumPage,
  type AppSettings,
  type Artist,
  type ArtistPage,
  type AudioDevice,
  type CacheInfo,
  type ClearDownloadsResult,
  type DownloadItem,
  type DownloadProgress,
  type FavoritePage,
  type HistoryTrack,
  type KugouQr,
  type KugouQrStatus,
  type KugouSession,
  type KugouLoginResult,
  type KugouPlaylist,
  type LyricDoc,
  type LyricLine,
  type Mv,
  type MvDetail,
  type MvPage,
  type OnlineSong,
  type Page,
  type PlayInfo,
  type PlayerState,
  type PlaylistPage,
  type PlaylistTag,
  type PositionTick,
  type PublicPlaylist,
  type Rank,
  type RankSongs,
  type ScanProgress,
  type ScanResult,
  type SongClimax,
  type SongPage,
  type SongQuality,
  type SortKey,
  type Track,
  type DailyPlaylist,
  type ListenTotal,
} from './types'

const TITLES = [
  '夜航', '雾中站台', '潮汐', '玻璃海', '末班地铁', 'midnight drive', 'slow fade',
  'halogen', '海岸线', 'lost&found', 'halo', '城市漫游', '低空飞行', '琥珀',
  '第七个夏天', 'paper moon', '静电', '风向标', '空房间', '雨停之前', 'lighthouse',
  'soft focus', '深夜食堂', 'blue hour', '白噪音', '南方以南', '光合作用', '灰度',
  'afterglow', '环形公路', 'sleepwalk', '折返', '北纬三十度', 'castaway', '慢速快门',
]
const ARTISTS = [
  '海雾电台', 'Lumen', '深夜巴士', 'Aurora Kid', '陈默', 'Pale Blue', '南方合成器',
  'Mono Lake', '回声与雨', 'Kite Runner', '沈一', 'Nightcall',
]
const ALBUMS = [
  '夜航手册', '沿海公路', '低空', 'Slow Motion', '雾季', 'Analog Heart',
  '城市切片', 'After Hours',
]

function pseudo(seed: number): number {
  const x = Math.sin(seed * 12.9898) * 43758.5453
  return x - Math.floor(x)
}

function buildTracks(count: number): Track[] {
  const list: Track[] = []
  for (let i = 0; i < count; i++) {
    const r = pseudo(i + 1)
    const title = TITLES[i % TITLES.length] + (i >= TITLES.length ? ` · ${Math.floor(i / TITLES.length) + 1}` : '')
    const artist = ARTISTS[Math.floor(pseudo(i + 7) * ARTISTS.length)]
    const album = ALBUMS[Math.floor(pseudo(i + 13) * ALBUMS.length)]
    list.push({
      id: i + 1,
      path: `D:\\Music\\Demo\\${String(i + 1).padStart(3, '0')} ${title}.flac`,
      title,
      artist,
      album,
      durationMs: Math.round((150 + r * 170) * 1000),
      format: r > 0.6 ? 'FLAC' : 'MP3',
      sampleRate: r > 0.6 ? 96000 : 44100,
      bitDepth: r > 0.6 ? 24 : 16,
      bitrate: r > 0.6 ? 2304 : 320,
      coverHash: null,
      addedAt: 1760000000000 - i * 86400000,
      playCount: Math.floor(r * 30),
    })
  }
  return list
}

const LYRIC_POOL = [
  '沿着海岸线一直开', '路灯把影子拉得很长', '风穿过没有关上的窗',
  '你说这座城市太快', '我们把速度调慢一点', '让夜色慢慢铺开',
  '收音机里放着旧歌', '信号时断时续', '像我们说话的方式',
  '把音量再开大一些', '盖过心里的杂音', '这一刻不需要答案',
  '潮水退去以后', '沙滩上留下名字', '又被下一波浪抹平',
]

function buildLyrics(durationMs: number): LyricDoc {
  const step = Math.max(3200, Math.floor(durationMs / 24))
  const lines: LyricLine[] = []
  for (let t = step, i = 0; t < durationMs - 1500; t += step, i++) {
    const text = LYRIC_POOL[i % LYRIC_POOL.length]
    const chars = [...text]
    const per = Math.floor(step / Math.max(chars.length, 1))
    lines.push({
      startMs: t,
      endMs: t + step,
      text,
      words: chars.map((c, k) => ({
        startMs: t + k * per,
        endMs: t + (k + 1) * per,
        text: c,
      })),
    })
  }
  return { lines, translation: null }
}

export class MockApi implements DesktopApi {
  private tracks = buildTracks(186)
  private settings: AppSettings = { ...defaultSettings, musicDirs: ['D:\\Music\\Demo'] }
  private state: PlayerState = {
    status: 'idle',
    trackId: null,
    positionMs: 0,
    durationMs: 0,
    volume: 80,
    muted: false,
    error: null,
  }
  private timer: number | null = null
  private stateCbs = new Set<(s: PlayerState) => void>()
  private posCbs = new Set<(t: PositionTick) => void>()
  private scanCbs = new Set<(p: ScanProgress) => void>()

  async scanLibrary(): Promise<ScanResult> {
    const total = this.tracks.length
    for (let i = 0; i <= total; i += 24) {
      this.scanCbs.forEach((cb) =>
        cb({ phase: i < total ? 'parse' : 'done', done: Math.min(i, total), total, added: Math.min(i, total) }),
      )
      await new Promise((r) => setTimeout(r, 60))
    }
    return { added: total, updated: 0, skipped: 0, total }
  }

  async pageTracks(offset: number, limit: number, sort: SortKey): Promise<Page<Track>> {
    const sorted = [...this.tracks].sort((a, b) => {
      if (sort === 'title') return a.title.localeCompare(b.title, 'zh')
      if (sort === 'artist') return a.artist.localeCompare(b.artist, 'zh')
      if (sort === 'played') return b.playCount - a.playCount
      return b.addedAt - a.addedAt
    })
    return { items: sorted.slice(offset, offset + limit), total: sorted.length, offset, limit }
  }

  async searchLocal(keyword: string, limit: number): Promise<Track[]> {
    const k = keyword.trim().toLowerCase()
    if (!k) return []
    return this.tracks
      .filter(
        (t) =>
          t.title.toLowerCase().includes(k) ||
          t.artist.toLowerCase().includes(k) ||
          t.album.toLowerCase().includes(k),
      )
      .slice(0, limit)
  }

  async trackLyrics(trackId: number): Promise<LyricDoc | null> {
    const track = this.tracks.find((t) => t.id === trackId)
    return track ? buildLyrics(track.durationMs) : null
  }

  private history: HistoryTrack[] = []

  async recordPlay(track: Track): Promise<void> {
    const source = track.source ?? 'local'
    const key = source === 'kugou' ? `kugou:${track.hash}` : `local:${track.path}`
    const existing = this.history.find(
      (h) => (h.source === 'kugou' ? `kugou:${h.hash}` : `local:${h.path}`) === key,
    )
    const now = Date.now()
    if (existing) {
      existing.playedAt = now
      existing.playCount += 1
      this.history = [existing, ...this.history.filter((h) => h !== existing)]
      return
    }
    this.history = [
      { ...track, source, playedAt: now } as HistoryTrack,
      ...this.history,
    ].slice(0, 500)
  }

  async recentTracks(limit: number): Promise<HistoryTrack[]> {
    return this.history.slice(0, limit)
  }

  async clearHistory(): Promise<void> {
    this.history = []
  }

  async play(path: string, trackId: number, startMs: number): Promise<void> {
    const track = this.tracks.find((t) => t.id === trackId)
    if (!track) return
    void path
    this.state = {
      ...this.state,
      status: 'playing',
      trackId,
      positionMs: startMs,
      durationMs: track.durationMs,
      error: null,
    }
    this.emitState()
    this.startTicker()
  }

  async pause(): Promise<void> {
    this.state = { ...this.state, status: 'paused' }
    this.emitState()
    this.stopTicker()
  }

  async resume(): Promise<void> {
    if (this.state.status !== 'paused') return
    this.state = { ...this.state, status: 'playing' }
    this.emitState()
    this.startTicker()
  }

  async seek(positionMs: number): Promise<number> {
    const landed = Math.max(0, positionMs)
    this.state = { ...this.state, positionMs: landed }
    this.emitState()
    this.emitPosition()
    return landed
  }

  async setVolume(volume: number): Promise<void> {
    this.state = { ...this.state, volume, muted: volume === 0 }
    this.emitState()
  }

  async setMuted(muted: boolean): Promise<void> {
    this.state = { ...this.state, muted }
    this.emitState()
  }

  /* 浏览器预览用的假音源：没有网络也能把在线流程走完 */
  private kugouLoggedIn = false
  private kugouQrPolls = 0
  private kugouSongs = new Map<number, OnlineSong>()
  private kugouFavHashes = new Set<string>()
  private kugouExtraLists = new Map<string, Set<string>>()

  async kugouSession(): Promise<KugouSession> {
    return {
      loggedIn: this.kugouLoggedIn,
      nickname: this.kugouLoggedIn ? '预览账号' : '',
      userId: this.kugouLoggedIn ? 677084260 : 0,
      avatarUrl: '',
      vipUntil: 0,
      deviceReady: this.kugouLoggedIn,
    }
  }

  async kugouQr(): Promise<KugouQr> {
    this.kugouQrPolls = 0
    const key = 'mock' + Math.random().toString(16).slice(2, 10)
    return {
      key,
      content: `https://h5.kugou.com/apps/loginQRCode/html/index.html?qrcode=${key}`,
    }
  }

  async kugouQrCheck(): Promise<KugouQrStatus> {
    this.kugouQrPolls += 1
    if (this.kugouQrPolls >= 3) {
      this.kugouLoggedIn = true
      return { status: 4, loggedIn: true, nickname: '预览账号' }
    }
    return { status: 1, loggedIn: false, nickname: '' }
  }

  async kugouLogout(): Promise<void> {
    this.kugouLoggedIn = false
  }

  async kugouSearch(keyword: string, page: number, limit: number): Promise<OnlineSong[]> {
    const k = keyword.trim()
    if (!k) return []
    const base = Math.floor(pseudo(k.length + page) * 6) + 3
    const list = Array.from({ length: Math.min(base, limit) }, (_, i) => {
      const title = `${k} · 在线 ${i + 1}`
      const artist = ARTISTS[Math.floor(pseudo(i + k.length) * ARTISTS.length)]
      const album = ALBUMS[Math.floor(pseudo(i + 5) * ALBUMS.length)]
      return {
        id: -(i + 1) - page * 100,
        hash: Array.from({ length: 32 }, (_, n) =>
          Math.floor(pseudo(i * 31 + n) * 16).toString(16),
        ).join('').toUpperCase(),
        albumAudioId: String(30000000 + i),
        title,
        artist,
        artistId: String(300000 + i),
        album,
        albumId: String(36510000 + i),
        durationMs: Math.round((160 + pseudo(i + 3) * 120) * 1000),
        coverUrl: '',
        payType: i % 3 === 0 ? 3 : 0,
        privilege: i % 3 === 0 ? 10 : 0,
        heat: Math.round(pseudo(i + 9) * 1000),
      }
    })
    list.forEach((s) => this.kugouSongs.set(s.id, s))
    return list
  }

  async kugouSongUrl(): Promise<PlayInfo | null> {
    return {
      url: 'https://example.invalid/mock.flac',
      quality: '无损',
      ext: 'flac',
      bitrate: 968000,
      size: 34 * 1024 * 1024,
      durationMs: 0,
      trial: false,
    }
  }

  async kugouClaimVip(): Promise<number> {
    return 3
  }

  async kugouEnsureVip(): Promise<number> {
    return 0
  }

  async kugouLyric(_trackId: number): Promise<LyricDoc | null> {
    return buildLyrics(260_000)
  }

  async kugouRanks(): Promise<Rank[]> {
    const names = ['TOP500', '飙升榜', '新歌榜', '内地榜', '国潮音乐榜', '民谣榜', '电音榜', '说唱榜']
    return names.map((name, i) => ({
      rankId: [8888, 6666, 74534, 31308, 85897, 51341, 33160, 49299][i] ?? 8888 + i,
      name,
      coverUrl: '',
      update: i % 2 === 0 ? '周五更新' : '每日更新',
      intro: `预览数据 · ${name}`,
      playTimes: Math.round(pseudo(i + 2) * 9_000_000),
    }))
  }

  async kugouRankSongs(rankId: number, page: number, limit: number): Promise<RankSongs> {
    const base = Math.floor(pseudo(rankId + page) * 4) + 6
    const songs = Array.from({ length: Math.min(base, limit) }, (_, i) => {
      const artist = ARTISTS[Math.floor(pseudo(i + rankId) * ARTISTS.length)]
      const album = ALBUMS[Math.floor(pseudo(i + 7) * ALBUMS.length)]
      return {
        id: -(100_000 + rankId * 100 + page * 50 + i),
        hash: Array.from({ length: 32 }, (_, n) =>
          Math.floor(pseudo(rankId + i * 17 + n) * 16).toString(16),
        ).join('').toUpperCase(),
        albumAudioId: String(40000000 + i),
        title: `${artist} 的热歌 ${i + 1}`,
        artist,
        artistId: String(310000 + i),
        album,
        albumId: String(36610000 + i),
        durationMs: Math.round((180 + pseudo(i + 11) * 90) * 1000),
        coverUrl: '',
        payType: 0,
        privilege: 0,
        heat: Math.round(pseudo(i + rankId) * 900),
      }
    })
    songs.forEach((s) => this.kugouSongs.set(s.id, s))
    return { total: 100, songs }
  }

  async kugouFavorites(page: number, limit: number): Promise<FavoritePage> {
    const all = [...this.kugouSongs.values()].filter((s) => this.kugouFavHashes.has(s.hash))
    const start = (page - 1) * limit
    return { total: all.length, songs: all.slice(start, start + limit) }
  }

  async kugouFavoriteHashes(): Promise<string[]> {
    return [...this.kugouFavHashes]
  }

  async kugouFavoriteAdd(trackId: number): Promise<void> {
    const song = this.kugouSongs.get(trackId)
    if (song) this.kugouFavHashes.add(song.hash)
  }

  async kugouFavoriteRemove(trackId: number): Promise<void> {
    const song = this.kugouSongs.get(trackId)
    if (song) this.kugouFavHashes.delete(song.hash)
  }

  async kugouPlaylists(): Promise<KugouPlaylist[]> {
    const extra = [
      { listId: '11', name: '每日歌曲推荐', count: 30 },
      { listId: '17', name: '抖音热歌', count: 50 },
    ]
    return [
      { listId: '2', name: '我喜欢', cover: '', count: this.kugouFavHashes.size, isDefault: false },
      ...extra.map((l) => ({
        ...l,
        cover: '',
        count: this.kugouExtraLists.get(l.listId)?.size ?? 0,
        isDefault: false,
      })),
    ]
  }

  async kugouPlaylistSongs(listId: string, page: number, limit: number): Promise<FavoritePage> {
    const pool =
      listId === '2'
        ? [...this.kugouSongs.values()].filter((s) => this.kugouFavHashes.has(s.hash))
        : [...this.kugouSongs.values()].filter((s) =>
            this.kugouExtraLists.get(listId)?.has(s.hash),
          )
    const start = (page - 1) * limit
    return { total: pool.length, songs: pool.slice(start, start + limit) }
  }

  async kugouPlaylistAdd(trackId: number, listId: string): Promise<void> {
    const song = this.kugouSongs.get(trackId)
    if (!song) return
    if (listId === '2') {
      this.kugouFavHashes.add(song.hash)
      return
    }
    const set = this.kugouExtraLists.get(listId) ?? new Set<string>()
    set.add(song.hash)
    this.kugouExtraLists.set(listId, set)
  }

  async kugouPlaylistCreate(name: string): Promise<KugouPlaylist> {
    return {
      listId: `mock-${Date.now()}`,
      name,
      cover: '',
      count: 0,
      isDefault: false,
    }
  }

  async kugouPlaylistRename(_listId: string, _name: string): Promise<void> {}

  async kugouPlaylistDelete(_listId: string): Promise<void> {}

  async kugouPlaylistRemove(trackId: number, listId: string): Promise<void> {
    const song = this.kugouSongs.get(trackId)
    if (!song) return
    if (listId === '2') {
      this.kugouFavHashes.delete(song.hash)
      return
    }
    this.kugouExtraLists.get(listId)?.delete(song.hash)
  }

  private makeOnline(seed: number, title: string, artist: string, album: string): OnlineSong {
    const song: OnlineSong = {
      id: -(700_000 + seed),
      hash: Array.from({ length: 32 }, (_, n) =>
        Math.floor(pseudo(seed * 37 + n) * 16).toString(16),
      ).join('').toUpperCase(),
      albumAudioId: String(50000000 + seed),
      title,
      artist,
      artistId: String(300000 + (seed % 20)),
      album,
      albumId: String(36510000 + (seed % 15)),
      durationMs: Math.round((170 + pseudo(seed) * 110) * 1000),
      coverUrl: '',
      payType: 0,
      privilege: 0,
      heat: Math.round(pseudo(seed + 4) * 8000),
    }
    this.kugouSongs.set(song.id, song)
    return song
  }

  private makeAlbum(i: number): Album {
    return {
      albumId: String(36510000 + i),
      name: `${ALBUMS[i % ALBUMS.length]} ${i + 1}`,
      artist: ARTISTS[i % ARTISTS.length],
      coverUrl: '',
      publishDate: '2026-11-20',
      songCount: 10,
      intro: '预览数据 · 专辑简介',
    }
  }

  private makeArtist(i: number): Artist {
    return {
      authorId: String(300000 + i),
      name: ARTISTS[i % ARTISTS.length],
      avatarUrl: '',
      fans: 120000 + i * 97,
      songCount: 60 + i,
      albumCount: 8,
      intro: '预览数据 · 歌手简介',
    }
  }

  async kugouDaily(): Promise<OnlineSong[]> {
    return Array.from({ length: 12 }, (_, i) =>
      this.makeOnline(800 + i, `每日推荐 ${i + 1}`, ARTISTS[i % ARTISTS.length], ALBUMS[i % ALBUMS.length]),
    )
  }

  async kugouFm(): Promise<OnlineSong[]> {
    return Array.from({ length: 6 }, (_, i) =>
      this.makeOnline(900 + i, `私人 FM ${i + 1}`, ARTISTS[(i + 2) % ARTISTS.length], ALBUMS[(i + 1) % ALBUMS.length]),
    )
  }

  async kugouAiRecommend(): Promise<OnlineSong[]> {
    return Array.from({ length: 6 }, (_, i) =>
      this.makeOnline(950 + i, `AI 猜你喜欢 ${i + 1}`, ARTISTS[(i + 4) % ARTISTS.length], ALBUMS[(i + 3) % ALBUMS.length]),
    )
  }

  async kugouNewSongs(_rankId: number, page: number, limit: number): Promise<SongPage> {
    const songs = Array.from({ length: limit }, (_, i) =>
      this.makeOnline(1000 + page * 100 + i, `新歌 ${page}-${i + 1}`, ARTISTS[i % ARTISTS.length], ALBUMS[i % ALBUMS.length]),
    )
    return { total: 100, songs }
  }

  async kugouNewAlbums(_page: number, limit: number): Promise<AlbumPage> {
    return { total: 80, items: Array.from({ length: limit }, (_, i) => this.makeAlbum(i)) }
  }

  async kugouAlbum(albumId: string): Promise<Album> {
    return { ...this.makeAlbum(Number(albumId) % 15 || 0), albumId }
  }

  async kugouAlbumSongs(_albumId: string, page: number, limit: number): Promise<SongPage> {
    const songs = Array.from({ length: limit }, (_, i) =>
      this.makeOnline(1100 + page * 100 + i, `专辑曲目 ${i + 1}`, ARTISTS[i % ARTISTS.length], ALBUMS[i % ALBUMS.length]),
    )
    return { total: 10, songs }
  }

  async kugouArtist(authorId: string): Promise<Artist> {
    return { ...this.makeArtist(Number(authorId) % 12 || 0), authorId }
  }

  async kugouArtistSongs(_authorId: string, page: number, limit: number): Promise<SongPage> {
    const songs = Array.from({ length: limit }, (_, i) =>
      this.makeOnline(1200 + page * 100 + i, `歌手热歌 ${i + 1}`, ARTISTS[i % ARTISTS.length], ALBUMS[i % ALBUMS.length]),
    )
    return { total: 60, songs }
  }

  async kugouArtistAlbums(_authorId: string, page: number, limit: number): Promise<AlbumPage> {
    return {
      total: 18,
      items: Array.from({ length: limit }, (_, i) => this.makeAlbum(i + page)),
    }
  }

  async kugouArtistMvs(_authorId: string, page: number, limit: number): Promise<MvPage> {
    return {
      total: 8,
      items: Array.from({ length: limit }, (_, i) => ({
        mvId: String(7000 + page * 100 + i),
        name: `歌手 MV ${i + 1}`,
        artist: ARTISTS[i % ARTISTS.length],
        mvHash: `MOCKMV${String(7000 + i).padStart(26, '0')}`,
        coverUrl: '',
        durationSec: 210 + i * 4,
        audioHash: '',
        albumAudioId: '',
      })),
    }
  }

  async kugouCloudHistory(limit: number): Promise<OnlineSong[]> {
    return this.kugouDaily().then((songs) => songs.slice(0, limit))
  }

  async kugouContinuePlaying(limit: number): Promise<OnlineSong[]> {
    return this.kugouDaily().then((songs) => songs.slice(0, Math.min(limit, 3)))
  }

  async kugouListenRank(listType: number): Promise<OnlineSong[]> {
    return this.kugouDaily().then((songs) => songs.slice(0, listType === 0 ? 10 : 20))
  }

  async kugouListenTotal(): Promise<ListenTotal> {
    return { listenTotal: 1944, covers: [] }
  }

  async kugouFollowedArtists(): Promise<ArtistPage> {
    return { total: 4, items: Array.from({ length: 4 }, (_, i) => this.makeArtist(i)) }
  }

  async kugouFollowedNewsongs(limit: number): Promise<OnlineSong[]> {
    return this.kugouDaily().then((songs) => songs.slice(0, limit))
  }

  async kugouArtistFollowed(): Promise<boolean> {
    return false
  }

  async kugouSetArtistFollow(_authorId: string, follow: boolean): Promise<boolean> {
    return follow
  }

  async kugouPurchasedSongs(_page: number, limit: number): Promise<OnlineSong[]> {
    return this.kugouDaily().then((songs) => songs.slice(0, limit))
  }

  async kugouPurchasedAlbums(_page: number, limit: number): Promise<AlbumPage> {
    return { total: 6, items: Array.from({ length: limit }, (_, i) => this.makeAlbum(i)) }
  }

  async kugouPlaylistTags(): Promise<PlaylistTag[]> {
    return [
      { tagId: '0', name: '推荐', count: 0 },
      { tagId: '5', name: '场景', count: 0 },
      { tagId: '587', name: '学习', count: 0 },
      { tagId: '660', name: '工作', count: 0 },
      { tagId: '1104', name: '通勤', count: 0 },
      { tagId: '69', name: '运动', count: 0 },
      { tagId: '67', name: '校园', count: 0 },
    ]
  }

  private makePlaylist(i: number, prefix = '发现歌单'): PublicPlaylist {
    return {
      globalCollectionId: `collection_mock_${prefix}_${i}`,
      name: `${prefix} ${i + 1}`,
      coverUrl: '',
      creator: '预览用户',
      count: 30 + i * 7,
      playCount: 9000 + i * 431,
      intro: '预览数据 · 歌单简介',
      tags: '流行, 华语',
    }
  }

  async kugouDiscoverPlaylists(_categoryId: number, page: number, limit: number): Promise<PlaylistPage> {
    return {
      total: 60,
      items: Array.from({ length: limit }, (_, i) => this.makePlaylist(i + page, '推荐歌单')),
    }
  }

  async kugouSimilarPlaylists(_gid: string): Promise<PlaylistPage> {
    return { total: 6, items: Array.from({ length: 6 }, (_, i) => this.makePlaylist(i, '相似歌单')) }
  }

  async kugouThemePlaylists(): Promise<PlaylistPage> {
    return { total: 4, items: Array.from({ length: 4 }, (_, i) => this.makePlaylist(i, '主题歌单')) }
  }

  async kugouEffectPlaylists(_page: number, limit: number): Promise<PlaylistPage> {
    return { total: 8, items: Array.from({ length: limit }, (_, i) => this.makePlaylist(i, '音效歌单')) }
  }

  async kugouDailyPlaylist(): Promise<DailyPlaylist> {
    const songs = await this.kugouDaily()
    return { name: '每日推荐', coverUrl: '', total: songs.length, songs }
  }

  async kugouArtists(_region: number, _sex: number): Promise<ArtistPage> {
    return { total: 12, items: Array.from({ length: 12 }, (_, i) => this.makeArtist(i)) }
  }

  async kugouMvDetail(mvId: string): Promise<MvDetail | null> {
    return {
      mvId,
      name: '预览 MV',
      artist: ARTISTS[0],
      coverUrl: '',
      description: '预览数据 · MV 简介',
      publishTime: '2026-11-20',
      playCount: 128000,
      durationSec: 228,
    }
  }

  async kugouSongClimax(): Promise<SongClimax | null> {
    return { startMs: 74500, endMs: 90200 }
  }

  async kugouSongVersions(_albumAudioId: string, page: number, limit: number): Promise<SongPage> {
    const songs = Array.from({ length: limit }, (_, i) =>
      this.makeOnline(1500 + page * 100 + i, `版本 ${i + 1}`, ARTISTS[i % ARTISTS.length], ALBUMS[i % ALBUMS.length]),
    )
    return { total: 3, songs }
  }

  async kugouSongQuality(): Promise<SongQuality> {
    return {
      freeSong: false,
      bestFreeQuality: '128',
      options: [
        { quality: '128', label: '标准', exists: true, needVip: true, obtainable: true, freeListen: true, bitrate: 128, sizeText: '2.9M' },
        { quality: '320', label: '高品质', exists: true, needVip: true, obtainable: false, freeListen: false, bitrate: 320, sizeText: '7.3M' },
        { quality: 'flac', label: '无损', exists: true, needVip: true, obtainable: false, freeListen: false, bitrate: 955, sizeText: '21.7M' },
      ],
    }
  }

  async kugouPublicPlaylist(gid: string): Promise<PublicPlaylist> {
    return {
      globalCollectionId: gid,
      name: '预览歌单 · 深夜驾驶',
      coverUrl: '',
      creator: '预览用户',
      count: 48,
      playCount: 128000,
      intro: '预览数据 · 公开歌单简介',
      tags: '流行, 夜晚',
    }
  }

  async kugouPublicPlaylistSongs(_gid: string, page: number, limit: number): Promise<SongPage> {
    const songs = Array.from({ length: limit }, (_, i) =>
      this.makeOnline(1300 + page * 100 + i, `歌单曲目 ${i + 1}`, ARTISTS[i % ARTISTS.length], ALBUMS[i % ALBUMS.length]),
    )
    return { total: 48, songs }
  }

  async kugouSearchArtists(keyword: string, page: number, limit: number): Promise<ArtistPage> {
    const items = Array.from({ length: limit }, (_, i) =>
      this.makeArtist(i + page),
    ).map((a) => ({ ...a, name: `${keyword} · ${a.name}` }))
    return { total: 12, items }
  }

  async kugouSearchAlbums(keyword: string, page: number, limit: number): Promise<AlbumPage> {
    const items = Array.from({ length: limit }, (_, i) => this.makeAlbum(i + page)).map(
      (a) => ({ ...a, name: `${keyword} · ${a.name}` }),
    )
    return { total: 20, items }
  }

  async kugouSearchPlaylists(keyword: string, page: number, limit: number): Promise<PlaylistPage> {
    const items = Array.from({ length: limit }, (_, i) => ({
      globalCollectionId: `collection_mock_${page}_${i}`,
      name: `${keyword} 歌单 ${i + 1}`,
      coverUrl: '',
      creator: '预览用户',
      count: 30 + i,
      playCount: 9000 + i * 331,
      intro: '预览数据',
      tags: '流行',
    }))
    return { total: 30, items }
  }

  async kugouSearchMvs(keyword: string, page: number, limit: number): Promise<MvPage> {
    const items: Mv[] = Array.from({ length: limit }, (_, i) => ({
      mvId: String(page * 100 + i),
      name: `${keyword} MV ${i + 1}`,
      artist: ARTISTS[i % ARTISTS.length],
      mvHash: Array.from({ length: 32 }, (_, n) =>
        Math.floor(pseudo(page * 100 + i * 17 + n) * 16).toString(16),
      ).join('').toUpperCase(),
      coverUrl: '',
      durationSec: 220 + i * 3,
      audioHash: '',
      albumAudioId: '',
    }))
    return { total: 20, items }
  }

  async kugouHotSearch(): Promise<string[]> {
    return ['周深', '林俊杰', '告五人', '孙燕姿', '陈奕迅', '邓紫棋', '毛不易', '汪苏泷']
  }

  async kugouSearchSuggest(keyword: string): Promise<string[]> {
    if (!keyword.trim()) return []
    return [`${keyword}`, `${keyword} 新歌`, `${keyword} 现场`, `${keyword} 专辑`]
  }

  async kugouMvUrl(): Promise<string | null> {
    return 'https://example.invalid/mock.mkv'
  }

  async kugouMvCache(): Promise<string> {
    return 'C:\\mock\\mv.mkv'
  }

  async kugouSendCaptcha(): Promise<void> {
    /* 预览模式不真发短信 */
  }

  async kugouLoginCellphone(): Promise<KugouLoginResult> {
    this.kugouLoggedIn = true
    return {
      needAccount: false,
      accounts: [],
      session: await this.kugouSession(),
    }
  }

  private downloads: DownloadItem[] = []

  async kugouDownload(trackId: number): Promise<DownloadItem> {
    const song = this.kugouSongs.get(trackId)
    const item: DownloadItem = {
      hash: song?.hash ?? `MOCK${trackId}`,
      albumAudioId: song?.albumAudioId ?? '',
      title: song?.title ?? '预览下载',
      artist: song?.artist ?? '',
      album: song?.album ?? '',
      durationMs: song?.durationMs ?? 200000,
      coverUrl: song?.coverUrl ?? '',
      path: `D:\\Music\\Demo\\${song?.title ?? 'mock'}.flac`,
      quality: '无损',
      bitrate: 968000,
      sizeBytes: 32 * 1024 * 1024,
      createdAt: Date.now(),
    }
    this.downloads = [item, ...this.downloads]
    return item
  }

  async downloadsList(): Promise<DownloadItem[]> {
    return [...this.downloads]
  }

  async downloadDelete(hash: string): Promise<void> {
    this.downloads = this.downloads.filter((d) => d.hash !== hash)
  }

  async downloadPath(hash: string): Promise<string | null> {
    return this.downloads.find((d) => d.hash === hash)?.path ?? null
  }

  async downloadsDir(): Promise<string> {
    return 'D:\\Music\\AudiGo\\downloads'
  }

  async openDownloadsDir(): Promise<void> {}

  async clearDownloads(): Promise<ClearDownloadsResult> {
    const freedBytes = this.downloads.reduce((sum, d) => sum + d.sizeBytes, 0)
    const removed = this.downloads.length
    this.downloads = []
    return { removed, freedBytes }
  }

  async openExternal(_url: string): Promise<void> {}

  async revealFile(_path: string): Promise<void> {}

  async onDownloadProgress(_cb: (p: DownloadProgress) => void): Promise<() => void> {
    return () => {}
  }

  async onMediaKey(_cb: (action: string) => void): Promise<() => void> {
    return () => {}
  }

  async onTrayAction(_cb: (action: string) => void): Promise<() => void> {
    return () => {}
  }

  async playUrl(
    _url: string,
    trackId: number,
    startMs: number,
    durationMs: number,
    _cacheKey?: string,
    _cacheExt?: string,
  ): Promise<void> {
    this.state = {
      ...this.state,
      status: 'playing',
      trackId,
      positionMs: startMs,
      durationMs: durationMs || this.state.durationMs,
      error: null,
    }
    this.emitState()
    this.startTicker()
  }

  async audioDevices(): Promise<AudioDevice[]> {
    return [
      { id: 'auto', description: '系统默认输出' },
      { id: 'wasapi/{speakers}', description: '扬声器 (Realtek) · WASAPI 独占' },
      { id: 'wasapi/{headphone}', description: '耳机 (USB DAC) · WASAPI 独占' },
    ]
  }

  async setAudioDevice(id: string): Promise<void> {
    void id
  }

  async loadSettings(): Promise<AppSettings> {
    return { ...this.settings }
  }

  async saveSettings(settings: AppSettings): Promise<void> {
    this.settings = { ...settings }
  }

  async pickFolder(): Promise<string | null> {
    return 'D:\\Music\\Demo'
  }

  async setDesktopLyrics(open: boolean): Promise<void> {
    this.settings = { ...this.settings, showDesktopLyrics: open }
  }

  async setTaskbarLyrics(open: boolean): Promise<void> {
    this.settings = { ...this.settings, showTaskbarLyrics: open }
  }

  async cacheInfo(): Promise<CacheInfo> {
    return { audioBytes: 0, mvBytes: 0, totalBytes: 0 }
  }

  async clearCache(): Promise<number> {
    return 0
  }

  async windowAction(): Promise<void> {
    /* 浏览器中无窗口控制 */
  }

  async openGameWebview(): Promise<void> {
    /* 浏览器预览不创建子 WebView，由页面显示跳转入口 */
  }

  async resizeGameWebview(): Promise<void> {}

  async closeGameWebview(): Promise<void> {}

  async playerState(): Promise<PlayerState> {
    return { ...this.state }
  }

  async onPlayerState(cb: (s: PlayerState) => void): Promise<() => void> {
    this.stateCbs.add(cb)
    cb(this.state)
    return () => this.stateCbs.delete(cb)
  }

  async onPosition(cb: (t: PositionTick) => void): Promise<() => void> {
    this.posCbs.add(cb)
    return () => this.posCbs.delete(cb)
  }

  async onScanProgress(cb: (p: ScanProgress) => void): Promise<() => void> {
    this.scanCbs.add(cb)
    return () => this.scanCbs.delete(cb)
  }

  private emitState() {
    this.stateCbs.forEach((cb) => cb({ ...this.state }))
  }

  private emitPosition() {
    const tick: PositionTick = { positionMs: this.state.positionMs, at: performance.now() }
    this.posCbs.forEach((cb) => cb(tick))
  }

  private startTicker() {
    this.stopTicker()
    let last = performance.now()
    this.timer = window.setInterval(() => {
      const now = performance.now()
      if (this.state.status !== 'playing') return
      this.state.positionMs += now - last
      last = now
      if (this.state.positionMs >= this.state.durationMs) {
        this.state.positionMs = this.state.durationMs
        this.state.status = 'idle'
        this.emitState()
        this.stopTicker()
        return
      }
      this.emitPosition()
    }, 100)
  }

  private stopTicker() {
    if (this.timer !== null) {
      window.clearInterval(this.timer)
      this.timer = null
    }
  }
}

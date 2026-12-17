/** 与 Rust 侧 crates/core/src/model.rs 一一对应，改一处必须改另一处 */

export type TrackSource = 'local' | 'kugou'

export interface Track {
  id: number
  path: string
  title: string
  artist: string
  album: string
  durationMs: number
  format: string | null
  sampleRate: number | null
  bitDepth: number | null
  bitrate: number | null
  coverHash: string | null
  addedAt: number
  playCount: number
  /** 来源，缺省视为本地文件 */
  source?: TrackSource
  /** 在线歌曲才有：酷狗 hash / 混音 id */
  hash?: string
  albumAudioId?: string
  /** 在线歌曲的歌手 / 专辑 id，用于详情页跳转 */
  artistId?: string
  albumId?: string
  /** 在线封面直链 */
  coverUrl?: string | null
}

/** 酷狗搜索结果（Rust 侧 OnlineSong） */
export interface OnlineSong {
  id: number
  hash: string
  albumAudioId: string
  title: string
  artist: string
  artistId: string
  album: string
  albumId: string
  durationMs: number
  coverUrl: string
  payType: number
  privilege: number
  heat: number
}

export interface KugouSession {
  loggedIn: boolean
  nickname: string
  userId: number
  avatarUrl: string
  vipUntil: number
  deviceReady: boolean
}

/** 一个手机号绑定多个账号时，登录接口返回的候选账号 */
export interface KugouLoginAccount {
  userId: number
  nickname: string
  avatarUrl: string
  username: string
}

export interface KugouLoginResult {
  needAccount: boolean
  accounts: KugouLoginAccount[]
  session: KugouSession | null
}

export interface KugouQr {
  key: string
  content: string
}

export interface KugouQrStatus {
  status: number
  loggedIn: boolean
  nickname: string
}

/** 榜单（发现页用） */
export interface Rank {
  rankId: number
  name: string
  coverUrl: string
  update: string
  intro: string
  playTimes: number
}

/** 榜单分页 */
export interface RankSongs {
  total: number
  songs: OnlineSong[]
}

/** 账号「我喜欢」分页 */
export interface FavoritePage {
  total: number
  songs: OnlineSong[]
}

/** 账号云歌单 */
export interface KugouPlaylist {
  listId: string
  name: string
  cover: string
  count: number
  isDefault: boolean
}

/** 播放历史：Track 的快照 + 播放时间 */
export interface HistoryTrack extends Track {
  source: TrackSource
  hash?: string
  albumAudioId?: string
  coverUrl?: string | null
  playedAt: number
}

export interface PlayInfo {
  url: string
  quality: string
  ext: string
  bitrate: number
  size: number
  durationMs: number
  /** 版权受限只拿到试听片段（约 60 秒） */
  trial: boolean
}

/* ---------------- 推荐 / 搜索 / 详情 ---------------- */

export interface SongPage {
  total: number
  songs: OnlineSong[]
}

export interface Album {
  albumId: string
  name: string
  artist: string
  coverUrl: string
  publishDate: string
  songCount: number
  intro: string
}

export interface AlbumPage {
  total: number
  items: Album[]
}

export interface Artist {
  authorId: string
  name: string
  avatarUrl: string
  fans: number
  songCount: number
  albumCount: number
  intro: string
}

export interface ArtistPage {
  total: number
  items: Artist[]
}

export interface PublicPlaylist {
  globalCollectionId: string
  name: string
  coverUrl: string
  creator: string
  count: number
  playCount: number
  intro: string
  tags: string
}

export interface PlaylistPage {
  total: number
  items: PublicPlaylist[]
}

export interface Mv {
  mvId: string
  name: string
  artist: string
  mvHash: string
  coverUrl: string
  durationSec: number
  audioHash: string
  albumAudioId: string
}

export interface MvPage {
  total: number
  items: Mv[]
}

/** 歌单分类（歌单广场顶部） */
export interface PlaylistTag {
  tagId: string
  name: string
  count: number
}

/** 账号云听歌数据概览 */
export interface ListenTotal {
  listenTotal: number
  covers: string[]
}

/** 每日推荐歌单形态 */
export interface DailyPlaylist {
  name: string
  coverUrl: string
  total: number
  songs: OnlineSong[]
}

export interface SongClimax {
  startMs: number
  endMs: number
}

export interface QualityOption {
  quality: string
  label: string
  exists: boolean
  needVip: boolean
  obtainable: boolean
  freeListen: boolean
  bitrate: number
  sizeText: string
}

export interface SongQuality {
  freeSong: boolean
  bestFreeQuality: string
  options: QualityOption[]
}

export interface MvDetail {
  mvId: string
  name: string
  artist: string
  coverUrl: string
  description: string
  publishTime: string
  playCount: number
  durationSec: number
}

/* ---------------- 下载 ---------------- */

export interface DownloadItem {
  hash: string
  albumAudioId: string
  title: string
  artist: string
  album: string
  durationMs: number
  coverUrl: string
  path: string
  quality: string
  bitrate: number
  sizeBytes: number
  createdAt: number
}

export interface DownloadProgress {
  hash: string
  title: string
  status: 'downloading' | 'done' | 'error'
  received: number
  total: number
  error: string
}

export interface ClearDownloadsResult {
  removed: number
  freedBytes: number
}

export interface CacheInfo {
  audioBytes: number
  mvBytes: number
  totalBytes: number
}

export interface Page<T> {
  items: T[]
  total: number
  offset: number
  limit: number
}

export type SortKey = 'title' | 'artist' | 'added' | 'played'

export type PlayerStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'error'

export interface PlayerState {
  status: PlayerStatus
  trackId: number | null
  positionMs: number
  durationMs: number
  volume: number
  muted: boolean
  error: string | null
}

export interface PositionTick {
  positionMs: number
  at: number
}

export interface LyricWord {
  startMs: number
  endMs: number
  text: string
}

export interface LyricLine {
  startMs: number
  endMs: number
  text: string
  words: LyricWord[]
}

export interface LyricDoc {
  lines: LyricLine[]
  translation: string[] | null
}

export interface ScanProgress {
  phase: 'discover' | 'parse' | 'index' | 'done'
  done: number
  total: number
  added: number
}

export interface ScanResult {
  added: number
  updated: number
  skipped: number
  total: number
}

export interface AudioDevice {
  id: string
  description: string
}

export interface AppSettings {
  theme: 'dark' | 'light' | 'system'
  musicDirs: string[]
  volume: number
  outputDevice: string | null
  cacheLimitMb: number
  showDesktopLyrics: boolean
  showTaskbarLyrics: boolean
  lyricFontSize: number
  lyricColor: string
  closeAction: 'ask' | 'minimize' | 'exit'
  startMinimized: boolean
  preferredQuality: 'flac' | '320' | '128'
  autoNext: boolean
  downloadDir: string
  cacheEnabled: boolean
}

export const defaultSettings: AppSettings = {
  theme: 'dark',
  musicDirs: [],
  volume: 80,
  outputDevice: null,
  cacheLimitMb: 1024,
  showDesktopLyrics: false,
  showTaskbarLyrics: false,
  lyricFontSize: 36,
  lyricColor: '#00a6ff',
  closeAction: 'ask',
  startMinimized: false,
  preferredQuality: 'flac',
  autoNext: true,
  downloadDir: '',
  cacheEnabled: true,
}

import type {
  Album,
  AlbumPage,
  AppSettings,
  Artist,
  ArtistPage,
  AudioDevice,
  CacheInfo,
  ClearDownloadsResult,
  DownloadItem,
  DownloadProgress,
  FavoritePage,
  HistoryTrack,
  KugouQr,
  KugouQrStatus,
  KugouSession,
  KugouLoginResult,
  KugouPlaylist,
  LyricDoc,
  MvDetail,
  MvPage,
  OnlineSong,
  Page,
  PlayInfo,
  PlayerState,
  PlaylistPage,
  PlaylistTag,
  PositionTick,
  PublicPlaylist,
  Rank,
  RankSongs,
  ScanProgress,
  ScanResult,
  SongClimax,
  SongPage,
  SongQuality,
  SortKey,
  Track,
  DailyPlaylist,
  ListenTotal,
} from './types'

/**
 * 前后端唯一契约。Rust 侧 src-tauri/src/commands.rs 与 kugou.rs 必须实现同名命令。
 * 浏览器预览时由 mock.ts 提供同构实现。
 */
export interface GameWebviewBounds {
  x: number
  y: number
  width: number
  height: number
}

export interface DesktopApi {
  /* 曲库 */
  scanLibrary(dirs: string[]): Promise<ScanResult>
  pageTracks(offset: number, limit: number, sort: SortKey): Promise<Page<Track>>
  searchLocal(keyword: string, limit: number): Promise<Track[]>
  trackLyrics(trackId: number): Promise<LyricDoc | null>

  /* 播放历史 */
  recordPlay(track: Track): Promise<void>
  recentTracks(limit: number): Promise<HistoryTrack[]>
  clearHistory(): Promise<void>

  /* 播放 */
  playerState(): Promise<PlayerState>
  play(path: string, trackId: number, startMs: number): Promise<void>
  /** 在线播放：url 是带鉴权参数的临时直链 */
  playUrl(
    url: string,
    trackId: number,
    startMs: number,
    durationMs: number,
    cacheKey?: string,
    cacheExt?: string,
  ): Promise<void>
  pause(): Promise<void>
  resume(): Promise<void>
  /** 返回引擎实际落点（毫秒），失败时是跳转前的位置 */
  seek(positionMs: number): Promise<number>
  setVolume(volume: number): Promise<void>
  setMuted(muted: boolean): Promise<void>
  audioDevices(): Promise<AudioDevice[]>
  setAudioDevice(id: string): Promise<void>

  /* 酷狗概念版音源 */
  kugouSession(): Promise<KugouSession>
  kugouQr(): Promise<KugouQr>
  kugouQrCheck(key: string): Promise<KugouQrStatus>
  kugouLogout(): Promise<void>
  kugouSearch(keyword: string, page: number, limit: number): Promise<OnlineSong[]>
  kugouSongUrl(
    hash: string,
    albumAudioId: string,
    meta?: {
      title?: string
      artist?: string
      album?: string
      coverUrl?: string
      durationMs?: number
    },
  ): Promise<PlayInfo | null>
  kugouClaimVip(): Promise<number>
  kugouEnsureVip(): Promise<number>
  /** 在线曲目歌词。传曲目 id（负数），桌面歌词窗口也靠它取 */
  kugouLyric(trackId: number): Promise<LyricDoc | null>
  /** 榜单列表（21 个主榜） */
  kugouRanks(): Promise<Rank[]>
  /** 某个榜的歌 */
  kugouRankSongs(rankId: number, page: number, limit: number): Promise<RankSongs>
  /** 账号「我喜欢」 */
  kugouFavorites(page: number, limit: number): Promise<FavoritePage>
  /** 当前账号收藏过的 hash（启动时点亮红心） */
  kugouFavoriteHashes(): Promise<string[]>
  /** 收藏到「我喜欢」 */
  kugouFavoriteAdd(trackId: number): Promise<void>
  /** 从「我喜欢」移除 */
  kugouFavoriteRemove(trackId: number): Promise<void>
  /** 账号云歌单（收藏目标） */
  kugouPlaylists(): Promise<KugouPlaylist[]>
  /** 任意云歌单里的歌 */
  kugouPlaylistSongs(listId: string, page: number, limit: number): Promise<FavoritePage>
  /** 收藏到指定云歌单 */
  kugouPlaylistAdd(trackId: number, listId: string): Promise<void>
  /** 新建云歌单，返回新歌单 */
  kugouPlaylistCreate(name: string): Promise<KugouPlaylist>
  kugouPlaylistRename(listId: string, name: string): Promise<void>
  kugouPlaylistDelete(listId: string): Promise<void>
  /** 从指定云歌单移除一首歌 */
  kugouPlaylistRemove(trackId: number, listId: string): Promise<void>

  /* 推荐 / 发现 */
  kugouDaily(): Promise<OnlineSong[]>
  kugouFm(): Promise<OnlineSong[]>
  kugouAiRecommend(): Promise<OnlineSong[]>
  kugouNewSongs(rankId: number, page: number, limit: number): Promise<SongPage>
  kugouNewAlbums(page: number, limit: number): Promise<AlbumPage>

  /* 账号云数据 */
  kugouCloudHistory(limit: number): Promise<OnlineSong[]>
  kugouContinuePlaying(limit: number): Promise<OnlineSong[]>
  kugouListenRank(listType: number): Promise<OnlineSong[]>
  kugouListenTotal(): Promise<ListenTotal>
  kugouFollowedArtists(): Promise<ArtistPage>
  kugouFollowedNewsongs(limit: number): Promise<OnlineSong[]>
  kugouArtistFollowed(authorId: string): Promise<boolean>
  kugouSetArtistFollow(authorId: string, follow: boolean): Promise<boolean>
  kugouPurchasedSongs(page: number, limit: number): Promise<OnlineSong[]>
  kugouPurchasedAlbums(page: number, limit: number): Promise<AlbumPage>

  /* 歌单发现 / 每日推荐歌单 */
  kugouPlaylistTags(): Promise<PlaylistTag[]>
  kugouDiscoverPlaylists(categoryId: number, page: number, limit: number): Promise<PlaylistPage>
  kugouSimilarPlaylists(gid: string): Promise<PlaylistPage>
  kugouThemePlaylists(): Promise<PlaylistPage>
  kugouEffectPlaylists(page: number, limit: number): Promise<PlaylistPage>
  kugouDailyPlaylist(): Promise<DailyPlaylist>
  kugouArtists(region: number, sex: number): Promise<ArtistPage>

  /* 专辑 / 歌手 / 公开歌单 / MV */
  kugouAlbum(albumId: string): Promise<Album>
  kugouAlbumSongs(albumId: string, page: number, limit: number): Promise<SongPage>
  kugouArtist(authorId: string): Promise<Artist>
  kugouArtistSongs(
    authorId: string,
    page: number,
    limit: number,
    sort: 'hot' | 'new',
  ): Promise<SongPage>
  kugouArtistAlbums(
    authorId: string,
    page: number,
    limit: number,
    sort: 'hot' | 'new',
  ): Promise<AlbumPage>
  kugouArtistMvs(authorId: string, page: number, limit: number): Promise<MvPage>
  kugouPublicPlaylist(gid: string): Promise<PublicPlaylist>
  kugouPublicPlaylistSongs(gid: string, page: number, limit: number): Promise<SongPage>
  kugouSearchArtists(keyword: string, page: number, limit: number): Promise<ArtistPage>
  kugouSearchAlbums(keyword: string, page: number, limit: number): Promise<AlbumPage>
  kugouSearchPlaylists(keyword: string, page: number, limit: number): Promise<PlaylistPage>
  kugouSearchMvs(keyword: string, page: number, limit: number): Promise<MvPage>
  kugouHotSearch(): Promise<string[]>
  kugouSearchSuggest(keyword: string): Promise<string[]>
  kugouMvUrl(mvHash: string): Promise<string | null>
  /** 缓存 MV 到本地，返回可直接播放的绝对路径 */
  kugouMvCache(mvHash: string): Promise<string>
  kugouMvDetail(mvId: string): Promise<MvDetail | null>

  /* 播放器增强 */
  kugouSongClimax(hash: string): Promise<SongClimax | null>
  kugouSongVersions(albumAudioId: string, page: number, limit: number): Promise<SongPage>
  kugouSongQuality(hash: string): Promise<SongQuality>

  /* 账号补充 */
  kugouSendCaptcha(mobile: string): Promise<void>
  kugouLoginCellphone(
    mobile: string,
    code: string,
    userId?: number,
  ): Promise<KugouLoginResult>

  /* 下载 */
  kugouDownload(trackId: number): Promise<DownloadItem>
  downloadsList(): Promise<DownloadItem[]>
  downloadDelete(hash: string): Promise<void>
  downloadPath(hash: string): Promise<string | null>
  /** 当前生效的下载目录（自定义或默认） */
  downloadsDir(): Promise<string>
  openDownloadsDir(): Promise<void>
  clearDownloads(): Promise<ClearDownloadsResult>
  /** 用系统默认程序打开，主要给 MV 直链用 */
  openExternal(url: string): Promise<void>
  revealFile(path: string): Promise<void>

  /* 设置与系统 */
  loadSettings(): Promise<AppSettings>
  saveSettings(settings: AppSettings): Promise<void>
  pickFolder(): Promise<string | null>
  setDesktopLyrics(open: boolean): Promise<void>
  setTaskbarLyrics(open: boolean): Promise<void>
  /** 播放缓存占用（音频 + MV） */
  cacheInfo(): Promise<CacheInfo>
  /** 清空播放缓存，返回释放的字节数 */
  clearCache(): Promise<number>
  windowAction(action: 'minimize' | 'toggle-maximize' | 'close'): Promise<void>

  /* 游戏推荐：官网带 X-Frame-Options，桌面端用独立子 WebView 承载 */
  openGameWebview(bounds: GameWebviewBounds): Promise<void>
  resizeGameWebview(bounds: GameWebviewBounds): Promise<void>
  closeGameWebview(): Promise<void>

  /* 事件订阅，返回取消函数 */
  onPlayerState(cb: (state: PlayerState) => void): Promise<() => void>
  onPosition(cb: (tick: PositionTick) => void): Promise<() => void>
  onScanProgress(cb: (progress: ScanProgress) => void): Promise<() => void>
  onDownloadProgress(cb: (progress: DownloadProgress) => void): Promise<() => void>
  onMediaKey(cb: (action: string) => void): Promise<() => void>
  onTrayAction(cb: (action: string) => void): Promise<() => void>
}

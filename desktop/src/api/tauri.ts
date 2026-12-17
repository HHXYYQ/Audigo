import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { DesktopApi, GameWebviewBounds } from './contract'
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
  Track,
  DailyPlaylist,
  ListenTotal,
} from './types'

// 浏览器预览时没有 __TAURI_INTERNALS__，顶层调用 getCurrentWindow() 会在
// 模块加载阶段抛错导致整页白屏，改为惰性获取（仅 windowAction 使用）。
let _win: ReturnType<typeof getCurrentWindow> | null = null
function win() {
  if (!_win) _win = getCurrentWindow()
  return _win
}

export const tauriApi: DesktopApi = {
  scanLibrary: (dirs) => invoke<ScanResult>('scan_library', { dirs }),
  pageTracks: (offset, limit, sort) =>
    invoke<Page<Track>>('page_tracks', { offset, limit, sort }),
  searchLocal: (keyword, limit) =>
    invoke<Track[]>('search_local', { keyword, limit }),
  trackLyrics: (trackId) => invoke<LyricDoc | null>('track_lyrics', { trackId }),

  recordPlay: (track) => invoke<void>('record_play', { track }),
  recentTracks: (limit) => invoke<HistoryTrack[]>('recent_tracks', { limit }),
  clearHistory: () => invoke<void>('clear_history'),

  playerState: () => invoke<PlayerState>('player_state'),
  play: (path, trackId, startMs) =>
    invoke<void>('play', { path, trackId, startMs }),
  playUrl: (url, trackId, startMs, durationMs, cacheKey, cacheExt) =>
    invoke<void>('play_url', {
      url,
      trackId,
      startMs,
      durationMs,
      cacheKey,
      cacheExt,
    }),
  pause: () => invoke<void>('pause'),
  resume: () => invoke<void>('resume'),
  seek: (positionMs) => invoke<number>('seek', { positionMs }),
  setVolume: (volume) => invoke<void>('set_volume', { volume }),
  setMuted: (muted) => invoke<void>('set_muted', { muted }),
  audioDevices: () => invoke<AudioDevice[]>('audio_devices'),
  setAudioDevice: (id) => invoke<void>('set_audio_device', { id }),

  kugouSession: () => invoke<KugouSession>('kugou_session'),
  kugouQr: () => invoke<KugouQr>('kugou_qr'),
  kugouQrCheck: (key) => invoke<KugouQrStatus>('kugou_qr_check', { key }),
  kugouLogout: () => invoke<void>('kugou_logout'),
  kugouSearch: (keyword, page, limit) =>
    invoke<OnlineSong[]>('kugou_search', { keyword, page, limit }),
  kugouSongUrl: (hash, albumAudioId, meta) =>
    invoke<PlayInfo | null>('kugou_song_url', {
      hash,
      albumAudioId,
      title: meta?.title ?? null,
      artist: meta?.artist ?? null,
      album: meta?.album ?? null,
      coverUrl: meta?.coverUrl ?? null,
      durationMs: meta?.durationMs ?? null,
    }),
  kugouClaimVip: () => invoke<number>('kugou_claim_vip'),
  kugouEnsureVip: () => invoke<number>('kugou_ensure_vip'),
  kugouLyric: (trackId) => invoke<LyricDoc | null>('kugou_lyric', { trackId }),
  kugouRanks: () => invoke<Rank[]>('kugou_ranks'),
  kugouRankSongs: (rankId, page, limit) =>
    invoke<RankSongs>('kugou_rank_songs', { rankId, page, limit }),
  kugouFavorites: (page, limit) => invoke<FavoritePage>('kugou_favorites', { page, limit }),
  kugouFavoriteHashes: () => invoke<string[]>('kugou_favorite_hashes'),
  kugouFavoriteAdd: (trackId) => invoke<void>('kugou_favorite_add', { trackId }),
  kugouFavoriteRemove: (trackId) => invoke<void>('kugou_favorite_remove', { trackId }),
  kugouPlaylists: () => invoke<KugouPlaylist[]>('kugou_playlists'),
  kugouPlaylistSongs: (listId, page, limit) =>
    invoke<FavoritePage>('kugou_playlist_songs', { listId, page, limit }),
  kugouPlaylistAdd: (trackId, listId) =>
    invoke<void>('kugou_playlist_add', { trackId, listId }),
  kugouPlaylistCreate: (name) =>
    invoke<KugouPlaylist>('kugou_playlist_create', { name }),
  kugouPlaylistRename: (listId, name) =>
    invoke<void>('kugou_playlist_rename', { listId, name }),
  kugouPlaylistDelete: (listId) =>
    invoke<void>('kugou_playlist_delete', { listId }),
  kugouPlaylistRemove: (trackId, listId) =>
    invoke<void>('kugou_playlist_remove', { trackId, listId }),

  kugouCloudHistory: (limit) => invoke<OnlineSong[]>('kugou_cloud_history', { limit }),
  kugouContinuePlaying: (limit) =>
    invoke<OnlineSong[]>('kugou_continue_playing', { limit }),
  kugouListenRank: (listType) => invoke<OnlineSong[]>('kugou_listen_rank', { listType }),
  kugouListenTotal: () => invoke<ListenTotal>('kugou_listen_total'),
  kugouFollowedArtists: () => invoke<ArtistPage>('kugou_followed_artists'),
  kugouFollowedNewsongs: (limit) =>
    invoke<OnlineSong[]>('kugou_followed_newsongs', { limit }),
  kugouArtistFollowed: (authorId) =>
    invoke<boolean>('kugou_artist_followed', { authorId }),
  kugouSetArtistFollow: (authorId, follow) =>
    invoke<boolean>('kugou_set_artist_follow', { authorId, follow }),
  kugouPurchasedSongs: (page, limit) =>
    invoke<OnlineSong[]>('kugou_purchased_songs', { page, limit }),
  kugouPurchasedAlbums: (page, limit) =>
    invoke<AlbumPage>('kugou_purchased_albums', { page, limit }),

  kugouPlaylistTags: () => invoke<PlaylistTag[]>('kugou_playlist_tags'),
  kugouDiscoverPlaylists: (categoryId, page, limit) =>
    invoke<PlaylistPage>('kugou_discover_playlists', { categoryId, page, limit }),
  kugouSimilarPlaylists: (gid) =>
    invoke<PlaylistPage>('kugou_similar_playlists', { gid }),
  kugouThemePlaylists: () => invoke<PlaylistPage>('kugou_theme_playlists'),
  kugouEffectPlaylists: (page, limit) =>
    invoke<PlaylistPage>('kugou_effect_playlists', { page, limit }),
  kugouDailyPlaylist: () => invoke<DailyPlaylist>('kugou_daily_playlist'),
  kugouArtists: (region, sex) => invoke<ArtistPage>('kugou_artists', { region, sex }),

  kugouDaily: () => invoke<OnlineSong[]>('kugou_daily'),
  kugouFm: () => invoke<OnlineSong[]>('kugou_fm'),
  kugouAiRecommend: () => invoke<OnlineSong[]>('kugou_ai_recommend'),
  kugouNewSongs: (rankId, page, limit) =>
    invoke<SongPage>('kugou_new_songs', { rankId, page, limit }),
  kugouNewAlbums: (page, limit) =>
    invoke<AlbumPage>('kugou_new_albums', { page, limit }),
  kugouAlbum: (albumId) => invoke<Album>('kugou_album', { albumId }),
  kugouAlbumSongs: (albumId, page, limit) =>
    invoke<SongPage>('kugou_album_songs', { albumId, page, limit }),
  kugouArtist: (authorId) => invoke<Artist>('kugou_artist', { authorId }),
  kugouArtistSongs: (authorId, page, limit, sort) =>
    invoke<SongPage>('kugou_artist_songs', { authorId, page, limit, sort }),
  kugouArtistAlbums: (authorId, page, limit, sort) =>
    invoke<AlbumPage>('kugou_artist_albums', { authorId, page, limit, sort }),
  kugouArtistMvs: (authorId, page, limit) =>
    invoke<MvPage>('kugou_artist_mvs', { authorId, page, limit }),
  kugouPublicPlaylist: (gid) =>
    invoke<PublicPlaylist>('kugou_public_playlist', { gid }),
  kugouPublicPlaylistSongs: (gid, page, limit) =>
    invoke<SongPage>('kugou_public_playlist_songs', { gid, page, limit }),
  kugouSearchArtists: (keyword, page, limit) =>
    invoke<ArtistPage>('kugou_search_artists', { keyword, page, limit }),
  kugouSearchAlbums: (keyword, page, limit) =>
    invoke<AlbumPage>('kugou_search_albums', { keyword, page, limit }),
  kugouSearchPlaylists: (keyword, page, limit) =>
    invoke<PlaylistPage>('kugou_search_playlists', { keyword, page, limit }),
  kugouSearchMvs: (keyword, page, limit) =>
    invoke<MvPage>('kugou_search_mvs', { keyword, page, limit }),
  kugouHotSearch: () => invoke<string[]>('kugou_hot_search'),
  kugouSearchSuggest: (keyword) =>
    invoke<string[]>('kugou_search_suggest', { keyword }),
  kugouMvUrl: (mvHash) => invoke<string | null>('kugou_mv_url', { mvHash }),
  kugouMvCache: (mvHash) => invoke<string>('kugou_mv_cache', { mvHash }),
  kugouMvDetail: (mvId) => invoke<MvDetail | null>('kugou_mv_detail', { mvId }),
  kugouSongClimax: (hash) => invoke<SongClimax | null>('kugou_song_climax', { hash }),
  kugouSongVersions: (albumAudioId, page, limit) =>
    invoke<SongPage>('kugou_song_versions', { albumAudioId, page, limit }),
  kugouSongQuality: (hash) => invoke<SongQuality>('kugou_song_quality', { hash }),
  kugouSendCaptcha: (mobile) => invoke<void>('kugou_send_captcha', { mobile }),
  kugouLoginCellphone: (mobile, code, userId) =>
    invoke<KugouLoginResult>('kugou_login_cellphone', { mobile, code, userid: userId }),

  kugouDownload: (trackId) => invoke<DownloadItem>('kugou_download', { trackId }),
  downloadsList: () => invoke<DownloadItem[]>('downloads_list'),
  downloadDelete: (hash) => invoke<void>('download_delete', { hash }),
  downloadPath: (hash) => invoke<string | null>('download_path', { hash }),
  downloadsDir: () => invoke<string>('downloads_dir'),
  openDownloadsDir: () => invoke<void>('open_downloads_dir'),
  clearDownloads: () => invoke<ClearDownloadsResult>('downloads_clear'),
  openExternal: (url) => invoke<void>('open_external', { url }),
  revealFile: (path) => invoke<void>('reveal_file', { path }),

  loadSettings: () => invoke<AppSettings>('load_settings'),
  saveSettings: (settings) => invoke<void>('save_settings', { settings }),
  pickFolder: () => invoke<string | null>('pick_folder'),
  setDesktopLyrics: (open) => invoke<void>('set_desktop_lyrics', { open }),
  setTaskbarLyrics: (open) => invoke<void>('set_taskbar_lyrics', { open }),
  cacheInfo: () => invoke<CacheInfo>('cache_info'),
  clearCache: () => invoke<number>('clear_cache'),
  windowAction: async (action) => {
    if (action === 'minimize') await win().minimize()
    else if (action === 'toggle-maximize') await win().toggleMaximize()
    else await win().close()
  },
  openGameWebview: (bounds: GameWebviewBounds) =>
    invoke<void>('open_game_webview', { bounds }),
  resizeGameWebview: (bounds: GameWebviewBounds) =>
    invoke<void>('resize_game_webview', { bounds }),
  closeGameWebview: () => invoke<void>('close_game_webview'),

  onPlayerState: async (cb) => {
    const un = await listen<PlayerState>('player://state', (e) => cb(e.payload))
    return un
  },
  onPosition: async (cb) => {
    const un = await listen<PositionTick>('player://position', (e) =>
      cb(e.payload),
    )
    return un
  },
  onScanProgress: async (cb) => {
    const un = await listen<ScanProgress>('library://scan', (e) =>
      cb(e.payload),
    )
    return un
  },
  onDownloadProgress: async (cb) => {
    const un = await listen<DownloadProgress>('download://progress', (e) =>
      cb(e.payload),
    )
    return un
  },
  onMediaKey: async (cb) => {
    const un = await listen<string>('media://action', (e) => cb(e.payload))
    return un
  },
  onTrayAction: async (cb) => {
    const un = await listen<string>('tray://action', (e) => cb(e.payload))
    return un
  },
}

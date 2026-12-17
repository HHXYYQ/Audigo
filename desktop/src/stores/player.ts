import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { api } from '@/api'
import { onlineToTrack } from '@/api/online'
import type { PlayerState, Track } from '@/api/types'
import {
  syncAudioClock,
  predictSeek,
  settleSeek,
  shouldIgnoreBeat,
  currentClockPos,
} from '@/composables/useAudioClock'
import { useLyricsStore } from './lyrics'
import { useSettingsStore } from './settings'
import { useUiStore } from './ui'

const initial: PlayerState = {
  status: 'idle',
  trackId: null,
  positionMs: 0,
  durationMs: 0,
  volume: 80,
  muted: false,
  error: null,
}

export type PlayMode = 'all' | 'one' | 'off' | 'shuffle'

/**
 * 桌面歌词/任务栏歌词是独立 WebView，只应展示后端状态：
 * 它们不能写播放历史，也不能替主窗口自动切下一首，否则会和主窗口抢播放。
 */
function isPrimaryWindow(): boolean {
  try {
    const label = getCurrentWindow().label
    return !label || label === 'main'
  } catch {
    // 浏览器预览没有 Tauri 窗口对象，按主窗口处理
    return true
  }
}

export const usePlayerStore = defineStore('player', () => {
  const state = ref<PlayerState>({ ...initial })
  const queue = ref<Track[]>([])
  const index = ref(-1)
  /** 底部播放条那一个循环按钮的 4 个状态：列表循环 → 单曲循环 → 顺序播放 → 随机播放。
   *  playMode 是唯一状态源，repeat/shuffle 只是派生视图，杜绝三份状态失配。 */
  const playMode = ref<PlayMode>('all')
  const repeat = computed<'off' | 'all' | 'one'>(() =>
    playMode.value === 'one' ? 'one' : playMode.value === 'off' ? 'off' : 'all',
  )
  const shuffle = computed(() => playMode.value === 'shuffle')
  /** 私人 FM：最后一首播完自动续一批，不回到队列开头 */
  const fmMode = ref(false)

  const current = computed<Track | null>(() =>
    index.value >= 0 ? (queue.value[index.value] ?? null) : null,
  )
  const isPlaying = computed(() => state.value.status === 'playing')
  const isPaused = computed(() => state.value.status === 'paused')
  const hasTrack = computed(() => current.value !== null)

  const primary = isPrimaryWindow()
  let bound = false
  let ending = false
  /** 「下一首播放」插队后，下一次 next() 必须落到这个位置 */
  let forcedNextIndex: number | null = null
  /** 本次播放是否已经记进历史（同一首只记一次，避免每 200ms 刷一条） */
  let recordedId: number | null = null

  function bindEvents() {
    if (bound) return
    bound = true

    void api.onPlayerState((next) => {
      const ended =
        next.status === 'idle' &&
        next.positionMs === 0 &&
        (state.value.status === 'playing' || state.value.status === 'paused')
      // seek 保护期：状态照常更新，但位置用本地时钟顶掉后端旧值，防止进度条弹回。
      const guarded = shouldIgnoreBeat()
      const pos = guarded ? currentClockPos() : next.positionMs
      state.value = guarded ? { ...next, positionMs: pos } : next
      syncAudioClock(pos, next.status === 'playing')
      if (primary && next.status === 'playing') void maybeRecordHistory(next.positionMs)
      if (primary && ended && !ending) {
        ending = true
        void handleEnded().finally(() => {
          ending = false
        })
      }
    })

    void api.onPosition((tick) => {
      if (state.value.status !== 'playing') return
      // seek 保护期内心跳推的是后端旧位置，会覆盖拖动后的乐观位置，直接丢弃。
      if (shouldIgnoreBeat()) return
      syncAudioClock(tick.positionMs, true)
    })
  }

  /** 播到 5 秒才记历史：随手切歌不算，失败也不打扰播放 */
  async function maybeRecordHistory(positionMs: number) {
    const track = current.value
    if (!track || recordedId === track.id || positionMs < 5000) return
    recordedId = track.id
    try {
      await api.recordPlay(track)
    } catch {
      /* 历史写失败不影响播放 */
    }
  }

  async function handleEnded() {
    if (repeat.value === 'one') {
      await seek(0)
      await resume()
      return
    }
    // 单曲循环是用户明确选择，仍然循环；其余自动切歌受「自动下一首」控制。
    if (!useSettingsStore().settings.autoNext) return
    if (fmMode.value && index.value >= queue.value.length - 1) {
      try {
        const more = (await api.kugouFm()).map(onlineToTrack)
        if (more.length) {
          queue.value = queue.value.concat(more)
          index.value += 1
          await load(0)
          return
        }
      } catch {
        /* 续不上就按普通队列处理 */
      }
    }
    if (repeat.value === 'off' && index.value >= queue.value.length - 1) return
    try {
      await next()
    } catch {
      /* 下一首取不到地址时停在当前状态，避免整个事件回调炸掉 */
    }
  }

  /** 会话记忆：退出前的队列/曲目/进度，下次启动恢复（桌面歌词窗口队列恒空不会覆盖） */
  const SESSION_KEY = 'audigo.player.session'
  let sessionRestored = false
  let saveTimer: number | null = null

  function persistSession() {
    try {
      // 启动早期（会话还没恢复过）不能写也不能删
      if (!sessionRestored) return
      if (queue.value.length === 0 || index.value < 0) {
        // 引擎还有活跃曲目（playing/paused）时禁止清记忆：
        // 此刻前端队列可能是空的（页面刚刷新还没对上引擎状态），删了会把用户的会话毁掉
        const st = state.value.status
        if (st === 'playing' || st === 'paused') return
        localStorage.removeItem(SESSION_KEY)
        return
      }
      localStorage.setItem(
        SESSION_KEY,
        JSON.stringify({
          queue: queue.value.slice(0, 200),
          index: index.value,
          positionMs: state.value.positionMs,
          repeat: repeat.value,
          shuffle: shuffle.value,
          mode: playMode.value,
        }),
      )
    } catch {
      /* 存储失败不影响播放 */
    }
  }

  function schedulePersist() {
    if (saveTimer !== null) return
    saveTimer = window.setTimeout(() => {
      saveTimer = null
      persistSession()
    }, 1000)
  }

  function restoreSession(anchorTrackId: number | null = null, adoptPosition = true) {
    if (sessionRestored) return
    sessionRestored = true
    try {
      const raw = localStorage.getItem(SESSION_KEY)
      if (!raw) return
      const s = JSON.parse(raw) as {
        queue?: Track[]
        index?: number
        positionMs?: number
        repeat?: 'off' | 'all' | 'one'
        shuffle?: boolean
        mode?: PlayMode
      }
      if (!s.queue?.length) return
      queue.value = s.queue.slice(0, 200)
      // 后端正在播/暂停时，优先定位到它正在播的那首；空闲时用保存的 index
      let i =
        anchorTrackId !== null
          ? queue.value.findIndex((t) => t.id === anchorTrackId)
          : -1
      if (i < 0) {
        i = Math.min(Math.max(0, s.index ?? 0), queue.value.length - 1)
      }
      index.value = i
      const t = queue.value[i]
      // 恢复会话时后端可能并没有在播，歌词只会在 load() 里拉，这里补一次。
      // 后端在播但恢复出的曲目和它不一致时（队列刚换过、还没持久化），不能
      // 拿旧曲目的歌词顶上去——歌词窗口就靠 state.trackId 取词。
      if (t.id === state.value.trackId || adoptPosition) {
        void useLyricsStore().load(t.id)
      }
      if (s.mode) {
        setMode(s.mode)
      } else {
        // 旧会话只存了 repeat/shuffle，折算成新的 4 档模式
        setMode(
          s.shuffle
            ? 'shuffle'
            : s.repeat === 'one'
              ? 'one'
              : s.repeat === 'off'
                ? 'off'
                : 'all',
        )
      }
      if (!adoptPosition) return
      const pos = Math.max(0, s.positionMs ?? 0)
      // 上次退出时若已播到歌尾（或时钟溢出），进度会超出音频长度，
      // 直接恢复会导致在线流 Range 请求 416 播放失败，归零从头开始
      const safePos =
        t.durationMs > 0 && pos >= t.durationMs - 1000 ? 0 : pos
      state.value = {
        ...state.value,
        trackId: t.id,
        durationMs: t.durationMs,
        positionMs: safePos,
        error: null,
      }
      syncAudioClock(safePos, false)
    } catch {
      /* 损坏的会话数据直接忽略 */
    }
  }

  async function sync() {
    const next = await api.playerState()
    state.value = next
    syncAudioClock(next.positionMs, next.status === 'playing')
    // 仅启动首次 sync 恢复会话：
    // - 后端空闲：完整还原队列和进度
    // - 后端还在播/暂停（页面刷新、歌词窗口启动）：恢复队列并定位到正在播的歌，实时状态不覆盖
    // 歌词窗口不需要队列记忆：它的队列恒空，恢复出来的曲目可能是旧歌，
    // 会把歌词加载到错误的歌上。歌词只跟随后端推送的 state.trackId。
    if (primary && !sessionRestored) {
      const idle = next.status === 'idle'
      restoreSession(idle ? null : next.trackId, idle)
    }
  }

  async function playAt(list: Track[], i: number) {
    if (list.length === 0) return
    fmMode.value = false
    forcedNextIndex = null
    queue.value = list.slice()
    index.value = Math.max(0, Math.min(i, list.length - 1))
    await load(0)
  }

  /** 私人 FM：从这一批开始，播到末尾自动续。 */
  async function startFm(list: Track[]) {
    if (list.length === 0) return
    fmMode.value = true
    forcedNextIndex = null
    queue.value = list.slice()
    index.value = 0
    await load(0)
  }

  /** 连续取不到直链自动跳歌的计数，成功播放一次就清零；超过队列长度停手报错 */
  let autoSkipCount = 0
  /** 切歌/换歌单时旧请求可能晚返回，只有最新一次才允许真正把音频交给引擎 */
  let loadSeq = 0

  async function load(startMs = 0) {
    const track = current.value
    if (!track) return
    const seq = ++loadSeq
    recordedId = null
    state.value = { ...state.value, status: 'loading', trackId: track.id, durationMs: track.durationMs }

    // 在线曲目：先换一次性直链，再交给同一个播放引擎
    if (track.source === 'kugou' && track.hash && track.albumAudioId) {
      // 顺带把曲目元信息带给后端登记 catalog：会话恢复/重启后的队列也要能反查歌词
      const info = await api.kugouSongUrl(track.hash, track.albumAudioId, {
        title: track.title,
        artist: track.artist,
        album: track.album,
        coverUrl: track.coverUrl ?? undefined,
        durationMs: track.durationMs,
      })
      // 期间用户已切到别的歌/歌单：丢弃这份过期结果，不能让旧歌覆盖新歌
      if (seq !== loadSeq) return
      if (!info) {
        state.value = { ...state.value, status: 'error', error: '该歌曲暂无可用播放地址' }
        // 这首取不到音源（下架/VIP/风控），别卡死：自动跳下一首
        autoSkipCount += 1
        if (autoSkipCount > queue.value.length) {
          autoSkipCount = 0
          useUiStore().toast('队列里的歌曲都取不到播放地址', 'error')
          return
        }
        useUiStore().toast(`「${track.title}」暂无可用音源，自动播放下一首`, 'info')
        await next()
        return
      }
      autoSkipCount = 0
      // 播放地址拿到、catalog 已登记之后再取歌词，避免先发请求时反查不到曲目
      void useLyricsStore().load(track.id)
      const duration = info.durationMs || track.durationMs
      // 起播位置越界（接近/超出结尾）会让在线流 Range 请求 416，归零兜底
      const start = duration > 0 && startMs >= duration - 1000 ? 0 : startMs
      state.value = { ...state.value, durationMs: duration, error: null }
      // 把真实音质写回当前曲目（quality：无损/320K/128K），播放条与播放页的音质徽章才能反映实际播放音质
      const t = queue.value[index.value]
      if (t && t.id === track.id) {
        queue.value[index.value] = {
          ...t,
          bitrate: info.bitrate || t.bitrate,
          format: info.trial ? `${info.quality}·试听` : info.quality || t.format,
        }
      }
      await api.playUrl(
        info.url,
        track.id,
        start,
        duration,
        // 试听片段只有约 60 秒，绝不写缓存——否则残缺文件会占住正式缓存名，
        // 之后这首拿到完整直链也永远命中 60 秒的坏缓存
        ...(info.trial
          ? []
          : ([`${track.hash}-${info.bitrate}`, info.ext] as const)),
      )
      return
    }

    // 本地曲目也走同一套歌词加载
    void useLyricsStore().load(track.id)
    await api.play(track.path, track.id, startMs)
  }

  async function toggle() {
    bindEvents()
    if (state.value.status === 'playing') {
      await api.pause()
      spotifyLikeSyncPause()
    } else if (state.value.status === 'paused') {
      await api.resume()
    } else if (current.value) {
      await load(state.value.positionMs)
    }
  }

  /** 暂停后立刻用本地位置校准，避免 UI 停在旧锚点 */
  function spotifyLikeSyncPause() {
    syncAudioClock(state.value.positionMs, false)
  }

  async function resume() {
    await api.resume()
  }

  async function pause() {
    if (state.value.status === 'playing') {
      await api.pause()
      spotifyLikeSyncPause()
    }
  }

  async function seek(positionMs: number) {
    const duration = state.value.durationMs || 0
    // 取整：后端 seek 参数是 u64，小数会被 Tauri 拒绝（命令根本不会执行）
    const clamped = Math.max(
      0,
      Math.round(duration > 0 ? Math.min(positionMs, duration - 1) : positionMs),
    )
    // 冻结时钟在目标位置并开启保护期，挡住后端旧位置心跳。
    predictSeek(clamped)

    // 无论前端状态如何都调用后端 seek：
    // - 后端在播（包括热重载后前端状态丢失、但音频线程还在播的失联场景）：真正跳转；
    // - 后端空闲：返回当前位置，下面按拖动目标校准，进度条停在用户要的位置。
    // 绝不能因为前端 status=idle 就跳过——那会让后端心跳把位置弹回去。
    try {
      const landed = await api.seek(clamped)
      // 后端在播且跳转成功时落点≈目标；空闲/失败时落点可能是 0 或旧位置，
      // 这种情况相信拖动目标，避免被错误落点弹回。
      const ok = landed >= 0 && Math.abs(landed - clamped) <= 1500
      const finalPos = ok ? landed : clamped
      settleSeek(finalPos, state.value.status === 'playing')
      state.value = { ...state.value, positionMs: finalPos }
    } catch (err) {
      // 后端异常：留在目标位置，进度条不倒退。
      console.error('[seek] 调用后端失败', err)
      settleSeek(clamped, state.value.status === 'playing')
      state.value = { ...state.value, positionMs: clamped }
    }
  }

  async function next() {
    if (queue.value.length === 0) return
    if (forcedNextIndex !== null && forcedNextIndex < queue.value.length) {
      const at = forcedNextIndex
      forcedNextIndex = null
      index.value = at
      await load(0)
      return
    }
    forcedNextIndex = null
    if (shuffle.value && queue.value.length > 1) {
      let n = index.value
      while (n === index.value) n = Math.floor(Math.random() * queue.value.length)
      index.value = n
    } else {
      index.value = (index.value + 1) % queue.value.length
    }
    await load(0)
  }

  async function prev() {
    if (!queue.value.length) return
    forcedNextIndex = null
    index.value = (index.value - 1 + queue.value.length) % queue.value.length
    await load(0)
  }

  async function setVolume(volume: number) {
    const v = Math.max(0, Math.min(100, Math.round(volume)))
    state.value = { ...state.value, volume: v, muted: v === 0 }
    await api.setVolume(v)
  }

  async function toggleMute() {
    const muted = !state.value.muted
    state.value = { ...state.value, muted }
    await api.setMuted(muted)
  }

  const MODE_ORDER: PlayMode[] = ['all', 'one', 'off', 'shuffle']

  /** 统一设置播放模式：repeat/shuffle 为派生值，自动跟随 */
  function setMode(mode: PlayMode) {
    playMode.value = mode
  }

  function cycleMode() {
    const at = MODE_ORDER.indexOf(playMode.value)
    setMode(MODE_ORDER[(at + 1) % MODE_ORDER.length])
  }

  function enqueue(track: Track) {
    queue.value = queue.value.concat(track)
  }

  /** 插到当前播放位置后面；还没有队列时，直接作为第一首开始。 */
  function playNext(track: Track) {
    if (!queue.value.length || index.value < 0) {
      queue.value = [track]
      index.value = 0
      forcedNextIndex = null
      void load(0)
      return
    }
    const at = Math.min(index.value + 1, queue.value.length)
    const nextQueue = queue.value.slice()
    nextQueue.splice(at, 0, track)
    queue.value = nextQueue
    forcedNextIndex = at
  }

  function clearQueue() {
    queue.value = []
    index.value = -1
    forcedNextIndex = null
    state.value = { ...initial }
    useLyricsStore().reset()
    persistSession()
  }

  // 会话持久化：曲目/模式变化立即存，进度 1s 节流存，窗口关闭兜底存
  watch(current, () => persistSession())
  watch(playMode, () => persistSession())
  watch(state, schedulePersist)
  window.addEventListener('beforeunload', persistSession)

  return {
    state,
    queue,
    index,
    repeat,
    shuffle,
    playMode,
    fmMode,
    current,
    isPlaying,
    isPaused,
    hasTrack,
    bindEvents,
    sync,
    playAt,
    startFm,
    load,
    toggle,
    resume,
    pause,
    seek,
    next,
    prev,
    setVolume,
    toggleMute,
    setMode,
    cycleMode,
    enqueue,
    playNext,
    clearQueue,
  }
})

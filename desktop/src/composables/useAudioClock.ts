import { ref } from 'vue'

/**
 * 全局播放时钟：后端 10Hz 锚点 + 本地 rAF 插值，输出 60fps 平滑时间。
 * 组件只能读 position，不允许自己算进度。
 */
const position = ref(0)

let anchorPos = 0
let anchorAt = 0
let playing = false
let raf = 0
/**
 * seek 预测保护期截止时刻（performance.now 毫秒）。
 * 拖动后先把时钟冻结在目标位置、开启保护期，期间忽略后端心跳（它推的是旧位置）。
 * 等 api.seek 拿到引擎真实落点后再解冻、校准。
 * 保护期要长于后端 seek 的等待上限（2s），否则慢速在线流会在确认前被旧心跳弹回。
 */
let guardUntil = 0

function loop() {
  if (playing) {
    position.value = anchorPos + (performance.now() - anchorAt)
  }
  raf = requestAnimationFrame(loop)
}

export function startAudioClock(): void {
  if (!raf) raf = requestAnimationFrame(loop)
}

/** 收到后端锚点或播放/暂停/seek 时调用 */
export function syncAudioClock(pos: number, isPlaying: boolean): void {
  anchorPos = pos
  anchorAt = performance.now()
  playing = isPlaying
  position.value = pos
}

/**
 * 拖动进度条：把时钟冻结在目标位置并开启保护期。
 * 冻结（而非继续本地走时）是为了避免慢速 seek 期间时间走太远、确认后又要倒退。
 * @param guardMs 保护时长，需大于后端 seek 等待上限（2s）
 */
export function predictSeek(pos: number, guardMs = 3000): void {
  syncAudioClock(pos, false)
  guardUntil = performance.now() + guardMs
}

/** 心跳是否处于 seek 保护期内（应忽略） */
export function shouldIgnoreBeat(): boolean {
  return performance.now() < guardUntil
}

/**
 * seek 完成：用引擎真实落点校准并恢复走时。
 * 另留 400ms 稳定期，挡住在途的旧心跳在解冻瞬间把位置盖掉。
 */
export function settleSeek(actual: number, isPlaying: boolean): void {
  syncAudioClock(actual, isPlaying)
  guardUntil = performance.now() + 400
}

/** 读取当前时钟位置（保护期内 state 事件用它顶掉后端旧位置） */
export function currentClockPos(): number {
  return position.value
}

export function useAudioClock() {
  return { position }
}

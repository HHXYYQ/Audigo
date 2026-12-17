import type { LyricLine } from '@/api/types'

/** 行结束后留一点宽容时间再取消高亮，避免相邻两句之间短暂闪烁 */
export const GAP_GRACE_MS = 1000

/** 最后一个 startMs <= t 的行；t 在首句之前返回 -1 */
export function findLine(lines: LyricLine[], t: number): number {
  let lo = 0
  let hi = lines.length - 1
  let ans = -1
  while (lo <= hi) {
    const mid = (lo + hi) >> 1
    if (lines[mid].startMs <= t) {
      ans = mid
      lo = mid + 1
    } else {
      hi = mid - 1
    }
  }
  return ans
}

/** t 之后最近的一行（尚未开始的下一句）；没有则返回 -1 */
export function findNext(lines: LyricLine[], t: number): number {
  let lo = 0
  let hi = lines.length - 1
  let ans = -1
  while (lo <= hi) {
    const mid = (lo + hi) >> 1
    if (lines[mid].startMs > t) {
      ans = mid
      hi = mid - 1
    } else {
      lo = mid + 1
    }
  }
  return ans
}

/**
 * 当前应当高亮的行。KRC/LRC 的 endMs 是最后一个字的时间；
 * 一句唱完后如果迟迟不进下一句（前奏/间奏），返回 -1 表示无高亮。
 */
export function activeLineIndex(lines: LyricLine[], t: number): number {
  if (lines.length === 0) return -1
  const idx = findLine(lines, t)
  if (idx < 0) return -1
  const line = lines[idx]
  const nextStart = idx + 1 < lines.length ? lines[idx + 1].startMs : Infinity
  const lineEnd = line.endMs > line.startMs ? Math.min(line.endMs, nextStart) : nextStart
  if (t > lineEnd + GAP_GRACE_MS && t < nextStart) return -1
  return idx
}

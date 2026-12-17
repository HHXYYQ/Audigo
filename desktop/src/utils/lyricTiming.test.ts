import { describe, expect, it } from 'vitest'
import type { LyricLine } from '@/api/types'
import { activeLineIndex, findNext, findLine } from './lyricTiming'

function line(startMs: number, endMs: number, text: string): LyricLine {
  return { startMs, endMs, text, words: [] }
}

// 复原《大风吹 (Live)》里那段「片头空档」：制作名单被压缩到 1.19s，
// (欢迎来到九零年代) 结束于 4.6s，第一句要 22.5s 才开唱。
const lines = [
  line(0, 45, '大风吹 (Live) - 伍珂玥/Supper Moment'),
  line(45, 105, '词：刘昊霖'),
  line(1190, 4606, '(欢迎来到九零年代)'),
  line(22542, 25092, '取一杯天上的水'),
  line(25567, 29190, '照着明月人世间晃呀晃'),
]

describe('歌词高亮时间窗', () => {
  it('首句之前不高亮任何行', () => {
    expect(findLine(lines, -1)).toBe(-1)
    expect(activeLineIndex(lines, -1)).toBe(-1)
  })

  it('片头空档里不把上一句一直高亮着', () => {
    expect(activeLineIndex(lines, 2000)).toBe(2)
    expect(activeLineIndex(lines, 4606 + 1000)).toBe(2)
    expect(activeLineIndex(lines, 15000)).toBe(-1)
  })

  it('空档期滚动锚点指向即将开始的下一句', () => {
    expect(findNext(lines, 15000)).toBe(3)
    expect(findNext(lines, 25000)).toBe(4)
    expect(findNext(lines, 30000)).toBe(-1)
  })

  it('开唱后高亮当前行，小间隔不闪烁', () => {
    expect(activeLineIndex(lines, 22542)).toBe(3)
    expect(activeLineIndex(lines, 25300)).toBe(3)
    expect(activeLineIndex(lines, 26000)).toBe(4)
  })

  it('LRC 行（无 endMs）保持到下一句开始，不会提前熄灭', () => {
    const lrc = [line(0, 0, '第一句'), line(20000, 0, '第二句')]
    expect(activeLineIndex(lrc, 1000)).toBe(0)
    expect(activeLineIndex(lrc, 15000)).toBe(0)
    expect(activeLineIndex(lrc, 20000)).toBe(1)
  })
})

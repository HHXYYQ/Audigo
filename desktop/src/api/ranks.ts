import type { Rank } from './types'

/**
 * v3 榜单接口只下发风格类榜单，TOP500 / 飙升 / 新歌 / 内地这几个主榜不在列表里，
 * 但 /rank/song?rankid=… 依然能取到歌，所以在前端补齐元信息。
 */
export const EXTRA_RANKS: Rank[] = [
  { rankId: 8888, name: 'TOP500', coverUrl: '', update: '每天更新', intro: '酷狗 TOP500，按热度排序', playTimes: 0 },
  { rankId: 6666, name: '飙升榜', coverUrl: '', update: '每天更新', intro: '上升最快的歌', playTimes: 0 },
  { rankId: 74534, name: '新歌榜', coverUrl: '', update: '每天更新', intro: '新歌速递', playTimes: 0 },
  { rankId: 31308, name: '内地榜', coverUrl: '', update: '每周更新', intro: '内地热门单曲', playTimes: 0 },
]

export function mergeRanks(list: Rank[]): Rank[] {
  const ids = new Set(list.map((r) => r.rankId))
  return [...EXTRA_RANKS.filter((r) => !ids.has(r.rankId)), ...list]
}

export function rankName(rankId: number): string {
  return EXTRA_RANKS.find((r) => r.rankId === rankId)?.name ?? `榜单 ${rankId}`
}

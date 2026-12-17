/** 毫秒 → m:ss / h:mm:ss */
export function formatDuration(ms: number | null | undefined): string {
  if (!ms || ms < 0) return '--:--'
  const total = Math.floor(ms / 1000)
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  return `${m}:${String(s).padStart(2, '0')}`
}

/** 文件体积 */
export function formatSize(bytes: number): string {
  if (bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB']
  const i = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)))
  return `${(bytes / 1024 ** i).toFixed(i === 0 ? 0 : 1)} ${units[i]}`
}

/** 相对时间 */
export function formatRelative(ts: number): string {
  const diff = Date.now() - ts
  const day = 86400000
  if (diff < 60000) return '刚刚'
  if (diff < 3600000) return `${Math.floor(diff / 60000)} 分钟前`
  if (diff < day) return `${Math.floor(diff / 3600000)} 小时前`
  if (diff < day * 30) return `${Math.floor(diff / day)} 天前`
  const d = new Date(ts)
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

/** 音质标签：通俗易懂分级（无损/Hi-Res 无损/320K/128K），取不到信息返回空（不显示占位） */
export function qualityLabel(track: {
  format: string | null
  bitDepth: number | null
  sampleRate: number | null
  bitrate: number | null
}): string {
  const fmt = (track.format || '').toLowerCase()
  // 码率单位是 bps（酷狗/本地一致），换算成 kbps
  const kbps = track.bitrate ? Math.round(track.bitrate / 1000) : 0
  if (track.bitDepth && track.sampleRate) {
    const hires = track.bitDepth > 16 || track.sampleRate > 48000
    return hires ? 'Hi-Res 无损' : '无损'
  }
  // 在线歌曲播放后写回的友好标签直接用（试听片段带 ·试听 后缀）
  if (
    ['无损', '320K', '128K', 'Hi-Res'].includes(track.format || '') ||
    track.format?.endsWith('·试听')
  ) {
    return track.format as string
  }
  // 本地文件：无损容器直接叫"无损"
  if (['flac', 'wav', 'alac', 'ape'].includes(fmt)) return '无损'
  if (kbps) return `${kbps}K`
  if (fmt && fmt !== '在线') return (track.format as string).toUpperCase()
  return ''
}

export function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v))
}

/** 播放次数：1.2 亿 / 834.5 万 / 2134 */
export function formatCount(n: number): string {
  if (!n || n < 0) return '0'
  if (n >= 100_000_000) return `${(n / 100_000_000).toFixed(1)}亿`
  if (n >= 10_000) return `${(n / 10_000).toFixed(1)}万`
  return String(Math.round(n))
}

import { ref, watch, type Ref } from 'vue'

const cache = new Map<string, string>()

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value))
}

function rgbToHsl(r: number, g: number, b: number) {
  r /= 255
  g /= 255
  b /= 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const l = (max + min) / 2
  if (max === min) return { h: 0, s: 0, l }
  const d = max - min
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
  let h = 0
  if (max === r) h = (g - b) / d + (g < b ? 6 : 0)
  else if (max === g) h = (b - r) / d + 2
  else h = (r - g) / d + 4
  return { h: h * 60, s, l }
}

function hslToHex(h: number, s: number, l: number) {
  const sat = clamp(s, 0, 1)
  const lig = clamp(l, 0, 1)
  const c = (1 - Math.abs(2 * lig - 1)) * sat
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1))
  const m = lig - c / 2
  let r = 0
  let g = 0
  let b = 0
  if (h < 60) [r, g, b] = [c, x, 0]
  else if (h < 120) [r, g, b] = [x, c, 0]
  else if (h < 180) [r, g, b] = [0, c, x]
  else if (h < 240) [r, g, b] = [0, x, c]
  else if (h < 300) [r, g, b] = [x, 0, c]
  else [r, g, b] = [c, 0, x]
  const toHex = (n: number) =>
    Math.round((n + m) * 255)
      .toString(16)
      .padStart(2, '0')
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`
}

/**
 * 从封面取一个可读的强调色：按色相分组投票，取占比最高的一组求均值，
 * 再把饱和度压到 45% 左右、亮度抬到 55%，避免封面太暗时字看不清。
 */
function extractAccent(img: HTMLImageElement): string | null {
  const size = 36
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = size
  const ctx = canvas.getContext('2d', { willReadFrequently: true })
  if (!ctx) return null
  ctx.drawImage(img, 0, 0, size, size)
  const data = ctx.getImageData(0, 0, size, size).data
  const buckets = new Map<number, { r: number; g: number; b: number; n: number }>()
  for (let i = 0; i < data.length; i += 4) {
    const a = data[i + 3]
    if (a < 200) continue
    const r = data[i]
    const g = data[i + 1]
    const b = data[i + 2]
    const hsl = rgbToHsl(r, g, b)
    if (hsl.l < 0.12 || hsl.l > 0.88 || hsl.s < 0.12) continue
    const bucket = Math.round(hsl.h / 30) % 12
    const item = buckets.get(bucket) ?? { r: 0, g: 0, b: 0, n: 0 }
    item.r += r
    item.g += g
    item.b += b
    item.n += 1
    buckets.set(bucket, item)
  }
  let best: { r: number; g: number; b: number; n: number } | null = null
  for (const item of buckets.values()) {
    if (!best || item.n > best.n) best = item
  }
  if (!best || best.n < 12) return null
  const hsl = rgbToHsl(best.r / best.n, best.g / best.n, best.b / best.n)
  if (hsl.s < 0.16) return null
  return hslToHex(hsl.h, 0.45, 0.56)
}

export function useCoverAccent(source: Ref<string | null | undefined>) {
  const accent = ref<string | null>(null)

  watch(
    source,
    (src, _previous, onCleanup) => {
      let cancelled = false
      onCleanup(() => {
        cancelled = true
      })
      if (!src) {
        accent.value = null
        return
      }
      const cached = cache.get(src)
      if (cached) {
        accent.value = cached
        return
      }
      const img = new Image()
      img.crossOrigin = 'anonymous'
      img.onload = () => {
        if (cancelled) return
        try {
          const color = extractAccent(img)
          if (color) {
            cache.set(src, color)
            accent.value = color
          }
        } catch {
          // 取不到颜色（跨域或解码失败）就继续用默认品牌色
        }
      }
      img.onerror = () => {
        if (!cancelled) accent.value = null
      }
      img.src = src
    },
    { immediate: true },
  )

  return accent
}

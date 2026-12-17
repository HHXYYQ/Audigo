<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useAudioClock } from '@/composables/useAudioClock'
import { useCoverAccent } from '@/composables/useCoverAccent'
import { usePlayerStore } from '@/stores/player'
import { useSettingsStore } from '@/stores/settings'
import type { LyricLine, LyricWord } from '@/api/types'

const props = withDefaults(
  defineProps<{
    lines: LyricLine[]
    activeIndex: number
    /** 滚动锚点：间奏空档时 activeIndex 为 -1，用它定位到即将开始的那一句 */
    focusIndex?: number
    compact?: boolean
  }>(),
  { compact: false, focusIndex: -1 },
)

const emit = defineEmits<{ seek: [ms: number] }>()

const anchorIndex = computed(() =>
  props.activeIndex >= 0 ? props.activeIndex : props.focusIndex,
)

const container = ref<HTMLElement | null>(null)
const { position } = useAudioClock()
const player = usePlayerStore()
const settings = useSettingsStore()
const coverAccent = useCoverAccent(computed(() => player.current?.coverUrl ?? null))
const lyricsStyle = computed(() => {
  const configured = settings.settings.lyricColor
  const accent =
    configured && configured.toLowerCase() !== '#00a6ff' ? configured : (coverAccent.value ?? configured)
  return { '--lyric-accent': accent || 'var(--brand)' }
})
let userScrolling = false
let scrollTimer = 0

function wordClass(word: LyricWord): string {
  if (position.value >= word.endMs) return 'w is-done'
  if (position.value >= word.startMs) return 'w is-singing'
  return 'w'
}

async function scrollToActive() {
  if (userScrolling || !container.value) return
  await nextTick()
  const nodes = container.value.querySelectorAll<HTMLElement>('.lyric-line')
  const el = nodes[anchorIndex.value]
  if (!el) return
  const top = el.offsetTop - container.value.clientHeight / 2 + el.clientHeight / 2
  container.value.scrollTo({ top, behavior: 'smooth' })
}

function onUserScroll() {
  userScrolling = true
  window.clearTimeout(scrollTimer)
  scrollTimer = window.setTimeout(() => {
    userScrolling = false
    void scrollToActive()
  }, 2600)
}

watch(anchorIndex, scrollToActive)
watch(() => props.lines, scrollToActive)
onMounted(scrollToActive)
</script>

<template>
  <div
    ref="container"
    class="lyrics"
    :class="{ 'is-compact': compact }"
    :style="lyricsStyle"
    @wheel.passive="onUserScroll"
  >
    <div class="lyrics-inner">
      <p
        v-for="(line, i) in lines"
        :key="i"
        class="lyric-line"
        :class="{
          'is-active': i === activeIndex,
          'is-past': anchorIndex >= 0 && i < anchorIndex,
          'is-near': anchorIndex >= 0 && Math.abs(i - anchorIndex) <= 2,
        }"
        @click="emit('seek', line.startMs)"
      >
        <template v-if="i === activeIndex && line.words.length">
          <span v-for="(w, wi) in line.words" :key="wi" :class="wordClass(w)">
            {{ w.text }}
          </span>
        </template>
        <template v-else>{{ line.text || '♪' }}</template>
      </p>
      <p v-if="!lines.length" class="lyric-empty">暂无歌词</p>
    </div>
  </div>
</template>

<style scoped>
.lyrics {
  height: 100%;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 40% 6% 45%;
  scrollbar-width: none;
  -webkit-mask-image: linear-gradient(180deg, transparent 0%, #000 20%, #000 80%, transparent 100%);
  mask-image: linear-gradient(180deg, transparent 0%, #000 20%, #000 80%, transparent 100%);
}
.lyrics::-webkit-scrollbar {
  display: none;
}
.lyrics-inner {
  display: flex;
  flex-direction: column;
  gap: 22px;
}
.lyric-line {
  font-family:
    'Segoe UI Variable',
    'MiSans',
    'HarmonyOS Sans SC',
    'Microsoft YaHei UI',
    var(--font);
  font-size: 22px;
  letter-spacing: 0.2px;
  line-height: 1.4;
  font-weight: 500;
  color: rgba(255, 255, 255, 0.3);
  text-align: center;
  transition:
    color var(--dur-slow) var(--ease),
    font-size var(--dur-slow) var(--ease),
    opacity var(--dur-slow) var(--ease);
  opacity: 1;
  cursor: pointer;
  transform-origin: center;
}
.lyric-line:hover {
  color: rgba(255, 255, 255, 0.66);
}
.lyric-line.is-past {
  color: rgba(255, 255, 255, 0.26);
}
.lyric-line.is-near {
  color: rgba(255, 255, 255, 0.42);
}
.lyric-line.is-past.is-near {
  color: rgba(255, 255, 255, 0.32);
}
.lyric-line.is-active {
  color: rgba(255, 255, 255, 0.96);
  font-size: 30px;
  font-weight: 700;
  opacity: 1;
  text-shadow:
    0 2px 12px rgba(0, 0, 0, 0.35),
    0 0 30px color-mix(in srgb, var(--lyric-accent, var(--brand)) 38%, transparent);
}
.lyric-line .w {
  color: rgba(255, 255, 255, 0.58);
  transition: color 120ms linear;
}
.lyric-line .w.is-done {
  color: rgba(255, 255, 255, 0.96);
}
.lyric-line .w.is-singing {
  color: var(--lyric-accent, var(--brand));
  text-shadow: 0 0 18px color-mix(in srgb, var(--lyric-accent, var(--brand)) 45%, transparent);
}
.lyric-empty {
  text-align: center;
  color: var(--text-3);
  font-size: 13px;
}

/* 紧凑模式（右侧面板） */
.is-compact {
  padding: 34px 10px;
}
.is-compact .lyrics-inner {
  gap: 14px;
}
.is-compact .lyric-line {
  font-size: 13.5px;
  line-height: 1.45;
}
.is-compact .lyric-line.is-active {
  font-size: 16px;
}
</style>

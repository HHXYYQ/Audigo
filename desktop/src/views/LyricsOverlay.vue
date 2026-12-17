<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { usePlayerStore } from '@/stores/player'
import { useLyricsStore } from '@/stores/lyrics'
import { useSettingsStore } from '@/stores/settings'
import { useAudioClock } from '@/composables/useAudioClock'

const player = usePlayerStore()
const lyrics = useLyricsStore()
const settings = useSettingsStore()
const route = useRoute()
const { position } = useAudioClock()

const isTaskbar = computed(() => route.name === 'taskbar')
const hovering = ref(false)
const locked = ref(false)

/** 桌面歌词只跟随用户设置的颜色，不再从封面随机取色。 */
const accent = computed(() => settings.settings.lyricColor || '#13bcfd')
const overlayStyle = computed(() => ({
  // 酷狗的字号是直接生效的，不再额外乘 0.86；窗口已经加宽到 900。
  '--overlay-font-size': `${Math.min(42, Math.max(24, Math.round(settings.settings.lyricFontSize)))}px`,
  '--overlay-accent': accent.value,
}))
const lines = computed(() => lyrics.doc?.lines ?? [])

/** LRC 开头常有「丁当 - 猜不透 / 作词：黄婷 / 作曲：林迈可」这类制作信息，不能当歌词唱。 */
const CREDIT_RE = /^(作词|作曲|编曲|制作人|出品|监制|录音|混音|母带|和声|演唱|歌手|词|曲)[：:]/
function isCreditLine(index: number): boolean {
  const text = lines.value[index]?.text.trim() ?? ''
  if (!text) return true
  if (CREDIT_RE.test(text)) return true
  return index === 0 && /^[^：:]{1,20}\s*[-–—]\s*[^：:]{1,20}$/.test(text)
}
function firstLyricIndex(from: number): number {
  for (let i = Math.max(0, from); i < lines.value.length; i++) {
    if (!isCreditLine(i)) return i
  }
  return -1
}

const activeIndex = computed(() => {
  // 间奏空档没有正在唱的行（activeIndex = -1）：桌面歌词改为预告即将开始的那一句，
  // 避免整个歌词窗在长间奏里变成空白
  const from = lyrics.activeIndex >= 0 ? lyrics.activeIndex : lyrics.focusIndex
  return from >= 0 ? firstLyricIndex(from) : -1
})
const active = computed(() => (activeIndex.value >= 0 ? lines.value[activeIndex.value] : null))
const next = computed(() =>
  activeIndex.value >= 0 && activeIndex.value + 1 < lines.value.length
    ? lines.value[activeIndex.value + 1]
    : null,
)
const currentText = computed(() => active.value?.text ?? '')

/** 双行时优先显示翻译；没有翻译就显示下一句，和酷狗的 Translte 层一致。 */
const secondaryText = computed(() => {
  const translated = lyrics.doc?.translation?.[activeIndex.value]?.trim()
  if (translated && translated !== active.value?.text) return translated
  return next.value?.text ?? ''
})

function wordDone(start: number): boolean {
  return position.value >= start
}

/** 鼠标进入整个歌词窗口才显示细工具条，移开就只剩歌词。 */
function setHover(value: boolean) {
  if (!isTaskbar.value) hovering.value = value
}

/** 桌面歌词整块都能按住拖；锁定后拖动不生效。 */
function beginDrag(event: PointerEvent) {
  if (isTaskbar.value || locked.value || event.button !== 0) return
  void getCurrentWindow().startDragging()
}

function toggleLock() {
  locked.value = !locked.value
}

async function closeOverlay() {
  await settings.setLyricsWindow('desktop', false)
}

watch(
  () => player.state.trackId,
  (id) => {
    if (id != null) void lyrics.load(id)
  },
  { immediate: true },
)

onMounted(() => {
  document.documentElement.dataset.overlay = '1'
  player.bindEvents()
  // 窗口是后开的，事件不会重放，主动拉一次当前播放状态
  void player.sync()
})
</script>

<template>
  <div
    class="overlay-root"
    :class="{ 'is-taskbar': isTaskbar, 'is-draggable': !isTaskbar, 'is-hovered': hovering }"
    :style="overlayStyle"
    @pointerdown="beginDrag"
    @pointerenter="setHover(true)"
    @pointerleave="setHover(false)"
  >
    <div v-if="!isTaskbar" class="overlay-tools" @pointerdown.stop>
      <button
        class="ot-btn"
        :class="{ 'is-on': locked }"
        :title="locked ? '解锁歌词' : '锁定歌词'"
        :aria-label="locked ? '解锁歌词' : '锁定歌词'"
        @click="toggleLock"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <rect x="5" y="10.5" width="14" height="10" rx="2.2" />
          <path d="M8.2 10.5V7.4a3.8 3.8 0 0 1 7.6 0v3.1" />
          <circle cx="12" cy="15.3" r="1.2" />
        </svg>
      </button>
      <span class="ot-sep" />
      <button class="ot-btn" title="上一首" aria-label="上一首" @click="player.prev()">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M6 5v14" />
          <path d="M18.5 5.5 8.5 12l10 6.5z" />
        </svg>
      </button>
      <button
        class="ot-btn"
        :title="player.isPlaying ? '暂停' : '播放'"
        :aria-label="player.isPlaying ? '暂停' : '播放'"
        @click="player.toggle()"
      >
        <svg v-if="player.isPlaying" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M9 5.2v13.6M15 5.2v13.6" />
        </svg>
        <svg v-else viewBox="0 0 24 24" aria-hidden="true">
          <path d="M8 4.8 19.2 12 8 19.2z" />
        </svg>
      </button>
      <button class="ot-btn" title="下一首" aria-label="下一首" @click="player.next()">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M18 5v14" />
          <path d="M5.5 5.5 15.5 12l-10 6.5z" />
        </svg>
      </button>
      <span class="ot-sep" />
      <button class="ot-btn" title="关闭桌面歌词" aria-label="关闭桌面歌词" @click="closeOverlay">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
        </svg>
      </button>
    </div>

    <div class="overlay-copy">
      <div class="overlay-line">
        <template v-if="active && active.words.length">
          <span
            v-for="(w, i) in active.words"
            :key="i"
            class="ow"
            :class="{
              'is-done': wordDone(w.startMs),
              'is-singing': position >= w.startMs && position < w.endMs,
            }"
          >{{ w.text }}</span>
        </template>
        <template v-else>{{ currentText }}</template>
      </div>
      <div v-if="!isTaskbar" class="overlay-next">{{ secondaryText }}</div>
    </div>
  </div>
</template>

<style>
html[data-overlay],
html[data-overlay] body,
html[data-overlay] #app {
  background: transparent !important;
}
</style>

<style scoped>
.overlay-root {
  box-sizing: border-box;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  padding: 0;
  background: transparent;
  text-align: center;
}
.overlay-root.is-draggable {
  cursor: grab;
  user-select: none;
}
.overlay-root.is-draggable:active {
  cursor: grabbing;
}

/* 酷狗的工具条是独立浮层：只有 32px 高，歌词本身始终透明。 */
.overlay-tools {
  position: absolute;
  top: 6px;
  left: 50%;
  z-index: 5;
  display: flex;
  align-items: center;
  gap: 2px;
  height: 32px;
  padding: 0 6px;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 16px;
  background: rgba(12, 12, 16, 0.82);
  box-shadow:
    0 10px 26px rgba(0, 0, 0, 0.38),
    inset 0 1px 0 rgba(255, 255, 255, 0.06);
  opacity: 0;
  pointer-events: none;
  transform: translate(-50%, -3px);
  backdrop-filter: blur(14px) saturate(1.1);
  transition:
    opacity 160ms ease,
    transform 160ms ease;
}
.overlay-root.is-hovered .overlay-tools {
  opacity: 1;
  pointer-events: auto;
  transform: translate(-50%, 0);
}
.ot-btn {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: rgba(255, 255, 255, 0.78);
  cursor: pointer;
  transition:
    color 120ms ease,
    background-color 120ms ease;
}
.ot-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}
.ot-btn.is-on {
  color: var(--overlay-accent, #13bcfd);
}
.ot-btn svg {
  width: 16px;
  height: 16px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.7;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.ot-btn svg path[d^='M8 4.8'],
.ot-btn svg path[d^='M18.5'],
.ot-btn svg path[d^='M5.5'] {
  fill: currentColor;
  stroke: none;
}
.ot-btn svg rect {
  fill: none;
}
.ot-btn svg rect[x='6.5'] {
  fill: currentColor;
  stroke: none;
}
.ot-sep {
  width: 1px;
  height: 16px;
  margin: 0 3px;
  background: rgba(255, 255, 255, 0.13);
}

.overlay-copy {
  position: relative;
  z-index: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 100%;
  max-width: 100%;
  padding: 20px 16px 8px;
}
.overlay-line {
  position: relative;
  max-width: 100%;
  overflow: hidden;
  font-family:
    'Segoe UI Variable',
    'MiSans',
    'HarmonyOS Sans SC',
    'Microsoft YaHei UI',
    var(--font);
  font-size: var(--overlay-font-size, 36px);
  font-weight: 500;
  letter-spacing: 0.5px;
  line-height: 1.18;
  color: rgba(255, 255, 255, 0.96);
  text-overflow: ellipsis;
  -webkit-text-stroke: 1px rgba(0, 0, 0, 0.55);
  text-shadow:
    0 2px 7px rgba(0, 0, 0, 0.58),
    0 0 2px rgba(0, 0, 0, 0.5);
  white-space: nowrap;
}
.overlay-line .ow {
  color: rgba(255, 255, 255, 0.9);
  transition: color 110ms linear;
}
/* 已播放是浅一档的强调色，当前字用原色；和酷狗的“已播放/未播放”两色一致。 */
.overlay-line .ow.is-done {
  color: color-mix(in srgb, var(--overlay-accent, #13bcfd) 58%, #fff);
}
.overlay-line .ow.is-singing {
  color: var(--overlay-accent, #13bcfd);
  filter: drop-shadow(0 0 7px color-mix(in srgb, var(--overlay-accent, #13bcfd) 38%, transparent));
}
.overlay-next {
  position: relative;
  max-width: 86%;
  overflow: hidden;
  font-family:
    'Segoe UI Variable',
    'MiSans',
    'HarmonyOS Sans SC',
    'Microsoft YaHei UI',
    var(--font);
  font-size: 22px;
  font-weight: 500;
  letter-spacing: 0.2px;
  line-height: 1.3;
  color: rgba(255, 255, 255, 0.66);
  text-overflow: ellipsis;
  -webkit-text-stroke: 0.6px rgba(0, 0, 0, 0.5);
  text-shadow:
    0 1px 3px rgba(0, 0, 0, 0.85),
    0 0 2px rgba(0, 0, 0, 0.45);
  white-space: nowrap;
}

/* 任务栏：40px 单行，和酷狗 TaskbarLyricForm 一样只留一行字。 */
.overlay-root.is-taskbar {
  flex-direction: row;
  gap: 0;
  padding: 0 16px;
  background: transparent;
}
.overlay-root.is-taskbar .overlay-copy {
  display: contents;
  padding: 0;
}
.overlay-root.is-taskbar .overlay-line {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  overflow: hidden;
  font-size: 20px;
  font-weight: 600;
  letter-spacing: 0.3px;
  line-height: 40px;
  color: rgba(255, 255, 255, 0.96);
  text-overflow: ellipsis;
  -webkit-text-stroke: 0.75px rgba(0, 0, 0, 0.5);
  text-shadow:
    0 1px 3px rgba(0, 0, 0, 0.7),
    0 0 2px rgba(0, 0, 0, 0.35);
}
.overlay-root.is-taskbar .overlay-line .ow {
  color: rgba(255, 255, 255, 0.94);
}
.overlay-root.is-taskbar .overlay-line .ow.is-done {
  color: color-mix(in srgb, var(--overlay-accent, #13bcfd) 58%, #fff);
}
.overlay-root.is-taskbar .overlay-line .ow.is-singing {
  color: var(--overlay-accent, #13bcfd);
  filter: none;
}

/* 任务栏在 Windows 浅色主题下是浅色亚克力，白字会发灰；酷狗也是按明暗两套配色走的。 */
@media (prefers-color-scheme: light) {
  .overlay-root.is-taskbar .overlay-line {
    color: rgba(9, 15, 23, 0.88);
    -webkit-text-stroke: 0.5px rgba(255, 255, 255, 0.62);
    text-shadow:
      0 1px 2px rgba(255, 255, 255, 0.6),
      0 0 3px rgba(255, 255, 255, 0.35);
  }
  .overlay-root.is-taskbar .overlay-line .ow {
    color: rgba(9, 15, 23, 0.84);
  }
  .overlay-root.is-taskbar .overlay-line .ow.is-done {
    color: color-mix(in srgb, var(--overlay-accent, #13bcfd) 58%, #001523);
  }
  .overlay-root.is-taskbar .overlay-line .ow.is-singing {
    color: color-mix(in srgb, var(--overlay-accent, #13bcfd) 52%, #001523);
  }
}
</style>

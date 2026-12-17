<script setup lang="ts">
import { computed, ref } from 'vue'
import { useAudioClock } from '@/composables/useAudioClock'
import { formatDuration } from '@/utils'

const props = defineProps<{
  durationMs: number
}>()

const emit = defineEmits<{ seek: [positionMs: number] }>()

const { position } = useAudioClock()
const track = ref<HTMLElement | null>(null)
const dragging = ref(false)
const dragValue = ref(0)
const hovering = ref(false)

const current = computed(() =>
  dragging.value ? dragValue.value : Math.min(position.value, props.durationMs || 0),
)
const ratio = computed(() =>
  props.durationMs > 0 ? Math.min(1, Math.max(0, current.value / props.durationMs)) : 0,
)
const hoverRatio = ref(0)

function valueAt(clientX: number): number {
  const el = track.value
  if (!el || props.durationMs <= 0) return 0
  const rect = el.getBoundingClientRect()
  const p = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width))
  // 必须取整毫秒：后端 seek 参数是 u64，带小数会被 Tauri 直接拒绝
  return Math.round(p * props.durationMs)
}

function onDown(e: PointerEvent) {
  if (props.durationMs <= 0) return
  dragging.value = true
  dragValue.value = valueAt(e.clientX)
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}

function onMove(e: PointerEvent) {
  hoverRatio.value =
    props.durationMs > 0 ? valueAt(e.clientX) / props.durationMs : 0
  if (!dragging.value) return
  dragValue.value = valueAt(e.clientX)
}

function onUp(e: PointerEvent) {
  if (!dragging.value) return
  const v = valueAt(e.clientX)
  dragging.value = false
  emit('seek', v)
}
</script>

<template>
  <div class="progress-wrap">
    <span class="p-time num">{{ formatDuration(current) }}</span>
    <div
      ref="track"
      class="p-bar"
      @pointerdown="onDown"
      @pointermove="onMove"
      @pointerup="onUp"
      @pointercancel="onUp"
      @pointerenter="hovering = true"
      @pointerleave="hovering = false"
    >
      <div class="p-track">
        <div class="p-hover" :style="{ width: `${hoverRatio * 100}%` }" />
        <div class="p-fill" :style="{ width: `${ratio * 100}%` }" />
        <div class="p-dot" :style="{ left: `${ratio * 100}%` }" />
      </div>
      <div
        v-if="hovering || dragging"
        class="p-tip"
        :style="{ left: `${(dragging ? ratio : hoverRatio) * 100}%` }"
      >
        {{ formatDuration(dragging ? dragValue : hoverRatio * durationMs) }}
      </div>
    </div>
    <span class="p-time num">{{ formatDuration(durationMs) }}</span>
  </div>
</template>

<style scoped>
.progress-wrap {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}
.p-time {
  font-size: 11px;
  color: var(--text-3);
  min-width: 34px;
}
.p-time:last-child {
  text-align: right;
}
.p-bar {
  position: relative;
  flex: 1;
  height: 16px;
  display: flex;
  align-items: center;
  cursor: pointer;
  touch-action: none;
}
.p-track {
  position: relative;
  width: 100%;
  height: 4px;
  border-radius: 999px;
  background: var(--surface-3);
  overflow: visible;
}
.p-hover {
  position: absolute;
  inset: 0 auto 0 0;
  height: 100%;
  border-radius: 999px;
  background: var(--surface-active);
}
.p-fill {
  position: absolute;
  inset: 0 auto 0 0;
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--brand), var(--brand-hover));
}
.p-dot {
  position: absolute;
  top: 50%;
  width: 10px;
  height: 10px;
  margin-left: -5px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 0 10px var(--brand-glow);
  transform: translateY(-50%);
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease);
}
.p-bar:hover .p-dot,
.p-bar:active .p-dot {
  opacity: 1;
}
.p-tip {
  position: absolute;
  bottom: 18px;
  transform: translateX(-50%);
  padding: 3px 7px;
  border-radius: 5px;
  background: var(--surface-3);
  border: 1px solid var(--border);
  font-size: 10px;
  font-family: var(--font-num);
  color: var(--text-2);
  white-space: nowrap;
  pointer-events: none;
}
</style>

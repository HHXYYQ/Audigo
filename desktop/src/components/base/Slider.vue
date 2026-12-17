<script setup lang="ts">
import { computed, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    modelValue: number
    min?: number
    max?: number
    step?: number
    disabled?: boolean
    vertical?: boolean
  }>(),
  { min: 0, max: 100, step: 1, disabled: false, vertical: false },
)

const emit = defineEmits<{
  'update:modelValue': [value: number]
  change: [value: number]
}>()

const track = ref<HTMLElement | null>(null)
const dragging = ref(false)
const hovering = ref(false)

const ratio = computed(() => {
  const span = props.max - props.min
  if (span <= 0) return 0
  return Math.min(1, Math.max(0, (props.modelValue - props.min) / span))
})

const fillStyle = computed(() =>
  props.vertical
    ? { height: `${ratio.value * 100}%` }
    : { width: `${ratio.value * 100}%` },
)

const thumbStyle = computed(() =>
  props.vertical
    ? { top: `${(1 - ratio.value) * 100}%` }
    : { left: `${ratio.value * 100}%` },
)

function quantize(value: number): number {
  const stepped = Math.round((value - props.min) / props.step) * props.step + props.min
  return Math.min(props.max, Math.max(props.min, Number(stepped.toFixed(4))))
}

function valueAt(clientX: number, clientY: number): number {
  const el = track.value
  if (!el) return props.modelValue
  const rect = el.getBoundingClientRect()
  const p = props.vertical
    ? 1 - Math.min(1, Math.max(0, (clientY - rect.top) / rect.height))
    : Math.min(1, Math.max(0, (clientX - rect.left) / rect.width))
  return quantize(props.min + p * (props.max - props.min))
}

function onDown(e: PointerEvent) {
  if (props.disabled) return
  dragging.value = true
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  emit('update:modelValue', valueAt(e.clientX, e.clientY))
}

function onMove(e: PointerEvent) {
  if (!dragging.value) return
  emit('update:modelValue', valueAt(e.clientX, e.clientY))
}

function onUp(e: PointerEvent) {
  if (!dragging.value) return
  dragging.value = false
  const v = valueAt(e.clientX, e.clientY)
  emit('update:modelValue', v)
  emit('change', v)
}

function onKey(e: KeyboardEvent) {
  if (props.disabled) return
  const span = props.max - props.min
  const big = Math.max(span / 10, props.step)
  let next: number | null = null
  if (e.key === 'ArrowRight' || e.key === 'ArrowUp') next = props.modelValue + props.step
  if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') next = props.modelValue - props.step
  if (e.key === 'PageUp') next = props.modelValue + big
  if (e.key === 'PageDown') next = props.modelValue - big
  if (e.key === 'Home') next = props.min
  if (e.key === 'End') next = props.max
  if (next === null) return
  e.preventDefault()
  const v = quantize(next)
  emit('update:modelValue', v)
  emit('change', v)
}
</script>

<template>
  <div
    ref="track"
    class="slider"
    :class="{ 'is-disabled': disabled, 'is-dragging': dragging, 'is-vertical': vertical }"
    role="slider"
    tabindex="0"
    :aria-valuemin="min"
    :aria-valuemax="max"
    :aria-valuenow="modelValue"
    :aria-orientation="vertical ? 'vertical' : 'horizontal'"
    @pointerdown="onDown"
    @pointermove="onMove"
    @pointerup="onUp"
    @pointercancel="onUp"
    @pointerenter="hovering = true"
    @pointerleave="hovering = false"
    @keydown="onKey"
  >
    <div class="slider-track">
      <div class="slider-fill" :style="fillStyle" />
      <div class="slider-thumb" :class="{ 'is-visible': hovering || dragging }" :style="thumbStyle" />
    </div>
  </div>
</template>

<style scoped>
.slider {
  position: relative;
  display: flex;
  align-items: center;
  width: 100%;
  height: 18px;
  cursor: pointer;
  outline: none;
  touch-action: none;
}
.slider-track {
  position: relative;
  width: 100%;
  height: 3px;
  border-radius: 999px;
  background: var(--surface-3);
  transition: height var(--dur-fast) var(--ease);
}
.slider:hover .slider-track,
.slider.is-dragging .slider-track {
  height: 5px;
}
.slider-fill {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--brand), var(--brand-hover));
}
.slider-thumb {
  position: absolute;
  top: 50%;
  width: 12px;
  height: 12px;
  margin-left: -6px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35);
  transform: translateY(-50%) scale(0);
  transition: transform var(--dur-fast) var(--ease);
}
.slider-thumb.is-visible {
  transform: translateY(-50%) scale(1);
}
.slider.is-disabled {
  opacity: 0.4;
  cursor: default;
}
.slider.is-vertical {
  flex-direction: column;
  width: 18px;
  height: 100%;
}
.slider.is-vertical .slider-track {
  width: 3px;
  height: 100%;
}
.slider.is-vertical .slider-fill {
  position: absolute;
  bottom: 0;
  left: 0;
  width: 100%;
}
.slider.is-vertical .slider-thumb {
  left: 50%;
  margin-left: 0;
  transform: translate(-50%, -50%) scale(0);
}
.slider.is-vertical .slider-thumb.is-visible {
  transform: translate(-50%, -50%) scale(1);
}
</style>

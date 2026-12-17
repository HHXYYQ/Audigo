<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePlayerStore } from '@/stores/player'
import IconButton from '@/components/base/IconButton.vue'
import Slider from '@/components/base/Slider.vue'

const player = usePlayerStore()
const showSlider = ref(false)

const icon = computed(() => {
  if (player.state.muted || player.state.volume === 0) return 'volume-x' as const
  if (player.state.volume < 45) return 'volume-1' as const
  return 'volume' as const
})

function onSlide(v: number) {
  void player.setVolume(v)
}
</script>

<template>
  <div class="volume" @pointerenter="showSlider = true" @pointerleave="showSlider = false">
    <div class="volume-slider" :class="{ 'is-open': showSlider }">
      <span v-if="showSlider" class="volume-value num">{{
        player.state.muted ? 0 : player.state.volume
      }}</span>
      <Slider
        vertical
        :model-value="player.state.muted ? 0 : player.state.volume"
        :min="0"
        :max="100"
        :step="1"
        @update:model-value="onSlide"
      />
    </div>
    <IconButton
      :name="icon"
      :size="18"
      :title="player.state.muted ? '取消静音' : '静音'"
      @click="player.toggleMute()"
    />
  </div>
</template>

<style scoped>
.volume {
  position: relative;
  display: flex;
  align-items: center;
  gap: 4px;
}
/* 悬浮弹出层：不占布局空间，向上淡入 */
.volume-slider {
  position: absolute;
  bottom: 100%;
  left: 50%;
  transform: translateX(-50%) translateY(6px);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 10px 9px 12px;
  border-radius: var(--radius-md);
  background: var(--surface);
  border: 1px solid var(--border);
  box-shadow: 0 10px 32px rgba(0, 0, 0, 0.28);
  backdrop-filter: blur(20px);
  opacity: 0;
  visibility: hidden;
  pointer-events: none;
  transition:
    opacity var(--dur) var(--ease),
    transform var(--dur) var(--ease),
    visibility var(--dur) var(--ease);
}
/* 透明桥：图标 → 悬浮层之间的鼠标通道 */
.volume-slider::after {
  content: '';
  position: absolute;
  top: 100%;
  left: 0;
  right: 0;
  height: 10px;
}
.volume-slider.is-open {
  opacity: 1;
  visibility: visible;
  pointer-events: auto;
  transform: translateX(-50%) translateY(0);
}
.volume-slider :deep(.slider) {
  height: 88px;
}
.volume-value {
  font-size: 11px;
  color: var(--text-3);
}
</style>

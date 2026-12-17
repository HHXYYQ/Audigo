<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { contextMenuState as state } from '@/composables/useContextMenu'
import Icon from './Icon.vue'

const el = ref<HTMLElement | null>(null)
const pos = ref({ x: 0, y: 0 })

watch(
  () => state.visible,
  async (visible) => {
    if (!visible) return
    pos.value = { x: state.x, y: state.y }
    await nextTick()
    const rect = el.value?.getBoundingClientRect()
    if (!rect) return
    const maxX = window.innerWidth - rect.width - 8
    const maxY = window.innerHeight - rect.height - 8
    pos.value = { x: Math.min(pos.value.x, maxX), y: Math.min(pos.value.y, maxY) }
  },
)

function run(action?: () => void, disabled?: boolean) {
  if (disabled) return
  state.visible = false
  action?.()
}

function close() {
  state.visible = false
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') close()
}

onMounted(() => {
  document.addEventListener('click', close)
  document.addEventListener('contextmenu', close, true)
  window.addEventListener('keydown', onKey)
  window.addEventListener('blur', close)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', close)
  document.removeEventListener('contextmenu', close, true)
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('blur', close)
})
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div
        v-if="state.visible"
        ref="el"
        class="ctx-menu"
        :style="{ left: `${pos.x}px`, top: `${pos.y}px` }"
        @click.stop
      >
        <template v-for="(item, i) in state.items" :key="i">
          <div v-if="item.divider" class="ctx-divider" />
          <button
            v-else
            class="ctx-item"
            :class="{ 'is-danger': item.danger, 'is-disabled': item.disabled }"
            type="button"
            @click="run(item.action, item.disabled)"
          >
            <Icon v-if="item.icon" :name="item.icon" :size="15" />
            <span>{{ item.label }}</span>
          </button>
        </template>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.ctx-menu {
  position: fixed;
  z-index: 900;
  min-width: 176px;
  padding: 5px;
  border-radius: var(--radius-md);
  background: var(--glass);
  backdrop-filter: blur(24px) saturate(160%);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
}
.ctx-item {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 7px 10px;
  border-radius: var(--radius-xs);
  font-size: 13px;
  color: var(--text);
  text-align: left;
  transition: background-color var(--dur-fast) var(--ease);
}
.ctx-item:hover:not(.is-disabled) {
  background: var(--surface-hover);
}
.ctx-item.is-danger {
  color: var(--danger);
}
.ctx-item.is-disabled {
  opacity: 0.4;
  cursor: default;
}
.ctx-divider {
  height: 1px;
  margin: 5px 8px;
  background: var(--border);
}
</style>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { api, isTauri } from '@/api'
import Icon from '@/components/base/Icon.vue'

const GAME_URL = 'https://dianwanyouxi.online/'

type Status = 'loading' | 'ready' | 'unsupported' | 'error'

const status = ref<Status>('loading')
const errorText = ref('')
const stage = ref<HTMLElement | null>(null)

let disposed = false
let observer: ResizeObserver | null = null
let resizeTimer: number | null = null

function currentBounds() {
  const rect = stage.value?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0, width: 1, height: 1 }
  return {
    x: Math.round(rect.left),
    y: Math.round(rect.top),
    width: Math.max(1, Math.round(rect.width)),
    height: Math.max(1, Math.round(rect.height)),
  }
}

async function waitForLayout() {
  await nextTick()
  await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
}

async function openNative() {
  if (!isTauri()) {
    status.value = 'unsupported'
    return
  }
  await waitForLayout()
  if (disposed) return
  try {
    await api.openGameWebview(currentBounds())
    status.value = 'ready'
  } catch (error) {
    status.value = 'error'
    errorText.value = String(error)
  }
}

function scheduleResize() {
  if (!isTauri() || status.value !== 'ready' || disposed) return
  if (resizeTimer !== null) window.clearTimeout(resizeTimer)
  resizeTimer = window.setTimeout(() => {
    resizeTimer = null
    if (status.value !== 'ready' || disposed) return
    void api.resizeGameWebview(currentBounds()).catch(() => {})
  }, 120)
}

function openSite() {
  void api.openExternal(GAME_URL)
}

onMounted(() => {
  void openNative()
  if (stage.value) {
    observer = new ResizeObserver(scheduleResize)
    observer.observe(stage.value)
  }
  window.addEventListener('resize', scheduleResize)
})

onBeforeUnmount(() => {
  disposed = true
  observer?.disconnect()
  window.removeEventListener('resize', scheduleResize)
  if (resizeTimer !== null) window.clearTimeout(resizeTimer)
  if (isTauri()) void api.closeGameWebview().catch(() => {})
})
</script>

<template>
  <div class="games-page">
    <div class="games-frame">
      <div ref="stage" class="games-stage">
        <div v-if="status !== 'ready'" class="games-mask">
          <div v-if="status === 'loading'" class="games-loader">
            <span class="games-spinner" />
            <p>正在加载游戏推荐首页</p>
          </div>
          <div v-else class="games-fallback">
            <div class="games-fallback-icon">
              <Icon name="gamepad" :size="26" />
            </div>
            <h2>{{ status === 'unsupported' ? '请在 AudiGo 桌面端查看' : '首页加载失败' }}</h2>
            <p v-if="status === 'unsupported'">
              当前是浏览器预览环境，官网页面需要在 AudiGo 桌面端内嵌展示。
            </p>
            <p v-else>{{ errorText || '无法创建内嵌页面，请稍后重试。' }}</p>
            <button class="games-btn is-primary" type="button" @click="openSite">
              前往电玩游戏官网
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.games-page {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: 16px 26px 0;
}
.games-btn {
  height: 32px;
  padding: 0 13px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-strong);
  color: var(--text-2);
  font-size: 12.5px;
  background: var(--surface-2);
  transition:
    background-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease),
    border-color var(--dur-fast) var(--ease);
}
.games-btn:hover {
  background: var(--surface-3);
  color: var(--text);
}
.games-btn.is-primary {
  border-color: transparent;
  background: var(--brand);
  color: #fff;
  font-weight: 600;
}
.games-btn.is-primary:hover {
  background: var(--brand-hover);
}
.games-frame {
  position: relative;
  flex: 1;
  min-height: 0;
  margin-top: 0;
  margin-bottom: 16px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-md);
  background: #fff;
  overflow: hidden;
}
.games-stage {
  position: absolute;
  inset: 0;
}
.games-mask {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  background: var(--surface);
  color: var(--text-2);
}
.games-loader {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  font-size: 12.5px;
}
.games-spinner {
  width: 26px;
  height: 26px;
  border: 2px solid var(--border-strong);
  border-top-color: var(--brand);
  border-radius: 50%;
  animation: games-spin 0.8s linear infinite;
}
@keyframes games-spin {
  to {
    transform: rotate(360deg);
  }
}
.games-fallback {
  display: flex;
  flex-direction: column;
  align-items: center;
  max-width: 440px;
  padding: 24px;
  text-align: center;
}
.games-fallback-icon {
  display: grid;
  place-items: center;
  width: 54px;
  height: 54px;
  border-radius: var(--radius-md);
  background: var(--brand-soft);
  color: var(--brand);
}
.games-fallback h2 {
  margin-top: 14px;
  font-size: 16px;
  font-weight: 600;
}
.games-fallback p {
  margin-top: 8px;
  color: var(--text-3);
  font-size: 12.5px;
  line-height: 1.7;
}
.games-fallback .games-btn {
  margin-top: 16px;
}
</style>

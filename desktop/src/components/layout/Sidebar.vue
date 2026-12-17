<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { useUiStore } from '@/stores/ui'
import Icon from '@/components/base/Icon.vue'
import type { IconName } from '@/components/base/icons'

const ui = useUiStore()
const route = useRoute()

interface NavItem {
  label: string
  icon: IconName
  to: string
  match: string
}

const primary: NavItem[] = [
  { label: '发现', icon: 'compass', to: '/', match: '/' },
  { label: '歌单广场', icon: 'list', to: '/discover', match: '/discover' },
  { label: '最近播放', icon: 'clock', to: '/library/recent', match: '/library/recent' },
  { label: '我的收藏', icon: 'heart', to: '/library/favorites', match: '/library/favorites' },
  { label: '下载管理', icon: 'download', to: '/library/downloads', match: '/library/downloads' },
]

const secondary: NavItem[] = [
  { label: '本地音乐', icon: 'library', to: '/library/all', match: '/library' },
  { label: '游戏推荐', icon: 'gamepad', to: '/games', match: '/games' },
]

const footer: NavItem[] = [
  { label: '设置', icon: 'settings', to: '/settings', match: '/settings' },
  { label: '关于', icon: 'info', to: '/about', match: '/about' },
]

const collapsed = computed(() => ui.sidebarCollapsed)
const current = computed(() => route.path)

function isActive(item: NavItem): boolean {
  if (item.match === '/') return current.value === '/' || current.value.startsWith('/rank')
  if (item.match === '/library') {
    return current.value === '/library' || current.value === '/library/all'
  }
  return current.value.startsWith(item.match)
}
</script>

<template>
  <aside class="sidebar" :class="{ 'is-collapsed': collapsed }">
    <nav class="nav">
      <RouterLink
        v-for="item in primary"
        :key="item.to"
        :to="item.to"
        class="nav-item"
        :class="{ 'is-active': isActive(item) }"
        :title="collapsed ? item.label : undefined"
      >
        <Icon :name="item.icon" :size="19" />
        <span class="nav-label">{{ item.label }}</span>
      </RouterLink>

      <div class="nav-sep" />

      <RouterLink
        v-for="item in secondary"
        :key="item.to"
        :to="item.to"
        class="nav-item"
        :class="{ 'is-active': isActive(item) }"
        :title="collapsed ? item.label : undefined"
      >
        <Icon :name="item.icon" :size="19" />
        <span class="nav-label">{{ item.label }}</span>
      </RouterLink>
    </nav>

    <nav class="nav nav-bottom">
      <RouterLink
        v-for="item in footer"
        :key="item.to"
        :to="item.to"
        class="nav-item"
        :class="{ 'is-active': isActive(item) }"
        :title="collapsed ? item.label : undefined"
      >
        <Icon :name="item.icon" :size="19" />
        <span class="nav-label">{{ item.label }}</span>
      </RouterLink>
    </nav>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  width: var(--sidebar-w);
  flex: none;
  padding: 12px 10px;
  background: var(--bg);
  border-right: 1px solid var(--border);
  transition: width var(--dur) var(--ease);
}
.sidebar.is-collapsed {
  width: var(--sidebar-w-collapsed);
}
.nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.nav-bottom {
  margin-top: auto;
}
.nav-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 11px;
  height: 38px;
  padding: 0 12px;
  border-radius: var(--radius-sm);
  color: var(--text-2);
  font-size: 13.5px;
  transition:
    background-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease);
}
.nav-item:hover {
  background: var(--surface-hover);
  color: var(--text);
}
.nav-item.is-active {
  background: var(--brand-soft);
  color: var(--brand);
  font-weight: 600;
}
.nav-item.is-active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 50%;
  width: 3px;
  height: 16px;
  border-radius: 0 3px 3px 0;
  background: var(--brand);
  transform: translateY(-50%);
}
.nav-label {
  white-space: nowrap;
  overflow: hidden;
  transition: opacity var(--dur-fast) var(--ease);
}
.sidebar.is-collapsed .nav-item {
  justify-content: center;
  padding: 0;
}
.sidebar.is-collapsed .nav-label {
  display: none;
}
.nav-sep {
  height: 1px;
  margin: 10px 12px;
  background: var(--border);
}
</style>

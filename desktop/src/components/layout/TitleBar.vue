<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api } from '@/api'
import { useAccountStore } from '@/stores/account'
import { useUiStore } from '@/stores/ui'
import Icon from '@/components/base/Icon.vue'
import IconButton from '@/components/base/IconButton.vue'

const router = useRouter()
const route = useRoute()
const account = useAccountStore()
const ui = useUiStore()
const keyword = ref('')

const isHome = computed(() => route.path === '/')
const menuOpen = ref(false)
const accountWrap = ref<HTMLElement | null>(null)

const initial = computed(() => {
  const name = account.session.nickname.trim()
  return name ? name.slice(0, 1).toUpperCase() : 'U'
})

async function submit() {
  const q = keyword.value.trim()
  if (!q) return
  await router.push({ name: 'search', query: { q } })
}

function back() {
  router.back()
}

function forward() {
  router.forward()
}

function onAccountClick() {
  if (!account.loggedIn) {
    ui.openLoginDialog()
    return
  }
  menuOpen.value = !menuOpen.value
}

function goAccount() {
  menuOpen.value = false
  void router.push('/account')
}

async function logout() {
  menuOpen.value = false
  await account.logout()
  ui.toast('已退出登录', 'info')
}

function onDocClick(e: MouseEvent) {
  if (!accountWrap.value?.contains(e.target as Node)) menuOpen.value = false
}

onMounted(() => document.addEventListener('click', onDocClick))
onBeforeUnmount(() => document.removeEventListener('click', onDocClick))
</script>

<template>
  <header class="titlebar drag-region">
    <div class="tb-left no-drag">
      <div class="logo" @click="router.push('/')">
        <span class="logo-mark">
          <img src="/app-icon.png" alt="AudiGo" draggable="false" />
        </span>
        <span class="logo-text">AudiGo</span>
      </div>

      <div class="nav-arrows">
        <IconButton name="chevron-left" :size="18" title="后退" @click="back" />
        <IconButton name="chevron-right" :size="18" title="前进" @click="forward" />
      </div>
    </div>

    <div class="tb-search no-drag">
      <Icon name="search" :size="16" class="search-icon" />
      <input
        v-model="keyword"
        type="text"
        placeholder="搜索歌曲、歌手、专辑"
        spellcheck="false"
        @keydown.enter="submit"
      />
      <kbd v-if="!keyword">Ctrl K</kbd>
    </div>

    <div class="tb-right no-drag">
      <IconButton
        v-if="!isHome"
        name="home"
        :size="17"
        title="返回发现"
        @click="router.push('/')"
      />

      <div ref="accountWrap" class="account">
        <button
          class="ac-chip"
          :class="{ 'is-out': !account.loggedIn }"
          type="button"
          :title="account.loggedIn ? `${account.displayName} · 账号` : '登录酷狗账号'"
          @click.stop="onAccountClick"
        >
          <span class="ac-avatar">
            <template v-if="account.loggedIn">{{ initial }}</template>
            <Icon v-else name="user" :size="14" />
          </span>
          <span class="ac-name ellipsis">{{
            account.loggedIn ? account.displayName : '登录'
          }}</span>
          <Icon v-if="account.loggedIn" name="chevron-down" :size="12" class="ac-caret" />
        </button>

        <Transition name="fade">
          <div v-if="menuOpen" class="ac-menu">
            <div class="ac-menu-head">
              <span class="ac-avatar is-large">{{ initial }}</span>
              <div class="ac-menu-meta">
                <p class="ac-menu-name ellipsis">{{ account.displayName }}</p>
                <p v-if="account.loggedIn" class="ac-menu-uid num">
                  UID {{ account.session.userId }}
                </p>
              </div>
            </div>
            <button class="ac-menu-item" type="button" @click.stop="goAccount">
              <Icon name="user" :size="15" />
              账号主页
            </button>
            <button class="ac-menu-item is-danger" type="button" @click.stop="logout">
              <Icon name="logout" :size="15" />
              退出登录
            </button>
          </div>
        </Transition>
      </div>

      <div class="win-controls">
        <button class="win-btn" type="button" title="最小化" @click="api.windowAction('minimize')">
          <Icon name="minus" :size="14" />
        </button>
        <button
          class="win-btn"
          type="button"
          title="最大化"
          @click="api.windowAction('toggle-maximize')"
        >
          <Icon name="square" :size="12" />
        </button>
        <button
          class="win-btn is-close"
          type="button"
          title="关闭"
          @click="api.windowAction('close')"
        >
          <Icon name="x" :size="14" />
        </button>
      </div>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  position: relative;
  z-index: 30;
  display: flex;
  align-items: center;
  gap: 16px;
  height: var(--titlebar-h);
  padding: 0 10px 0 16px;
  background: var(--bg);
  border-bottom: 1px solid var(--border);
  flex: none;
}
.tb-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 260px;
}
.logo {
  display: flex;
  align-items: center;
  gap: 8px;
  cursor: pointer;
  padding-right: 4px;
}
.logo-mark {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: 8px;
  overflow: hidden;
}
.logo-mark img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  user-select: none;
}
.logo-text {
  font-size: 15px;
  font-weight: 700;
  letter-spacing: 0.3px;
}
.nav-arrows {
  display: flex;
  gap: 2px;
}
.tb-search {
  position: absolute;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 8px;
  width: min(420px, 38vw);
  height: 32px;
  padding: 0 10px;
  border-radius: var(--radius-pill);
  background: var(--surface-2);
  border: 1px solid transparent;
  transition:
    border-color var(--dur-fast) var(--ease),
    background-color var(--dur-fast) var(--ease);
}
.tb-search:focus-within {
  border-color: var(--brand);
  background: var(--surface);
}
.search-icon {
  color: var(--text-3);
}
.tb-search input {
  flex: 1;
  min-width: 0;
  font-size: 13px;
}
.tb-search input::placeholder {
  color: var(--text-3);
}
.tb-search kbd {
  font-family: var(--font-num);
  font-size: 10px;
  color: var(--text-3);
  padding: 2px 6px;
  border-radius: 5px;
  background: var(--surface-3);
}
.tb-right {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-left: auto;
}
.account {
  position: relative;
}
.ac-chip {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  max-width: 160px;
  padding: 0 9px 0 3px;
  border-radius: var(--radius-pill);
  color: var(--text-2);
  transition: background-color var(--dur-fast) var(--ease);
}
.ac-chip:hover {
  background: var(--surface-hover);
  color: var(--text);
}
.ac-avatar {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  flex: none;
  border-radius: 50%;
  background: linear-gradient(135deg, var(--brand), #7b5cff);
  color: #fff;
  font-size: 11px;
  font-weight: 700;
  box-shadow: 0 2px 8px var(--brand-glow);
}
.ac-chip.is-out .ac-avatar {
  background: var(--surface-2);
  border: 1px dashed var(--border-strong, var(--border));
  color: var(--text-3);
  box-shadow: none;
}
.ac-name {
  font-size: 12.5px;
  max-width: 96px;
}
.ac-caret {
  color: var(--text-3);
  flex: none;
}
.ac-menu {
  position: absolute;
  right: 0;
  top: calc(100% + 8px);
  z-index: 60;
  width: 208px;
  padding: 5px;
  border-radius: var(--radius-md);
  background: var(--glass);
  backdrop-filter: blur(24px) saturate(160%);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
}
.ac-menu-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 9px 10px;
  border-bottom: 1px solid var(--border);
  margin-bottom: 5px;
}
.ac-avatar.is-large {
  width: 34px;
  height: 34px;
  font-size: 14px;
}
.ac-menu-meta {
  min-width: 0;
}
.ac-menu-name {
  font-size: 13px;
  font-weight: 600;
}
.ac-menu-uid {
  margin-top: 2px;
  font-size: 10.5px;
  color: var(--text-3);
}
.ac-menu-item {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 8px 10px;
  border-radius: var(--radius-xs);
  font-size: 12.5px;
  color: var(--text);
  text-align: left;
}
.ac-menu-item:hover {
  background: var(--surface-hover);
}
.ac-menu-item.is-danger {
  color: var(--danger);
}
.win-controls {
  display: flex;
  gap: 2px;
  margin-left: 8px;
}
.win-btn {
  display: grid;
  place-items: center;
  width: 34px;
  height: 30px;
  border-radius: var(--radius-xs);
  color: var(--text-2);
  transition:
    background-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease);
}
.win-btn:hover {
  background: var(--surface-hover);
  color: var(--text);
}
.win-btn.is-close:hover {
  background: #e5484d;
  color: #fff;
}
</style>

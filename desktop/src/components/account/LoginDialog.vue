<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import QRCode from 'qrcode'
import {
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
  VisuallyHidden,
} from 'reka-ui'
import { api } from '@/api'
import type { KugouLoginAccount } from '@/api/types'
import { useAccountStore } from '@/stores/account'
import { useUiStore } from '@/stores/ui'
import Icon from '@/components/base/Icon.vue'

const emit = defineEmits<{
  close: []
}>()

const account = useAccountStore()
const ui = useUiStore()

const qrImage = ref('')
const starting = ref(false)
const error = ref('')
const mode = ref<'qr' | 'phone'>('phone')

const mobile = ref('')
const code = ref('')
const sending = ref(false)
const loggingIn = ref(false)
const countdown = ref(0)
const phoneError = ref('')
/** 手机号绑定了多个账号时，让用户选一个；新设备没有本机记录也能登录。 */
const pendingAccounts = ref<KugouLoginAccount[]>([])

let timer = 0
let polls = 0
let codeTimer = 0
let closed = false

async function renderQr(content: string) {
  qrImage.value = await QRCode.toDataURL(content, {
    margin: 1,
    width: 240,
    errorCorrectionLevel: 'M',
    color: { dark: '#08080a', light: '#ffffff' },
  })
}

function stopPolling() {
  window.clearInterval(timer)
  timer = 0
}

function close() {
  if (closed) return
  closed = true
  stopPolling()
  window.clearInterval(codeTimer)
  emit('close')
}

async function begin() {
  if (starting.value || closed) return
  starting.value = true
  error.value = ''
  stopPolling()
  try {
    const key = await account.startLogin()
    if (closed || mode.value !== 'qr') return
    await renderQr(account.qrContent)
    if (closed || mode.value !== 'qr') return
    polls = 0
    timer = window.setInterval(async () => {
      polls += 1
      if (polls > 150) {
        stopPolling()
        account.qrState = 'expired'
        return
      }
      try {
        const done = await account.poll(key)
        if (done) {
          stopPolling()
          qrImage.value = ''
          notifyLoggedIn()
          close()
        }
      } catch (e) {
        stopPolling()
        error.value = String(e)
      }
    }, 2000)
  } catch (e) {
    error.value = String(e)
  } finally {
    starting.value = false
  }
}

function switchMode(next: 'qr' | 'phone') {
  if (mode.value === next) return
  mode.value = next
  pendingAccounts.value = []
  phoneError.value = ''
  if (next === 'phone') {
    stopPolling()
  } else if (!qrImage.value) {
    void begin()
  }
}

function validMobile(value: string): boolean {
  return /^1[3-9]\d{9}$/.test(value.trim())
}

function maskedMobile(value: string): string {
  return value.trim().replace(/^(\d{3})\d{4}(\d{4})$/, '$1****$2')
}

async function sendCode() {
  phoneError.value = ''
  pendingAccounts.value = []
  if (!validMobile(mobile.value)) {
    phoneError.value = '先填一个 11 位手机号'
    return
  }
  if (sending.value || countdown.value > 0) return
  sending.value = true
  try {
    await api.kugouSendCaptcha(mobile.value.trim())
    ui.toast(`验证码请求已提交到 ${maskedMobile(mobile.value)}，请留意短信和拦截箱`, 'success')
    countdown.value = 60
    window.clearInterval(codeTimer)
    codeTimer = window.setInterval(() => {
      countdown.value -= 1
      if (countdown.value <= 0) window.clearInterval(codeTimer)
    }, 1000)
  } catch (e) {
    phoneError.value = `发送失败：${e}`
  } finally {
    sending.value = false
  }
}

async function phoneLogin(userId?: number) {
  phoneError.value = ''
  if (!validMobile(mobile.value)) {
    phoneError.value = '先填一个 11 位手机号'
    return
  }
  if (!/^\d{4,6}$/.test(code.value.trim())) {
    phoneError.value = '验证码一般是 4 到 6 位数字'
    return
  }
  loggingIn.value = true
  try {
    const res = await account.loginByCode(mobile.value.trim(), code.value.trim(), userId)
    if (res.needAccount) {
      // 手机号绑了多个酷狗账号。本机有概念版记录就沿用；新设备没有记录时
      // 直接列出候选账号，让用户选一次，不再强制去扫码。
      const preferred = res.accounts.find((item) => item.userId === account.preferredUserId)
      if (!userId && preferred) {
        await phoneLogin(preferred.userId)
        return
      }
      if (!userId && res.accounts.length === 1) {
        await phoneLogin(res.accounts[0].userId)
        return
      }
      if (res.accounts.length) {
        pendingAccounts.value = res.accounts
        phoneError.value = userId ? '这个账号登录失败，请重新选一个' : ''
        return
      }
      phoneError.value = '这个手机号下没有可用账号，请改用扫码登录'
      return
    }
    pendingAccounts.value = []
    notifyLoggedIn()
    code.value = ''
    close()
  } catch (e) {
    phoneError.value = `登录失败：${e}`
  } finally {
    loggingIn.value = false
  }
}

async function chooseAccount(item: KugouLoginAccount) {
  pendingAccounts.value = []
  await phoneLogin(item.userId)
}

function notifyLoggedIn() {
  const vipReady = account.session.vipUntil * 1000 > Date.now()
  ui.toast(
    vipReady ? `已登录：${account.displayName}，畅听权益已就绪` : `已登录：${account.displayName}`,
    'success',
  )
}

function onOpenChange(open: boolean) {
  if (!open) close()
}

/** 打开时把焦点放进手机号输入框，别让关闭按钮先顶着一个焦点框。 */
function onOpenAutoFocus(event: Event) {
  event.preventDefault()
  requestAnimationFrame(() => {
    document.querySelector<HTMLInputElement>('#kg-login-phone')?.focus()
  })
}

watch(
  () => account.qrState,
  (state) => {
    if (state === 'scanned') ui.toast('已扫码，请在手机上确认', 'info')
  },
)

onMounted(async () => {
  await account.refresh()
  if (closed) return
  if (account.loggedIn) {
    close()
    return
  }
  if (mode.value === 'qr') void begin()
})

onUnmounted(() => {
  closed = true
  stopPolling()
  window.clearInterval(codeTimer)
})
</script>

<template>
  <DialogRoot :open="true" @update:open="onOpenChange">
    <DialogPortal>
      <DialogOverlay class="login-mask" />
      <DialogContent class="login-panel kg-popup" @open-auto-focus="onOpenAutoFocus">
        <div class="kg-popup-hd">
          <DialogTitle class="kg-popup-title">登录酷狗音乐</DialogTitle>
          <VisuallyHidden>
            <DialogDescription>登录酷狗账号</DialogDescription>
          </VisuallyHidden>
          <DialogClose as-child>
            <button class="kg-popup-close" type="button" title="关闭">
              <Icon name="x" :size="16" />
            </button>
          </DialogClose>
        </div>

        <div class="kg-popup-switch">
          <button
            class="kg-switch-link"
            :class="{ 'is-active': mode === 'phone' }"
            type="button"
            @click="switchMode('phone')"
          >
            手机号登录
          </button>
          <span class="kg-switch-sep">|</span>
          <button
            class="kg-switch-link"
            :class="{ 'is-active': mode === 'qr' }"
            type="button"
            @click="switchMode('qr')"
          >
            扫码登录
          </button>
        </div>

        <div class="kg-popup-ct">
          <template v-if="mode === 'phone'">
            <form v-if="!pendingAccounts.length" class="kg-popup-bd" @submit.prevent="phoneLogin()">
              <div class="kg-popup-field">
                <label class="kg-popup-label" for="kg-login-phone">手机号：</label>
                <input
                  id="kg-login-phone"
                  v-model="mobile"
                  class="kg-popup-input"
                  type="tel"
                  inputmode="numeric"
                  maxlength="11"
                  placeholder="请输入手机号"
                  autocomplete="tel"
                />
              </div>
              <div class="kg-popup-field">
                <label class="kg-popup-label" for="kg-login-code">验证码：</label>
                <span class="kg-code-wrap">
                  <input
                    id="kg-login-code"
                    v-model="code"
                    class="kg-popup-input"
                    type="text"
                    inputmode="numeric"
                    maxlength="6"
                    placeholder="请输入短信验证码"
                    autocomplete="one-time-code"
                  />
                  <button
                    class="kg-popup-send-code"
                    type="button"
                    :disabled="sending || countdown > 0"
                    @click="sendCode"
                  >
                    {{ countdown > 0 ? `${countdown}s` : sending ? '发送中…' : '发送验证码' }}
                  </button>
                </span>
              </div>
              <button class="kg-popup-login-btn" type="submit" :disabled="loggingIn">
                {{ loggingIn ? '登录中…' : '登录' }}
              </button>
            </form>

            <div v-if="pendingAccounts.length" class="kg-popup-acc-list-box">
              <div class="sa-title">请选择您要登录的账号</div>
              <div class="account-list">
                <button
                  v-for="item in pendingAccounts"
                  :key="item.userId"
                  class="kg-account-option"
                  type="button"
                  :disabled="loggingIn"
                  @click="chooseAccount(item)"
                >
                  <span class="kg-account-avatar">
                    <img v-if="item.avatarUrl" :src="item.avatarUrl" alt="" />
                    <span v-else>{{ (item.nickname || item.username || '?').slice(0, 1) }}</span>
                  </span>
                  <span class="kg-account-copy">
                    <b>{{ item.nickname || item.username || '未命名账号' }}</b>
                    <small>{{ item.username || `UID ${item.userId}` }}</small>
                  </span>
                  <Icon name="chevron-right" :size="14" />
                </button>
              </div>
            </div>

            <p v-if="phoneError" class="kg-popup-notice">
              <i class="kg-popup-notice-icon">!</i>
              <span>{{ phoneError }}</span>
            </p>
          </template>

          <template v-else>
            <div class="kg-qrcode-ct">
              <h2 class="kg-qrcode-title">手机扫码，安全登录酷狗</h2>
              <div class="kg-qrcode-img-wrap">
                <img
                  v-if="qrImage"
                  class="kg-qrcode-img"
                  :src="qrImage"
                  alt="酷狗登录二维码"
                />
                <div v-else class="kg-qrcode-placeholder">
                  <Icon name="disc" :size="30" />
                  <span>{{ starting ? '正在生成二维码…' : '二维码已失效' }}</span>
                </div>
                <div v-if="account.qrState === 'scanned'" class="kg-qrcode-mask">
                  <Icon name="check" :size="24" />
                  <span>已扫码，请在手机上确认</span>
                </div>
              </div>
              <p class="kg-qrcode-desc">打开手机酷狗音乐，扫一扫登录</p>
              <button
                class="kg-qrcode-refresh"
                type="button"
                :disabled="starting"
                @click="begin"
              >
                {{ account.qrState === 'expired' ? '请点击刷新' : '刷新二维码' }}
              </button>
              <p v-if="error" class="kg-popup-notice">
                <i class="kg-popup-notice-icon">!</i>
                <span>{{ error }}</span>
              </p>
            </div>
          </template>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style scoped>
.login-mask {
  position: fixed;
  inset: 0;
  z-index: 950;
  background: rgba(4, 5, 8, 0.58);
  backdrop-filter: blur(5px);
}
.login-panel {
  position: fixed;
  top: 50%;
  left: 50%;
  z-index: 951;
  transform: translate(-50%, -50%);
  width: min(380px, 92vw);
  max-height: 90vh;
  overflow-y: auto;
  padding: 20px 22px 22px;
  border-radius: 10px;
  background: #fff;
  color: #222;
  box-shadow: 0 18px 60px rgba(0, 0, 0, 0.35);
  outline: none;
}
.login-mask[data-state='open'] {
  animation: login-fade 0.16s ease-out;
}
.login-panel[data-state='open'] {
  animation: login-pop 0.18s ease-out;
}
@keyframes login-fade {
  from {
    opacity: 0;
  }
}
@keyframes login-pop {
  from {
    opacity: 0;
    transform: translate(-50%, -48%) scale(0.98);
  }
}
.kg-popup-hd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.kg-popup-title {
  font-size: 16px;
  font-weight: 600;
  color: #222;
}
.kg-popup-close {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  flex: none;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: #999;
  cursor: pointer;
}
.kg-popup-close:hover {
  background: #f2f2f2;
  color: #333;
}
.kg-popup-close:focus {
  outline: none;
}
.kg-popup-close:focus-visible {
  outline: 2px solid #00a6ff;
  outline-offset: 1px;
}
.kg-popup-switch {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 4px;
}
.kg-switch-link {
  padding: 0;
  border: 0;
  background: none;
  font-size: 12px;
  color: #999;
  cursor: pointer;
}
.kg-switch-link.is-active {
  color: #00a6ff;
  font-weight: 600;
}
.kg-switch-sep {
  color: #ddd;
  font-size: 11px;
}
.kg-popup-ct {
  margin-top: 14px;
}
.kg-popup-bd {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.kg-popup-field {
  display: flex;
  align-items: center;
  gap: 8px;
}
.kg-popup-label {
  width: 54px;
  flex: none;
  font-size: 12.5px;
  color: #333;
}
.kg-popup-input {
  flex: 1;
  min-width: 0;
  height: 36px;
  padding: 0 10px;
  border: 1px solid #ddd;
  border-radius: 4px;
  background: #fff;
  color: #222;
  font-size: 13px;
  outline: none;
}
.kg-popup-input::placeholder {
  color: #b5b5b5;
}
.kg-popup-input:focus {
  border-color: #00a6ff;
  box-shadow: 0 0 0 2px rgba(0, 166, 255, 0.12);
}
.kg-code-wrap {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: 8px;
}
.kg-code-wrap .kg-popup-input {
  flex: 1;
}
.kg-popup-send-code {
  flex: none;
  padding: 0;
  border: 0;
  background: none;
  color: #00a6ff;
  font-size: 12px;
  cursor: pointer;
  white-space: nowrap;
}
.kg-popup-send-code:disabled {
  color: #aaa;
  cursor: default;
}
.kg-popup-login-btn {
  width: 100%;
  height: 38px;
  margin-top: 2px;
  border: 0;
  border-radius: 4px;
  background: #00a6ff;
  color: #fff;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
}
.kg-popup-login-btn:hover:not(:disabled) {
  background: #0097e6;
}
.kg-popup-login-btn:disabled {
  opacity: 0.6;
  cursor: default;
}
.kg-popup-notice {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 10px 0 0;
  padding: 7px 9px;
  border-radius: 4px;
  background: #fff1f0;
  border: 1px solid #ffd6d3;
  color: #d93025;
  font-size: 12px;
  line-height: 1.5;
}
.kg-popup-notice-icon {
  display: grid;
  place-items: center;
  width: 14px;
  height: 14px;
  flex: none;
  border-radius: 50%;
  background: #d93025;
  color: #fff;
  font-size: 10px;
  font-style: normal;
  font-weight: 700;
}
.kg-popup-acc-list-box {
  padding: 12px;
  border: 1px solid #eee;
  border-radius: 6px;
  background: #fafafa;
}
.sa-title {
  margin-bottom: 8px;
  font-size: 12.5px;
  color: #333;
}
.account-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.kg-account-option {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 7px 8px;
  border: 1px solid #e5e5e5;
  border-radius: 4px;
  background: #fff;
  text-align: left;
  color: #222;
  cursor: pointer;
}
.kg-account-option:hover:not(:disabled) {
  border-color: #00a6ff;
}
.kg-account-option:disabled {
  opacity: 0.55;
  cursor: default;
}
.kg-account-avatar {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  flex: none;
  overflow: hidden;
  border-radius: 50%;
  background: #eef8ff;
  color: #00a6ff;
  font-size: 12px;
  font-weight: 600;
}
.kg-account-avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.kg-account-copy {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  gap: 2px;
}
.kg-account-copy b {
  font-size: 12.5px;
  font-weight: 600;
  color: #222;
}
.kg-account-copy small {
  overflow: hidden;
  color: #999;
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kg-qrcode-ct {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 2px;
}
.kg-qrcode-title {
  margin: 2px 0 12px;
  font-size: 15px;
  font-weight: 600;
  color: #222;
}
.kg-qrcode-img-wrap {
  position: relative;
  display: grid;
  place-items: center;
  width: 180px;
  height: 180px;
  overflow: hidden;
  border: 1px solid #eee;
  border-radius: 4px;
  background: #fff;
}
.kg-qrcode-img {
  display: block;
  width: 180px;
  height: 180px;
}
.kg-qrcode-placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  color: #aaa;
  font-size: 12px;
}
.kg-qrcode-mask {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  background: rgba(255, 255, 255, 0.94);
  color: #333;
  font-size: 12px;
  font-weight: 500;
}
.kg-qrcode-desc {
  margin-top: 10px;
  font-size: 12px;
  color: #666;
}
.kg-qrcode-refresh {
  height: 32px;
  margin-top: 12px;
  padding: 0 14px;
  border: 1px solid #00a6ff;
  border-radius: 4px;
  background: none;
  color: #00a6ff;
  font-size: 12.5px;
  cursor: pointer;
}
.kg-qrcode-refresh:hover:not(:disabled) {
  background: #f0faff;
}
.kg-qrcode-refresh:disabled {
  opacity: 0.55;
  cursor: default;
}
</style>

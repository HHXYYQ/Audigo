import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { KugouSession } from '@/api/types'

const empty: KugouSession = {
  loggedIn: false,
  nickname: '',
  userId: 0,
  avatarUrl: '',
  vipUntil: 0,
  deviceReady: false,
}

/** 酷狗概念版账号状态。全局只在这里缓存一份，避免每个页面各查一次。 */
export const useAccountStore = defineStore('account', () => {
  const session = ref<KugouSession>({ ...empty })
  const loading = ref(false)
  const qrContent = ref('')
  const qrState = ref<'idle' | 'waiting' | 'scanned' | 'expired' | 'done'>('idle')
  /** 记住这个客户端最近一次成功登录的账号；手机号多账号时优先自动沿用它。 */
  const preferredUserId = ref(Number(localStorage.getItem('audigo.kugou.preferredUserId') || 0))

  function rememberPreferred(userId: number) {
    if (!userId || preferredUserId.value === userId) return
    preferredUserId.value = userId
    localStorage.setItem('audigo.kugou.preferredUserId', String(userId))
  }

  const loggedIn = computed(() => session.value.loggedIn)
  const displayName = computed(() =>
    session.value.loggedIn ? session.value.nickname || `用户 ${session.value.userId}` : '未登录',
  )
  const vipText = computed(() => {
    const until = session.value.vipUntil
    if (!until) return '未知'
    const left = until * 1000 - Date.now()
    if (left <= 0) return '已过期'
    const hours = Math.floor(left / 3600000)
    if (hours >= 24) return `${Math.floor(hours / 24)} 天 ${hours % 24} 小时`
    return `${Math.max(1, hours)} 小时`
  })

  async function refresh() {
    loading.value = true
    try {
      session.value = await api.kugouSession()
      if (session.value.loggedIn) rememberPreferred(session.value.userId)
    } finally {
      loading.value = false
    }
  }

  async function startLogin() {
    const qr = await api.kugouQr()
    qrContent.value = qr.content
    qrState.value = 'waiting'
    return qr.key
  }

  /** 返回 true 表示登录成功，调用方可以停止轮询 */
  async function poll(key: string): Promise<boolean> {
    const res = await api.kugouQrCheck(key)
    if (res.status === 4) {
      qrState.value = 'done'
      qrContent.value = ''
      await refresh()
      return true
    }
    if (res.status === 2) qrState.value = 'scanned'
    else if (res.status === 0) qrState.value = 'expired'
    else qrState.value = 'waiting'
    return false
  }

  async function logout() {
    await api.kugouLogout()
    qrContent.value = ''
    qrState.value = 'idle'
    await refresh()
  }

  async function claimVip(): Promise<number> {
    const hours = await api.kugouClaimVip()
    await refresh()
    return hours
  }

  async function loginByCode(mobile: string, code: string, userId?: number) {
    const res = await api.kugouLoginCellphone(mobile, code, userId)
    if (res.needAccount) return res
    session.value = res.session ?? (await api.kugouSession())
    if (session.value.userId) rememberPreferred(session.value.userId)
    qrState.value = 'done'
    qrContent.value = ''
    await refresh()
    return res
  }

  return {
    session,
    loading,
    qrContent,
    qrState,
    preferredUserId,
    loggedIn,
    displayName,
    vipText,
    refresh,
    startLogin,
    poll,
    logout,
    claimVip,
    loginByCode,
  }
})

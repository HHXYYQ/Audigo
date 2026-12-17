import type { DesktopApi } from './contract'
import { tauriApi } from './tauri'

/** Tauri 环境检测：注入 __TAURI_INTERNALS__ 才走真实后端 */
export const isTauri = (): boolean =>
  typeof window !== 'undefined' &&
  Object.prototype.hasOwnProperty.call(window, '__TAURI_INTERNALS__')

/**
 * 默认指向真实后端；浏览器预览时由 initApi() 换成 MockApi。
 * MockApi 只在非 Tauri 环境动态加载，不进入桌面生产包。
 */
export let api: DesktopApi = tauriApi

export async function initApi(): Promise<void> {
  if (isTauri()) return
  const { MockApi } = await import('./mock')
  api = new MockApi()
}

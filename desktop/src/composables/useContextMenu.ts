import { reactive } from 'vue'
import type { IconName } from '@/components/base/icons'

export interface MenuItem {
  label: string
  icon?: IconName
  danger?: boolean
  disabled?: boolean
  divider?: boolean
  action?: () => void
}

const state = reactive({
  visible: false,
  x: 0,
  y: 0,
  items: [] as MenuItem[],
})

export function useContextMenu() {
  function open(e: MouseEvent, items: MenuItem[]) {
    e.preventDefault()
    e.stopPropagation()
    state.items = items
    state.x = e.clientX
    state.y = e.clientY
    state.visible = true
  }

  function close() {
    state.visible = false
  }

  return { state, open, close }
}

export const contextMenuState = state

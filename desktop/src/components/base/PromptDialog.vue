<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import IconButton from './IconButton.vue'
import AppButton from './AppButton.vue'

const props = withDefaults(
  defineProps<{
    open: boolean
    title: string
    description?: string
    initial?: string
    placeholder?: string
    confirmText?: string
    busy?: boolean
  }>(),
  {
    description: '',
    initial: '',
    placeholder: '',
    confirmText: '确定',
    busy: false,
  },
)

const emit = defineEmits<{
  close: []
  submit: [value: string]
}>()

const value = ref('')
const input = ref<HTMLInputElement | null>(null)

watch(
  () => props.open,
  async (open) => {
    if (!open) return
    value.value = props.initial
    await nextTick()
    input.value?.focus()
    input.value?.select()
  },
)

function close() {
  if (!props.busy) emit('close')
}

function submit() {
  if (props.busy) return
  const text = value.value.trim()
  if (!text) return
  emit('submit', text)
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    e.stopPropagation()
    close()
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div v-if="open" class="pd-mask" @click.self="close" @keydown="onKey">
        <form class="pd-panel" role="dialog" @submit.prevent="submit">
          <header class="pd-head">
            <div>
              <h2 class="pd-title">{{ title }}</h2>
              <p v-if="description" class="pd-desc">{{ description }}</p>
            </div>
            <IconButton name="x" :size="16" title="关闭" @click="close" />
          </header>
          <input
            ref="input"
            v-model="value"
            class="pd-input"
            type="text"
            maxlength="40"
            :placeholder="placeholder"
          />
          <footer class="pd-actions">
            <AppButton variant="secondary" size="sm" :disabled="busy" @click="close">
              取消
            </AppButton>
            <AppButton
              variant="primary"
              size="sm"
              native-type="submit"
              :loading="busy"
              :disabled="!value.trim()"
            >
              {{ busy ? '处理中…' : confirmText }}
            </AppButton>
          </footer>
        </form>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.pd-mask {
  position: fixed;
  inset: 0;
  z-index: 900;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(4, 5, 8, 0.55);
  backdrop-filter: blur(4px);
}
.pd-panel {
  width: min(380px, 92vw);
  padding: 18px;
  border-radius: var(--radius-lg);
  background: var(--glass);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
}
.pd-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 14px;
}
.pd-title {
  font-size: 15px;
  font-weight: 600;
}
.pd-desc {
  margin-top: 5px;
  font-size: 12px;
  color: var(--text-3);
  line-height: 1.5;
}
.pd-input {
  width: 100%;
  height: 38px;
  padding: 0 12px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
  background: var(--surface-2);
  color: var(--text);
  font-size: 13px;
  outline: none;
}
.pd-input:focus {
  border-color: var(--brand);
}
.pd-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}
</style>

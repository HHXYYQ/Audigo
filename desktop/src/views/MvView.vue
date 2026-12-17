<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { convertFileSrc } from '@tauri-apps/api/core'
import { api } from '@/api'
import type { MvDetail } from '@/api/types'
import AppButton from '@/components/base/AppButton.vue'
import BackLink from '@/components/base/BackLink.vue'
import EmptyState from '@/components/base/EmptyState.vue'
import PageHeader from '@/components/base/PageHeader.vue'
import PageView from '@/components/base/PageView.vue'
import StatusPanel from '@/components/base/StatusPanel.vue'
import { useUiStore } from '@/stores/ui'

const route = useRoute()
const ui = useUiStore()

const hash = ref(String(route.params.hash ?? ''))
const title = ref(String(route.query.title ?? 'MV'))
const artist = ref(String(route.query.artist ?? ''))
const cover = ref(String(route.query.cover ?? ''))
const src = ref('')
const localPath = ref('')
const remoteUrl = ref('')
const loading = ref(true)
const failed = ref('')
const videoFailed = ref(false)
const detail = ref<MvDetail | null>(null)
const mvId = ref(String(route.query.mvId ?? ''))
// 切换 MV 时旧请求可能晚返回，只有最新一次的响应能写入画面
let loadSeq = 0

async function load() {
  const seq = ++loadSeq
  if (!hash.value) {
    loading.value = false
    failed.value = '缺少 MV hash'
    return
  }
  loading.value = true
  failed.value = ''
  videoFailed.value = false
  src.value = ''
  localPath.value = ''
  remoteUrl.value = ''
  if (mvId.value) {
    api
      .kugouMvDetail(mvId.value)
      .then((value) => {
        if (seq !== loadSeq) return
        detail.value = value
        if (value) {
          if (!title.value || title.value === 'MV') title.value = value.name || title.value
          if (!artist.value) artist.value = value.artist
          if (!cover.value) cover.value = value.coverUrl
        }
      })
      .catch(() => {
        if (seq === loadSeq) detail.value = null
      })
  } else {
    detail.value = null
  }
  try {
    // 先走本地缓存：WebView2 不允许 <video> 直接加载远程地址
    const path = await api.kugouMvCache(hash.value)
    if (seq !== loadSeq) return
    localPath.value = path
    src.value = convertFileSrc(path)
    void api
      .kugouMvUrl(hash.value)
      .then((url) => {
        if (seq === loadSeq) remoteUrl.value = url ?? ''
      })
      .catch(() => {})
  } catch (e) {
    if (seq === loadSeq) failed.value = `MV 缓存失败：${e}`
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function onVideoError() {
  videoFailed.value = true
}

async function copyUrl() {
  const url = remoteUrl.value || src.value
  if (!url) return
  try {
    await navigator.clipboard.writeText(url)
    ui.toast('已复制视频直链', 'success')
  } catch {
    ui.toast('复制失败，可以手动选中地址', 'error')
  }
}

async function reveal() {
  if (!localPath.value) return
  try {
    await api.revealFile(localPath.value)
  } catch (e) {
    ui.toast(`打不开文件夹：${e}`, 'error')
  }
}

onMounted(() => void load())
watch(
  () => route.params.hash,
  (v) => {
    hash.value = String(v ?? '')
    title.value = String(route.query.title ?? 'MV')
    artist.value = String(route.query.artist ?? '')
    cover.value = String(route.query.cover ?? '')
    mvId.value = String(route.query.mvId ?? '')
    void load()
  },
)
</script>

<template>
  <PageView>
    <BackLink />

    <PageHeader :title="title" :description="artist" />

    <div class="meta">
      <p v-if="detail?.description" class="mv-desc">{{ detail.description }}</p>
      <p v-if="detail?.playCount" class="mv-meta">
        {{ detail.playCount.toLocaleString() }} 次播放
        <template v-if="detail.publishTime"> · {{ detail.publishTime }}</template>
      </p>
      <p class="cache-note">首次打开会把 MV 缓存到本地，之后秒开</p>
    </div>

    <div class="stage">
      <StatusPanel v-if="loading" kind="loading" title="正在缓存 MV（首次约 20MB）…" />
      <StatusPanel
        v-else-if="failed"
        kind="error"
        title="MV 加载失败"
        :description="failed"
        action-label="重试"
        @action="load"
      />
      <div v-else-if="videoFailed" class="stage-state">
        <EmptyState
          icon="info"
          title="这个视频的封装/编码内置播放器解不了"
          description="文件已经缓存到本地，可以用 PotPlayer / VLC 打开。"
        >
          <div class="fallback-actions">
            <AppButton variant="primary" size="sm" @click="reveal">
              在文件夹中显示
            </AppButton>
            <AppButton variant="secondary" size="sm" @click="copyUrl">
              复制视频直链
            </AppButton>
          </div>
          <p class="url">{{ remoteUrl || localPath }}</p>
        </EmptyState>
      </div>
      <StatusPanel
        v-else-if="!src"
        kind="empty"
        title="没有拿到可播放的 MV 文件"
        action-label="重试"
        @action="load"
      />
      <video
        v-else
        :key="src"
        class="video"
        :poster="cover || undefined"
        :src="src"
        controls
        autoplay
        playsinline
        @error="onVideoError"
      />
    </div>
  </PageView>
</template>

<style scoped>
.meta {
  margin: -8px 0 18px;
}
.mv-desc {
  max-width: 760px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--text-2);
  white-space: pre-line;
}
.mv-meta {
  margin-top: 6px;
  font-size: 11px;
  color: var(--text-3);
}
.cache-note {
  margin-top: 4px;
  font-size: 11px;
  color: var(--text-3);
  opacity: 0.7;
}
.stage {
  position: relative;
  border-radius: var(--radius-xl);
  overflow: hidden;
  background: #0b0b0d;
  border: 1px solid var(--border);
  aspect-ratio: 16 / 9;
}
.stage :deep(.loading),
.stage :deep(.empty) {
  height: 100%;
}
.video {
  width: 100%;
  height: 100%;
  background: #000;
}
.stage-state {
  display: flex;
  height: 100%;
  align-items: center;
  justify-content: center;
  color: #cfcfd4;
}
.fallback-actions {
  display: flex;
  gap: 8px;
  margin-top: 6px;
}
.url {
  max-width: 640px;
  margin-top: 8px;
  font-size: 10.5px;
  color: #707078;
  word-break: break-all;
}
</style>

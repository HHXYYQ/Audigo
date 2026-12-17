<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import PageView from '@/components/base/PageView.vue'
import PageHeader from '@/components/base/PageHeader.vue'
import Icon from '@/components/base/Icon.vue'
import IconButton from '@/components/base/IconButton.vue'
import AppButton from '@/components/base/AppButton.vue'
import type { IconName } from '@/components/base/icons'
import qqGroupQr from '@/assets/qq-group-qr.png'

interface LegalSection {
  key: string
  title: string
  icon: IconName
  summary: string
  paragraphs?: { text: string; emphasis?: boolean }[]
  items?: { label: string; text: string }[]
  start?: number
}

const changelog = [
  {
    version: '2.0.0',
    date: '2026-12-17',
    current: true,
    items: [
      '在线播放边听边缓存，拖动进度条可精准跳转',
      '歌词按真实演唱时间轴高亮，间奏不再停留在旧句',
      '任务栏 / 桌面歌词与主播放器状态同步',
      '新增 QQ 交流群入口与关于页条款弹窗',
      '补充自动化测试与 CI 校验',
    ],
  },
  {
    version: '1.0.0',
    date: '2026-12-08',
    current: false,
    items: [
      'Tauri 2 + Vue 3 桌面版发布',
      '本地音乐扫描、酷狗在线音源、下载与歌词',
      '歌单广场、榜单、私人 FM 与桌面歌词',
    ],
  },
]

const sections: LegalSection[] = [
  {
    key: 'copyright',
    title: '版权与使用',
    icon: 'info',
    summary: '仅供学习研究 · 请尊重版权，支持正版',
    paragraphs: [
      { text: '本项目仅供学习使用，请尊重版权，请勿利用此项目从事商业行为及非法用途！' },
      {
        text: '使用本项目的过程中可能会产生版权数据。对于这些版权数据，本项目不拥有它们的所有权。为了避免侵权，使用者务必在 24 小时内清除使用本项目的过程中所产生的版权数据。',
      },
      {
        text: '由于使用本项目产生的包括由于本协议或由于使用或无法使用本项目而引起的任何性质的任何直接、间接、特殊、偶然或结果性损害（包括但不限于因商誉损失、停工、计算机故障或故障引起的损害赔偿，或任何及所有其他商业损害或损失）由使用者负责。',
      },
      {
        text: '禁止在违反当地法律法规的情况下使用本项目。对于使用者在明知或不知当地法律法规不允许的情况下使用本项目所造成的任何违法违规行为由使用者承担，本项目不承担由此造成的任何直接、间接、特殊、偶然或结果性责任。',
      },
      { text: '音乐平台不易，请尊重版权，支持正版。', emphasis: true },
      { text: '本项目仅用于对技术可行性的探索及研究，不接受任何商业（包括但不限于广告等）合作及捐赠。' },
      { text: '如果官方音乐平台觉得本项目不妥，可联系本项目更改或移除。' },
    ],
  },
  {
    key: 'disclaimer',
    title: '免责声明',
    icon: 'info',
    summary: '资源来源、外部链接与数据责任边界',
    items: [
      {
        label: '授权范围',
        text: '本软件为免费软件，授予您在本机安装、使用和复制本软件的权利。未经作者书面许可，不得对本软件或其安装包进行商业性销售或捆绑分发。',
      },
      {
        label: '资源免责声明',
        text: '本软件内展示和提供的资源（包括但不限于音乐、音频、封面图片、歌词与元数据）均来自公开互联网或用户本地导入，仅供学习、交流与测试使用。资源的版权归属原作者或版权方所有。若您是相关资源的版权所有者并认为内容侵犯了您的权益，请联系我们，核实后将在 24 小时内删除。',
      },
      {
        label: '广告与外部链接',
        text: '软件内展示的外部链接与第三方地址由第三方提供，本软件不对其实际内容、可用性与安全性作任何担保。请勿相信任何付费推广、广告或索要密码的行为。',
      },
      {
        label: '数据免责',
        text: '因使用本软件下载、播放或运行第三方内容所产生的任何数据丢失、系统损坏或法律风险，由用户自行承担。使用第三方内容前请自行确认其来源与安全性。',
      },
    ],
  },
  {
    key: 'privacy',
    title: '隐私与其他',
    icon: 'info',
    summary: '本地优先 · 不上传用户数据',
    start: 5,
    items: [
      {
        label: '隐私',
        text: '本软件为本地优先应用，除封面图片、歌词等资源必要的网络加载外，不会上传任何用户数据。',
      },
      {
        label: '其他',
        text: '使用本软件即表示您已阅读并同意以上条款。如您不同意，请停止使用并卸载本软件。',
      },
    ],
  },
]

const active = ref<LegalSection | null>(null)
const qqOpen = ref(false)
const updateOpen = ref(false)
const QQ_GROUP = '894356872'
const CURRENT_VERSION = '2.0.0'

function open(section: LegalSection) {
  active.value = section
}

function close() {
  active.value = null
  qqOpen.value = false
  updateOpen.value = false
}

async function copyGroup() {
  try {
    await navigator.clipboard.writeText(QQ_GROUP)
  } catch {
    // 无剪贴板权限时退化为选中文本，用户可手动复制
  }
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && (active.value || qqOpen.value || updateOpen.value)) {
    e.stopPropagation()
    close()
  }
}

onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <PageView narrow fill>
    <PageHeader title="关于" description="版权、免责声明与使用条款" />

    <div class="about-body">
      <section class="about-hero">
        <div class="about-mark">
          <Icon name="headphones" :size="26" />
        </div>
        <div class="about-copy">
          <p class="about-name">AudiGo Desktop</p>
          <p class="about-version">Version 2.0</p>
        </div>
        <AppButton
          class="about-update-btn"
          variant="soft"
          size="sm"
          icon="refresh"
          @click="updateOpen = true"
        >
          检查更新
        </AppButton>
      </section>

      <section class="about-changelog">
        <div class="changelog-head">
          <h2 class="changelog-title">更新日志</h2>
          <span class="changelog-sub">AudiGo 的版本变化</span>
        </div>
        <div class="changelog-list">
          <div
            v-for="entry in changelog"
            :key="entry.version"
            class="changelog-entry"
            :class="{ 'is-current': entry.current }"
          >
            <div class="changelog-meta">
              <span class="changelog-version">v{{ entry.version }}</span>
              <span v-if="entry.current" class="changelog-badge">当前版本</span>
              <span class="changelog-date">{{ entry.date }}</span>
            </div>
            <ul class="changelog-items">
              <li v-for="(item, i) in entry.items" :key="i">{{ item }}</li>
            </ul>
          </div>
        </div>
      </section>

      <div class="about-links">
        <button
          v-for="section in sections"
          :key="section.key"
          class="about-link"
          type="button"
          @click="open(section)"
        >
          <span class="about-link-icon"><Icon :name="section.icon" :size="15" /></span>
          <span class="about-link-copy">
            <span class="about-link-title">{{ section.title }}</span>
            <span class="about-link-summary">{{ section.summary }}</span>
          </span>
          <Icon class="about-link-arrow" name="chevron-right" :size="16" />
        </button>
        <button class="about-link about-link-qq" type="button" @click="qqOpen = true">
          <span class="about-link-icon qq-icon"><Icon name="qq" :size="17" /></span>
          <span class="about-link-copy">
            <span class="about-link-title">交流群</span>
            <span class="about-link-summary">QQ 群 {{ QQ_GROUP }}</span>
          </span>
          <Icon class="about-link-arrow" name="chevron-right" :size="16" />
        </button>
      </div>

      <footer class="about-footer">
        <p>版权所有 © 2026 AudiGo · All rights reserved.</p>
      </footer>
    </div>

    <Teleport to="body">
      <Transition name="legal-fade">
        <div v-if="active" class="legal-mask" @click.self="close">
          <section class="legal-panel" role="dialog" aria-modal="true" :aria-label="active.title">
            <header class="legal-head">
              <div class="legal-head-copy">
                <h2>{{ active.title }}</h2>
                <p>请仔细阅读以下条款</p>
              </div>
              <IconButton name="x" :size="16" title="关闭" @click="close" />
            </header>
            <div class="legal-content">
              <template v-if="active.paragraphs">
                <p
                  v-for="(para, i) in active.paragraphs"
                  :key="i"
                  :class="{ 'legal-em': para.emphasis }"
                >
                  {{ para.text }}
                </p>
              </template>
              <ol v-else-if="active.items" class="legal-list" :start="active.start">
                <li v-for="(item, i) in active.items" :key="i">
                  <strong>{{ item.label }}</strong>
                  {{ item.text }}
                </li>
              </ol>
            </div>
          </section>
        </div>
      </Transition>

      <Transition name="legal-fade">
        <div v-if="updateOpen" class="legal-mask" @click.self="close">
          <section class="legal-panel update-panel" role="dialog" aria-modal="true" aria-label="检查更新">
            <header class="legal-head">
              <div class="legal-head-copy">
                <h2>检查更新</h2>
                <p>当前版本信息</p>
              </div>
              <IconButton name="x" :size="16" title="关闭" @click="close" />
            </header>
            <div class="update-content">
              <div class="update-current">
                <span class="update-version">v{{ CURRENT_VERSION }}</span>
                <span class="update-latest">当前已是最新版本</span>
              </div>
              <p class="update-hint">新版本发布后会在这里提示，也可以在更新日志里查看历史版本。</p>
              <AppButton variant="primary" size="sm" @click="close">知道了</AppButton>
            </div>
          </section>
        </div>
      </Transition>

      <Transition name="legal-fade">
        <div v-if="qqOpen" class="legal-mask" @click.self="close">
          <section class="legal-panel qq-panel" role="dialog" aria-modal="true" aria-label="QQ 交流群">
            <header class="legal-head">
              <div class="legal-head-copy">
                <h2>QQ 交流群</h2>
                <p>扫码加入或搜索群号</p>
              </div>
              <IconButton name="x" :size="16" title="关闭" @click="close" />
            </header>
            <div class="qq-content">
              <img class="qq-qr" :src="qqGroupQr" alt="QQ 群二维码" />
              <div class="qq-number">
                <span class="qq-number-label">群号</span>
                <span class="qq-number-value">{{ QQ_GROUP }}</span>
              </div>
              <button class="qq-copy" type="button" @click="copyGroup">复制群号</button>
            </div>
          </section>
        </div>
      </Transition>
    </Teleport>
  </PageView>
</template>

<style scoped>
.about-body {
  display: flex;
  flex-direction: column;
  flex: 1;
  gap: 10px;
}

.about-hero {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 18px 20px;
  border-radius: var(--radius-lg);
  background:
    radial-gradient(120% 180% at 0% 0%, var(--brand-soft), transparent 58%),
    var(--surface);
  border: 1px solid var(--border);
}
.about-mark {
  display: grid;
  place-items: center;
  width: 52px;
  height: 52px;
  border-radius: 16px;
  background: linear-gradient(135deg, var(--brand), #7b5cff);
  color: #fff;
  box-shadow: 0 10px 30px var(--brand-glow);
  flex: none;
}
.about-copy {
  flex: 1;
  min-width: 0;
}
.about-name {
  font-size: 17px;
  font-weight: 650;
  letter-spacing: 0.2px;
}
.about-version {
  margin-top: 3px;
  font-size: 11px;
  color: var(--text-3);
  letter-spacing: 0.4px;
  text-transform: uppercase;
}
.about-update-btn {
  flex: none;
}

.about-changelog {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  padding: 18px 20px;
  border-radius: var(--radius-lg);
  background: var(--surface);
  border: 1px solid var(--border);
}
.changelog-head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border);
  flex: none;
}
.changelog-title {
  font-size: 14px;
  font-weight: 650;
  color: var(--text);
}
.changelog-sub {
  font-size: 11px;
  color: var(--text-3);
}
.changelog-list {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 14px 2px 4px;
  overflow-y: auto;
  min-height: 0;
}
.changelog-entry {
  padding-left: 12px;
  border-left: 2px solid var(--border);
}
.changelog-entry.is-current {
  border-left-color: var(--brand);
}
.changelog-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 7px;
}
.changelog-version {
  font-family: var(--font-num);
  font-size: 13px;
  font-weight: 650;
  color: var(--text);
}
.changelog-badge {
  padding: 2px 7px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand);
  font-size: 10px;
}
.changelog-date {
  font-family: var(--font-num);
  font-size: 11px;
  color: var(--text-3);
}
.changelog-items {
  margin: 0;
  padding-left: 18px;
  color: var(--text-2);
  font-size: 12px;
  line-height: 1.9;
  list-style: disc;
}
.changelog-items li::marker {
  color: var(--text-3);
}

.about-links {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
  flex: none;
}
.about-link {
  position: relative;
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 8px;
  min-width: 0;
  padding: 9px 11px;
  border-radius: var(--radius-md);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--text);
  text-align: left;
  cursor: pointer;
  transition:
    border-color var(--dur-fast) var(--ease),
    background var(--dur-fast) var(--ease),
    transform var(--dur-fast) var(--ease);
}
.about-link:hover {
  border-color: var(--brand);
  background: var(--surface-2);
}
.about-link:active {
  transform: scale(0.995);
}
.about-link-icon {
  display: grid;
  place-items: center;
  width: 25px;
  height: 25px;
  border-radius: 8px;
  background: var(--brand-soft);
  color: var(--brand);
  flex: none;
}
.about-link-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-width: 0;
}
.about-link-title {
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}
.about-link-summary {
  font-size: 10.5px;
  color: var(--text-3);
  line-height: 1.4;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.about-link-arrow {
  color: var(--text-3);
  flex: none;
  width: 14px;
}
.qq-icon {
  background: rgba(18, 183, 245, 0.14);
  color: #12b7f5;
}

.about-footer {
  padding: 10px 2px 0;
  color: var(--text-3);
  font-size: 11px;
  line-height: 1.8;
  text-align: center;
}
.about-footer p {
  margin: 0;
}

/* 弹窗 */
.legal-mask {
  position: fixed;
  inset: 0;
  z-index: 900;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(4, 5, 8, 0.58);
  backdrop-filter: blur(4px);
}
.legal-panel {
  display: flex;
  flex-direction: column;
  width: min(560px, 92vw);
  max-height: min(80vh, 680px);
  border-radius: var(--radius-lg);
  background: var(--glass);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}
.legal-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 20px 14px;
  border-bottom: 1px solid var(--border);
  flex: none;
}
.legal-head-copy h2 {
  font-size: 16px;
  font-weight: 600;
}
.legal-head-copy p {
  margin-top: 4px;
  font-size: 11.5px;
  color: var(--text-3);
}
.legal-content {
  padding: 16px 20px 20px;
  overflow-y: auto;
  color: var(--text-2);
  font-size: 12.5px;
  line-height: 1.85;
}
.legal-content p {
  margin: 0 0 10px;
  text-align: justify;
}
.legal-content p:last-child {
  margin-bottom: 0;
}
.legal-em {
  color: var(--text) !important;
  font-weight: 600;
}
.legal-list {
  margin: 0;
  padding-left: 22px;
  list-style: decimal;
}
.legal-list li {
  margin-bottom: 10px;
}
.legal-list li:last-child {
  margin-bottom: 0;
}
.legal-list li::marker {
  color: var(--text-3);
}
.legal-list strong {
  display: inline-block;
  margin-right: 6px;
  color: var(--text);
  font-weight: 600;
}

/* 更新弹窗 */
.update-panel {
  width: min(380px, 92vw);
}
.update-content {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  padding: 22px 20px;
  text-align: center;
}
.update-current {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
}
.update-version {
  font-family: var(--font-num);
  font-size: 26px;
  font-weight: 700;
  color: var(--brand);
}
.update-latest {
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--brand-soft);
  color: var(--brand);
  font-size: 11px;
}
.update-hint {
  margin: 0;
  color: var(--text-3);
  font-size: 11.5px;
  line-height: 1.7;
}

/* QQ 弹窗 */
.qq-panel {
  width: min(380px, 92vw);
}
.qq-content {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  padding: 18px 20px 22px;
}
.qq-qr {
  width: 200px;
  height: 200px;
  border-radius: 12px;
  background: #fff;
  object-fit: contain;
}
.qq-number {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.qq-number-label {
  color: var(--text-3);
  font-size: 11.5px;
}
.qq-number-value {
  font-family: var(--font-num);
  font-size: 20px;
  font-weight: 650;
  letter-spacing: 1px;
  color: var(--text);
}
.qq-copy {
  padding: 7px 18px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
  background: var(--surface-2);
  color: var(--text-2);
  font-size: 12px;
  cursor: pointer;
  transition:
    border-color var(--dur-fast) var(--ease),
    color var(--dur-fast) var(--ease);
}
.qq-copy:hover {
  border-color: var(--brand);
  color: var(--brand);
}

.legal-fade-enter-active,
.legal-fade-leave-active {
  transition: opacity var(--dur-fast) var(--ease);
}
.legal-fade-enter-from,
.legal-fade-leave-to {
  opacity: 0;
}
</style>

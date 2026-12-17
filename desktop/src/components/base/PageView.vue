<script setup lang="ts">
withDefaults(
  defineProps<{
    /** 窄版内容区，适合账号、设置这类表单型页面 */
    narrow?: boolean
    /** 内容区最大宽度，默认 1440 */
    maxWidth?: number
    /** 去掉内边距，交给页面自己控制 */
    flush?: boolean
    /** 内容区撑满视口高度，便于把部分内容固定到底部 */
    fill?: boolean
  }>(),
  { narrow: false, maxWidth: 1440, flush: false, fill: false },
)
</script>

<template>
  <div class="page-view" :class="{ 'is-flush': flush, 'is-fill': fill }">
    <div
      class="page-inner"
      :class="{ 'is-narrow': narrow, 'is-fill': fill }"
      :style="{ maxWidth: narrow ? undefined : `${maxWidth}px` }"
    >
      <slot />
    </div>
  </div>
</template>

<style scoped>
.page-view {
  height: 100%;
  overflow-y: auto;
  padding: 20px 32px 40px;
}
.page-view.is-flush {
  padding: 0;
}
.page-view.is-fill {
  display: flex;
  flex-direction: column;
  /* 撑满模式下内容贴底，去掉默认底部内边距，否则底部会留一截空档 */
  padding-bottom: 0;
}
.page-inner {
  width: 100%;
  margin: 0 auto;
}
.page-inner.is-fill {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.page-inner.is-narrow {
  max-width: 920px;
}
</style>

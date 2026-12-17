<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    count: number
    itemHeight: number
    buffer?: number
  }>(),
  { buffer: 6 },
)

const viewport = ref<HTMLElement | null>(null)
const scrollTop = ref(0)
const viewHeight = ref(0)
let observer: ResizeObserver | null = null

const start = computed(() =>
  Math.max(0, Math.floor(scrollTop.value / props.itemHeight) - props.buffer),
)
const end = computed(() =>
  Math.min(
    props.count,
    Math.ceil((scrollTop.value + viewHeight.value) / props.itemHeight) + props.buffer,
  ),
)
const visible = computed(() =>
  Array.from({ length: Math.max(0, end.value - start.value) }, (_, i) => start.value + i),
)

function onScroll() {
  scrollTop.value = viewport.value?.scrollTop ?? 0
}

onMounted(() => {
  if (!viewport.value) return
  viewHeight.value = viewport.value.clientHeight
  observer = new ResizeObserver(() => {
    viewHeight.value = viewport.value?.clientHeight ?? 0
  })
  observer.observe(viewport.value)
})

onBeforeUnmount(() => observer?.disconnect())
</script>

<template>
  <div ref="viewport" class="vlist" @scroll.passive="onScroll">
    <div class="vlist-spacer" :style="{ height: `${count * itemHeight}px` }">
      <div class="vlist-body" :style="{ transform: `translateY(${start * itemHeight}px)` }">
        <div v-for="i in visible" :key="i" :style="{ height: `${itemHeight}px` }">
          <slot :index="i" />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.vlist {
  position: relative;
  height: 100%;
  overflow-y: auto;
  overflow-x: hidden;
  contain: strict;
}
.vlist-spacer {
  position: relative;
  width: 100%;
}
.vlist-body {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  will-change: transform;
}
</style>

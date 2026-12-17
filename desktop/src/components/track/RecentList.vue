<script setup lang="ts">
import { computed } from 'vue'
import type { HistoryTrack } from '@/api/types'
import TrackRow from './TrackRow.vue'

const props = withDefaults(
  defineProps<{
    tracks: HistoryTrack[]
    activeId?: number | null
    playing?: boolean
  }>(),
  { activeId: null, playing: false },
)

const emit = defineEmits<{ play: [index: number] }>()

interface Group {
  label: string
  items: Array<{ track: HistoryTrack; index: number }>
}

const groups = computed<Group[]>(() => {
  const startOfDay = (ts: number) => {
    const d = new Date(ts)
    d.setHours(0, 0, 0, 0)
    return d.getTime()
  }
  const today = startOfDay(Date.now())
  const out: Group[] = []
  props.tracks.forEach((track, index) => {
    const day = startOfDay(track.playedAt)
    const label = day === today ? '今天' : day === today - 86_400_000 ? '昨天' : '更早'
    let group = out.find((g) => g.label === label)
    if (!group) {
      group = { label, items: [] }
      out.push(group)
    }
    group.items.push({ track, index })
  })
  return out
})
</script>

<template>
  <div class="recent-list">
    <div class="rl-head">
      <span class="rl-index">#</span>
      <span />
      <span>标题</span>
      <span>专辑</span>
      <span class="rl-right">时长</span>
      <span />
    </div>
    <div class="rl-body">
      <section v-for="group in groups" :key="group.label" class="rl-group">
        <h2 class="rl-day">
          {{ group.label }}
          <span class="rl-day-count num">{{ group.items.length }} 首</span>
        </h2>
        <div v-for="item in group.items" :key="`${item.track.id}-${item.track.playedAt}`" class="rl-item">
          <TrackRow
            :track="item.track"
            :index="item.index"
            :active="item.track.id === activeId"
            :playing="playing"
            @play="emit('play', $event)"
          />
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.recent-list {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.rl-head {
  display: grid;
  grid-template-columns: 34px 40px minmax(140px, 2.2fr) minmax(90px, 1.4fr) 52px 62px;
  gap: 10px;
  align-items: center;
  height: 36px;
  padding: 0 10px;
  border-bottom: 1px solid var(--border);
  font-size: 11.5px;
  color: var(--text-3);
  flex: none;
}
.rl-index {
  text-align: center;
}
.rl-right {
  text-align: right;
}
.rl-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 0 16px;
}
.rl-group + .rl-group {
  margin-top: 6px;
}
.rl-day {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 12px 6px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-2);
  letter-spacing: 0.3px;
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--bg);
}
.rl-day-count {
  font-weight: 400;
  font-size: 10.5px;
  color: var(--text-3);
}
.rl-item {
  height: 56px;
}
</style>

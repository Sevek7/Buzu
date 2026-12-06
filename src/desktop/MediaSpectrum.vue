<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { onBeforeUnmount, onMounted, ref } from 'vue';
import type { SpectrumStyle } from './mediaClient';

defineProps<{ styleId: SpectrumStyle; reducedMotion: boolean }>();
const bands = ref<HTMLElement>();
const count = 14;
const prior = new Array<number>(count).fill(0);
let disposed = false;
let unlisten: UnlistenFn | undefined;
let received = false;

function paint(levels: number[]) {
  const children = bands.value?.children;
  if (!children || disposed) return;
  for (let index = 0; index < count; index++) {
    const value = levels[index] ?? 0;
    if (prior[index] !== value) {
      prior[index] = value;
      (children[index] as HTMLElement).style.setProperty('--band-level', String(value));
    }
  }
}
onMounted(async () => {
  const off = await listen<number[]>('buzu-spectrum', ({ payload }) => {
    received = true;
    paint(payload);
  }, { target: getCurrentWebviewWindow().label });
  if (disposed) { off(); return; }
  unlisten = off;
  try {
    const levels = await invoke<number[]>('media_levels');
    if (!received) paint(levels);
  } catch {
    // The live event stream still supplies frames after the mount.
  }
});
onBeforeUnmount(() => { disposed = true; unlisten?.(); });
</script>

<template>
  <span ref="bands" class="media-spectrum" :class="[{ 'spectrum-reduced': reducedMotion }, 'spectrum-' + styleId]" aria-hidden="true">
    <i v-for="index in count" :key="index" :style="{ '--band-index': index - 1 }"/>
  </span>
</template>

<style scoped>
.media-spectrum { display: inline-flex; align-items: end; gap: 2px; height: 17px; flex: none; }
.media-spectrum i {
  --band-level: 0;
  --band-color: hsl(calc(260deg + var(--band-index) * 11deg) 88% 75%);
  display: block;
  width: 3px;
  height: 100%;
  background: var(--band-color);
  border-radius: 2px;
  transform-origin: bottom;
  transform: scaleY(calc(.12 + var(--band-level) * .88));
  transition: transform 72ms linear;
}
.spectrum-wave { align-items: center; height: 19px; }
.spectrum-wave i { width: 2px; transform-origin: center; border-radius: 100%; }
.spectrum-ribbon { align-items: center; gap: 0; height: 19px; }
.spectrum-ribbon i {
  height: 8px;
  width: 4px;
  border-radius: 5px;
  transform-origin: center;
  transform: translateY(calc(var(--band-level) * -8px)) scaleY(calc(.28 + var(--band-level) * .87));
}
.spectrum-reduced i { transition: none; }
@media (prefers-reduced-motion:reduce) { .media-spectrum i { transition: none; } }
</style>

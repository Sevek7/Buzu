<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

interface TrayItem { id: string; name: string; icon: string | null }
type TrayAction = 'open' | 'menu';
const emit = defineEmits<{ opened: [] }>();
const items = ref<TrayItem[]>([]);
const busy = ref(true);
const error = ref('');
const failedImages = ref(new Set<string>());
const retryDelays = [120, 280, 500];
let closed = false;
let retryTimer: number | undefined;

const fallbackPaths = {
  bluetooth: 'M12 3v18l6-5-12-9m0 10 12-9-6-5',
  script: 'M8 7l-4 5 4 5m8-10 4 5-4 5m-2-12-4 14',
  graphics: 'M3 5h18v12H3zM8 21h8m-4-4v4M7 13l3-3 3 2 3-4',
  admin: 'M12 3l7 3v6c0 3.5-3 6.5-7 9-4-2.5-7-5.5-7-9V6l7-3zM9 12l2 2 4-4',
  app: 'M4 5h16v14H4zM4 10h16M8 7.5h.01',
};

function fallbackPath(name: string) {
  if (/\bbluetooth\b/i.test(name)) return fallbackPaths.bluetooth;
  if (/\.ahk\b|\bautohotkey\b/i.test(name)) return fallbackPaths.script;
  if (/\b(?:nvidia|geforce|gpu)\b/i.test(name)) return fallbackPaths.graphics;
  if (/\badministrator\b/i.test(name)) return fallbackPaths.admin;
  return fallbackPaths.app;
}

async function load(attempt = 0) {
  busy.value = true;
  error.value = '';
  let next: TrayItem[] = [];
  let failure = '';
  try {
    next = await invoke<TrayItem[]>('dock_tray');
  } catch (cause) {
    failure = String(cause);
  }
  if (closed) return;
  if (!next.length && attempt < retryDelays.length) {
    retryTimer = window.setTimeout(() => { void load(attempt + 1); }, retryDelays[attempt]);
    return;
  }
  items.value = next;
  error.value = failure;
  busy.value = false;
}

async function activate(request: { select?: string; action?: TrayAction; openHidden?: boolean }) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    await invoke<TrayItem[]>('dock_tray', request);
    if (!closed) emit('opened');
  } catch (cause) {
    if (!closed) error.value = String(cause);
  } finally {
    if (!closed) busy.value = false;
  }
}

onMounted(() => { void load(); });
onBeforeUnmount(() => {
  closed = true;
  window.clearTimeout(retryTimer);
});
</script>

<template>
  <div class="local-system-body" :aria-busy="busy" @contextmenu.prevent>
    <div v-if="items.length" class="tray-grid" role="group" aria-label="Programs in the Windows tray">
      <button v-for="item in items" :key="item.id" class="tray-tile" type="button"
        :aria-label="item.name" :title="item.name" :aria-disabled="busy"
        @click="activate({ select: item.id, action: 'open' })"
        @contextmenu.prevent="activate({ select: item.id, action: 'menu' })"
        @keydown.shift.f10.prevent="activate({ select: item.id, action: 'menu' })">
        <img v-if="item.icon && !failedImages.has(item.icon)" :src="item.icon" alt="" draggable="false" @error="failedImages.add(item.icon)" />
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"
          stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
          <path :d="fallbackPath(item.name)" />
        </svg>
      </button>
    </div>
    <p v-else-if="!error" class="local-system-note" role="status">{{ busy ? 'Reading the Windows tray…' : 'Tray icons are unavailable.' }}</p>
    <div v-if="error" class="tray-error">
      <p class="local-system-note" role="status">{{ error }}</p>
    </div>
    <div v-if="!items.length && !busy" class="local-system-footer">
      <button class="action" type="button" @click="load()">Retry</button>
      <button class="action" type="button" @click="activate({ openHidden: true })">Open Windows hidden icons</button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';

type Availability = 'available' | 'locationRequired' | 'wifiOff' | 'noAdapter' | 'unavailable';
interface Network { id: string; name: string; signal: number; connected: boolean; saved: boolean; secured: boolean; connectable: boolean }
interface WifiList { availability: Availability; networks: Network[] }
type WifiAction = { kind: 'scan' } | { kind: 'connect' | 'disconnect'; id: string };
const emit = defineEmits<{ windows: []; location: [] }>();
const messages: Record<Availability, string> = {
  available: 'No Wi-Fi networks found.',
  locationRequired: 'Windows requires location permission to show nearby Wi-Fi networks.',
  wifiOff: 'Wi-Fi is off. Turn it on in Windows Quick Settings.',
  noAdapter: 'Windows found no Wi-Fi adapter.',
  unavailable: 'Windows Wi-Fi is unavailable.',
};
const result = ref<WifiList>();
const busy = ref(false);
const error = ref('');
const activity = ref('');
let timer: number | undefined;
let closed = false;

async function read(action?: WifiAction) {
  const next = await invoke<WifiList>('dock_wifi', { action });
  if (!closed) result.value = next;
  return next;
}

function finish() {
  activity.value = '';
  busy.value = false;
}

async function checkConnection(action: WifiAction, attempts: number) {
  if (closed) return;
  try {
    const next = await read();
    if (closed) return;
    if (action.kind === 'scan' || next.availability !== 'available') {
      finish();
      return;
    }
    const connected = next.networks.some(network => network.id === action.id && network.connected);
    if (connected === (action.kind === 'connect')) {
      finish();
      return;
    }
    if (attempts > 1) {
      timer = window.setTimeout(() => { void checkConnection(action, attempts - 1); }, 2000);
      return;
    }
    error.value = 'Windows hasn’t confirmed the connection change.';
  } catch (cause) {
    if (!closed) error.value = String(cause);
  }
  finish();
}

async function update(action?: WifiAction) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  activity.value = action?.kind === 'scan' ? 'Scanning for networks…'
    : action?.kind === 'connect' ? 'Connecting…' : action?.kind === 'disconnect' ? 'Disconnecting…' : 'Reading Wi-Fi…';
  try {
    const next = await read(action);
    if (closed) return;
    if (action && next.availability === 'available') {
      timer = window.setTimeout(() => { void checkConnection(action, 5); }, action.kind === 'scan' ? 3500 : 1400);
      return;
    }
  } catch (cause) {
    if (!closed) error.value = String(cause);
  }
  finish();
}

function select(network: Network) {
  if (!network.connected && (!network.connectable || network.secured && !network.saved)) emit('windows');
  else void update({ kind: network.connected ? 'disconnect' : 'connect', id: network.id });
}

onMounted(() => { void update(); });
onBeforeUnmount(() => { closed = true; window.clearTimeout(timer); });
</script>

<template>
  <div class="local-system-body">
    <div v-if="result?.networks.length" class="local-system-list" aria-label="Available Wi-Fi networks">
      <div v-for="network in result.networks" :key="network.id" class="local-system-row" :data-connected="network.connected || undefined">
        <svg class="wifi-level" viewBox="0 0 24 24" fill="none" stroke="currentColor"
          stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
          <path :opacity="network.signal > 66 ? 1 : .25" d="M3 9a14 14 0 0 1 18 0"/>
          <path :opacity="network.signal > 33 ? 1 : .25" d="M6 12a9 9 0 0 1 12 0"/>
          <path d="M9 15a4.5 4.5 0 0 1 6 0m-3 3h.01"/>
        </svg>
        <span class="local-system-row-text" dir="auto">
          <strong class="truncate" :title="network.name">{{ network.name }}</strong>
          <small>{{ network.connected ? 'Connected' : network.saved ? 'Saved' : network.secured ? 'Secured' : 'Open network' }} · {{ network.signal }}%</small>
        </span>
        <button type="button" class="action local-system-row-action" :disabled="busy" @click="select(network)"
          :aria-label="`${network.connected ? 'Disconnect from' : 'Connect to'} ${network.name}`">
          {{ network.connected ? 'Disconnect' : 'Connect' }}
        </button>
      </div>
    </div>
    <p v-else-if="result" class="local-system-note" role="status">{{ messages[result.availability] }}</p>
    <p v-if="activity || error" class="local-system-note" role="status">{{ error || activity }}</p>
    <footer class="local-system-footer">
      <button v-if="result?.availability === 'locationRequired'" class="action" type="button" @click="emit('location')">Location settings</button>
      <button v-else class="action" type="button" :disabled="busy || result?.availability === 'noAdapter'" @click="update({ kind: 'scan' })">Scan</button>
      <button class="action" type="button" @click="emit('windows')">Windows Quick Settings</button>
    </footer>
  </div>
</template>

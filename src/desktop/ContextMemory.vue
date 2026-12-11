<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import { memoryDate, type MemoryState } from './memory';

const data = ref<MemoryState>();
const text = ref(''), id = ref<number | null>(null), busy = ref(false), error = ref(''), confirmClear = ref(false);
let stop: UnlistenFn | undefined, disposed = false;
function clear() { id.value = null; text.value = ''; }
async function run(task: () => Promise<MemoryState>) {
  if (busy.value) return;
  busy.value = true; error.value = '';
  try { data.value = await task(); } catch (cause) { error.value = String(cause); } finally { busy.value = false; }
}
const enable = (enabled: boolean) => run(() => invoke('memory_enable', { enabled }));
const save = () => run(async () => { const next = await invoke<MemoryState>('memory_save', { id: id.value, text: text.value }); clear(); return next; });
const remove = (target: number | null) => run(async () => { const next = await invoke<MemoryState>('memory_delete', { id: target }); if (target === null || target === id.value) clear(); confirmClear.value = false; return next; });
onMounted(async () => {
  if (!isTauri()) return;
  await run(() => invoke('memory_state'));
  const off = await listen('memory-changed', () => void invoke<MemoryState>('memory_state').then(next => { data.value = next; }).catch(() => {}));
  if (disposed) off(); else stop = off;
});
onBeforeUnmount(() => { disposed = true; stop?.(); });
</script>

<template>
  <SettingsGroup title="Buzu's memory" icon="privacy">
    <p class="group-intro">Things you ask Buzu to remember: say “Buzu, remember that I prefer short answers”, or use <strong>Remember this</strong> under your message in a chat. He gives the few that relate to your message to local models only (never cloud models), and a reply that used them says so. Kept encrypted for your Windows account on this PC. “Forget that …” or Delete removes one.</p>
    <p v-if="data?.problem" class="dashboard-alert" role="alert">{{data.problem}}</p>
    <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
    <label class="context-check"><input type="checkbox" :checked="data?.enabled" :disabled="busy||!data"
      @change="enable(($event.target as HTMLInputElement).checked)"> Let Buzu remember things I ask him to</label>
    <template v-if="data?.enabled">
      <form class="context-form" @submit.prevent="save">
        <label>{{id===null?'New memory':'Edit memory'}}<input v-model="text" dir="auto" required maxlength="200" :disabled="busy" placeholder="e.g. I prefer short answers"></label>
        <div class="button-row"><button class="primary" :disabled="busy||!text.trim()">Save</button><button v-if="id!==null" type="button" @click="clear">Cancel</button></div>
      </form>
      <p class="inline-note">{{data.items.length}} of {{data.max}} memories.</p>
    </template>
    <p v-else-if="data?.items.length" class="inline-note">Memory is off: Buzu isn't using or adding to these {{data.items.length}} memories.</p>
    <ul v-if="data?.items.length" class="context-list">
      <li v-for="item in data.items" :key="item.id">
        <p dir="auto">{{item.text}}</p>
        <small class="inline-note">Saved {{memoryDate(item.created)}}<template v-if="item.used"> · used in {{item.used}} repl{{item.used===1?'y':'ies'}}</template></small>
        <div class="button-row"><button v-if="data.enabled" :disabled="busy" @click="id=item.id;text=item.text">Edit</button>
          <button :disabled="busy" @click="remove(item.id)">Delete</button>
        </div>
      </li>
    </ul>
    <div v-if="data?.items.length" class="button-row">
      <button v-if="!confirmClear" type="button" :disabled="busy" @click="confirmClear=true">Delete all memories</button>
      <template v-else><span class="inline-note">Delete all {{data.items.length}}? This can't be undone.</span>
        <button type="button" class="danger" :disabled="busy" @click="remove(null)">Delete all</button><button type="button" @click="confirmClear=false">Cancel</button></template>
    </div>
  </SettingsGroup>
</template>

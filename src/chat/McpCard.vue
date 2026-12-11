<script setup lang="ts">
// The confirmation card for an MCP tool set to Ask: what Buzu wants to run,
// from which server, with which arguments. Native code waits for the answer
// (2 minutes, then it gives up); Stop or turning MCP off also closes it.
import {onBeforeUnmount, onMounted, ref} from 'vue';
import {invoke, isTauri} from '@tauri-apps/api/core';
import {listen, type UnlistenFn} from '@tauri-apps/api/event';
import {type McpAsk, type McpConfirmEvent, isMcpAsk} from './mcp';

const ask = ref<McpAsk | null>(null), busy = ref(false), failure = ref('');
let stop: UnlistenFn | undefined, closed = false;
async function answer(choice: 'once' | 'always' | 'deny') {
  const current = ask.value;
  if (!current || busy.value) return;
  busy.value = true; failure.value = '';
  try { await invoke('mcp_answer', {id: current.id, answer: choice}); ask.value = null; }
  catch (error) { failure.value = String(error); ask.value = null; }
  finally { busy.value = false; }
}
onMounted(async () => {
  if (!isTauri()) return;
  const off = await listen<McpConfirmEvent>('mcp-confirm', e => {
    if (isMcpAsk(e.payload)) { ask.value = e.payload; failure.value = ''; }
    else if (ask.value?.id === e.payload.closed) ask.value = null;
  });
  if (closed) off(); else stop = off;
});
onBeforeUnmount(() => { closed = true; stop?.(); });
</script>

<template>
  <section v-if="ask" class="mcp-card" role="alertdialog" aria-labelledby="mcp-card-title" aria-describedby="mcp-card-detail">
    <h2 id="mcp-card-title">Use “{{ask.tool}}”?</h2>
    <p id="mcp-card-detail">From your MCP server <strong>{{ask.server}}</strong>.<template v-if="ask.description"> {{ask.description}}</template></p>
    <p v-if="ask.changed" class="mcp-card-warn">This tool changed since you last chose a permission for it.</p>
    <pre v-if="ask.arguments && ask.arguments !== '{}'" dir="ltr">{{ask.arguments}}</pre>
    <div class="mcp-card-actions">
      <button class="primary" type="button" :disabled="busy" @click="answer('once')">Allow once</button>
      <button type="button" :disabled="busy" @click="answer('always')">Always allow</button>
      <button type="button" :disabled="busy" @click="answer('deny')">Don't allow</button>
    </div>
  </section>
  <p v-else-if="failure" class="chat-kind-note" role="status">{{failure}}</p>
</template>

<style scoped>
.mcp-card { display: grid; gap: 6px; margin: 6px 0; padding: 10px 12px; border-radius: 14px; background: rgba(124, 92, 255, .16); border: 1px solid rgba(190, 170, 255, .4); font-size: 12px; }
.mcp-card h2 { margin: 0; font-size: 13px; font-weight: 650; }
.mcp-card p { margin: 0; }
.mcp-card-warn { color: #ffd27a; }
.mcp-card pre { margin: 0; max-height: 120px; overflow: auto; padding: 6px 8px; border-radius: 8px; background: rgba(0, 0, 0, .25); font-size: 11px; white-space: pre-wrap; word-break: break-word; }
.mcp-card-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.mcp-card-actions button { font: inherit; padding: 3px 10px; border-radius: 10px; }
</style>

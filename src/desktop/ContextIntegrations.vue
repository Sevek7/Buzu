<script setup lang="ts">
import { ref, watch } from 'vue';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { contextDate, updateContext, useContext, type ContextSettings, type Resource, type Source } from './contextClient';
import SettingsGroup from './SettingsGroup.vue';

const { data: state, error: loadError, refresh } = useContext<ContextSettings>('context_settings', () => true);
const available = isTauri();
const name = ref('');
const transport = ref<'http' | 'stdio'>('http');
const address = ref('');
const argumentsText = ref('');
const resources = ref<Resource[]>([]);
const uri = ref('');
const discovered = ref<Source>();
const busy = ref(false);
const error = ref('');
const disconnecting = ref(false);
let initialized = false;

watch(state, value => {
  if (initialized || !value) return;
  initialized = true;
  if (!value.source) return;
  const source = value.source;
  name.value = source.name;
  transport.value = source.connection.transport;
  if (source.connection.transport === 'http') address.value = source.connection.endpoint;
  else {
    address.value = source.connection.executable;
    argumentsText.value = source.connection.args.join('\n');
  }
});
watch([name, transport, address, argumentsText], () => {
  resources.value = [];
  uri.value = '';
  discovered.value = undefined;
});

async function run(action: () => Promise<void>) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try { await action(); await refresh(); }
  catch (cause) { error.value = String(cause); }
  finally { busy.value = false; }
}
function discover() {
  void run(async () => {
    discovered.value = undefined;
    resources.value = [];
    uri.value = '';
    const source = connectionDraft();
    resources.value = await invoke<Resource[]>('context_discover', { source });
    discovered.value = source;
  });
}
function connectionDraft(): Source {
  return {
    name: name.value.trim(), resource: null,
    connection: transport.value === 'http' ? { transport: 'http', endpoint: address.value.trim() }
      : { transport: 'stdio', executable: address.value.trim(), args: argumentsText.value.split(/\r?\n/).filter(Boolean) },
  };
}
function connectTools() {
  void run(() => updateContext({ action: 'source', source: connectionDraft() }));
}
function connect() {
  const source = discovered.value;
  const resource = resources.value.find(item => item.uri === uri.value);
  if (source && resource) void run(() => updateContext({ action: 'source', source: { ...source, resource } }));
}
function disconnect() {
  void run(async () => {
    await updateContext({ action: 'source', source: null });
    disconnecting.value = false;
  });
}
</script>

<template>
  <p v-if="!available" class="preview-banner">Open Buzu for Windows to configure context sources.</p>
  <p v-if="error||loadError" class="dashboard-alert" role="alert">{{error||loadError}}</p>
  <SettingsGroup title="Connected server" icon="integrations">
    <template v-if="state?.source">
      <div class="context-row"><strong dir="auto">{{state.source.name}}</strong><span class="availability-badge">{{state.source.resource?'Resource selected':'Tools only'}}</span></div>
      <p v-if="state.source.resource" dir="auto" class="group-intro">{{state.source.resource.name}}</p>
      <p v-else class="group-intro">Choose tools in Action Center. Heartbeat checks begin after you select a resource.</p>
      <p v-if="state.source.resource&&state.heartbeat.lastCheckAt" class="group-intro">Last check {{contextDate.format(state.heartbeat.lastCheckAt)}}. {{state.heartbeat.result}}</p>
      <div class="button-row">
        <button v-if="state.source.resource" class="primary" :disabled="busy||state.heartbeat.checking" @click="run(()=>invoke('context_check_now'))">{{state.heartbeat.checking?'Checking…':'Check now'}}</button>
        <button v-if="!disconnecting" :disabled="busy" @click="disconnecting=true">Disconnect</button>
        <template v-else><button :disabled="busy" @click="disconnect">Confirm disconnect</button><button @click="disconnecting=false">Cancel</button></template>
      </div>
    </template>
    <p v-else class="group-intro">Connect an MCP resource to let Buzu check it for updates. Reminders and chat are available on their own.</p>
  </SettingsGroup>
  <SettingsGroup title="Set up an MCP source" icon="integrations">
    <form class="context-form" @submit.prevent="discover">
      <label>Display name<input v-model="name" required maxlength="60" placeholder="e.g. My focus dashboard" :disabled="busy"></label>
      <label>Connection<select v-model="transport" :disabled="busy" @change="address=''"><option value="http">Streamable HTTP</option><option value="stdio">Local executable (stdio)</option></select></label>
      <label>{{transport==='http'?'MCP endpoint':'Path to the installed .exe'}}<input v-model="address" required maxlength="512" :disabled="busy" :placeholder="transport==='http'?'http://127.0.0.1:8080/mcp':'C:\\Tools\\mcp-server.exe'"></label>
      <label v-if="transport==='stdio'">Arguments, one per line<textarea v-model="argumentsText" rows="3" :disabled="busy"></textarea></label>
      <p v-if="transport==='stdio'" class="group-intro">Use an executable you trust. Discover starts it, and Heartbeat can start it again for each check you enable.</p>
      <div class="button-row">
        <button class="primary" :disabled="!state||busy">{{busy?'Working…':'Discover resources'}}</button>
        <button type="button" :disabled="!state||busy||!name.trim()||!address.trim()" @click="connectTools">{{state?.source?'Replace connection for tools only':'Connect for tools only'}}</button>
      </div>
    </form>
    <div v-if="discovered" class="context-form">
      <label v-if="resources.length">Resource to share<select v-model="uri" :disabled="busy"><option value="">Choose a resource</option>
        <option v-for="resource in resources" :key="resource.uri" :value="resource.uri">{{resource.name}} · {{resource.uri}}</option>
      </select></label>
      <p v-if="!resources.length" class="group-intro">The server did not list any readable resources.</p>
      <p v-else class="group-intro">Buzu reads this resource when you check for updates. Configure automatic checks in Notifications.</p>
      <button v-if="resources.length" :disabled="!uri||busy" @click="connect">{{state?.source?'Replace connected resource':'Connect resource'}}</button>
    </div>
    <p class="group-intro">Nectar can connect here once it exposes compatible MCP resources or tools.</p>
  </SettingsGroup>
</template>

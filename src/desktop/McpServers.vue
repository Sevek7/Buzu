<script setup lang="ts">
import {onBeforeUnmount, onMounted, ref} from 'vue';
import {invoke, isTauri} from '@tauri-apps/api/core';
import {listen, type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import {connectionFrom, describeConnection, effectivePolicy, policyLabels, type McpPolicy, type McpServer, type McpState} from '../chat/mcp';

const data = ref<McpState>();
const busy = ref(false), error = ref(''), notice = ref('');
const editing = ref<number | 'new' | null>(null);
const form = ref({name: '', kind: 'stdio' as 'http' | 'stdio', address: '', args: '', secret: '', changeSecret: false});
const open = ref<number | null>(null), removing = ref<number | null>(null);
const policies: McpPolicy[] = ['ask', 'allow', 'deny'];
let stop: UnlistenFn | undefined, disposed = false;

async function run(task: () => Promise<McpState>, done = '') {
  if (busy.value) return;
  busy.value = true; error.value = ''; notice.value = '';
  try { data.value = await task(); notice.value = done; } catch (cause) { error.value = String(cause); } finally { busy.value = false; }
}
function startAdd() { editing.value = 'new'; form.value = {name: '', kind: 'stdio', address: '', args: '', secret: '', changeSecret: true}; }
function startEdit(server: McpServer) {
  editing.value = server.id;
  const c = server.connection;
  form.value = {name: server.name, kind: c.transport, address: c.transport === 'http' ? c.endpoint : c.executable, args: c.transport === 'stdio' ? c.args.join('\n') : '', secret: '', changeSecret: false};
}
const save = () => run(async () => {
  const f = form.value, id = editing.value === 'new' ? null : editing.value;
  const next = await invoke<McpState>('mcp_save_server', {id, input: {name: f.name, connection: connectionFrom(f.kind, f.address, f.args), secret: f.changeSecret ? f.secret : null}});
  form.value.secret = '';
  editing.value = null;
  return next;
}, 'Saved. Press Find tools to see what this server offers.');
const setOn = (on: boolean) => run(() => invoke('mcp_set_on', {on}), on ? 'MCP is on.' : 'MCP is off. Nothing connects and any running tool was stopped.');
const configure = (id: number, switches: {enabled?: boolean; policy?: McpPolicy}) => run(() => invoke('mcp_configure_server', {id, switches}));
const toolPolicy = (id: number, tool: string, policy: McpPolicy | null) => run(() => invoke('mcp_tool_policy', {id, tool, policy}));
const discover = (id: number) => run(async () => { const next = await invoke<McpState>('mcp_discover', {id}); open.value = id; return next; }, 'Tool list updated.');
const remove = (id: number) => run(async () => { const next = await invoke<McpState>('mcp_remove_server', {id}); removing.value = null; return next; }, 'Server removed, with its saved secret.');
const clearLog = () => run(() => invoke('mcp_clear_log'));
const when = (at: number) => new Date(at).toLocaleString([], {month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit'});
onMounted(async () => {
  if (!isTauri()) return;
  await run(() => invoke('mcp_state'));
  const off = await listen('mcp-changed', () => void invoke<McpState>('mcp_state').then(next => { data.value = next; }).catch(() => {}));
  if (disposed) off(); else stop = off;
});
onBeforeUnmount(() => { disposed = true; stop?.(); });
</script>

<template>
  <SettingsGroup title="MCP servers" icon="integrations">
    <p class="group-intro">Connect MCP servers (a program on this PC, or an HTTPS address) and Buzu's <strong>local</strong> models can use their tools when you ask, for example a calendar or notes server. Cloud models never get them. Each server and tool can ask you first (a card in the chat), be allowed, or be blocked. Tokens and keys are kept in Windows Credential Manager.</p>
    <p v-if="data?.problem" class="dashboard-alert" role="alert">{{data.problem}}</p>
    <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
    <div class="button-row">
      <label class="context-check"><input type="checkbox" :checked="data?.on" :disabled="busy||!data" @change="setOn(($event.target as HTMLInputElement).checked)"> Let Buzu use MCP tools</label>
      <button v-if="data?.on" type="button" class="danger" :disabled="busy" title="Turns MCP off, stops a running tool and closes any open card" @click="setOn(false)">Stop everything now</button>
    </div>
    <ul v-if="data?.servers.length" class="context-list">
      <li v-for="server in data.servers" :key="server.id">
        <p><strong>{{server.name}}</strong> <small class="inline-note">{{server.connection.transport==='http'?'HTTP':'Program'}} · {{describeConnection(server.connection)}}<template v-if="server.hasSecret"> · secret saved</template></small></p>
        <div class="button-row">
          <label class="context-check"><input type="checkbox" :checked="server.enabled" :disabled="busy" @change="configure(server.id,{enabled:($event.target as HTMLInputElement).checked})"> On</label>
          <label>Tools <select :value="server.policy" :disabled="busy" @change="configure(server.id,{policy:($event.target as HTMLSelectElement).value as McpPolicy})"><option v-for="p in policies" :key="p" :value="p">{{policyLabels[p]}}</option></select></label>
          <button type="button" :disabled="busy" @click="discover(server.id)">{{server.discovered?'Refresh tools':'Find tools'}}</button>
          <button v-if="server.tools.length" type="button" :aria-expanded="open===server.id" @click="open=open===server.id?null:server.id">{{server.tools.length}} tool{{server.tools.length===1?'':'s'}}</button>
          <button type="button" :disabled="busy" @click="startEdit(server)">Edit</button>
          <button v-if="removing!==server.id" type="button" :disabled="busy" @click="removing=server.id">Remove</button>
          <template v-else><button type="button" class="danger" :disabled="busy" @click="remove(server.id)">Remove {{server.name}}</button><button type="button" @click="removing=null">Cancel</button></template>
        </div>
        <ul v-if="open===server.id" class="mcp-tools">
          <li v-for="tool in server.tools" :key="tool.name">
            <div><strong>{{tool.title}}</strong><small v-if="tool.changed" class="mcp-changed"> · changed, asks again</small><p class="inline-note">{{tool.description||tool.name}}</p></div>
            <select :value="tool.policy??''" :disabled="busy" :aria-label="`Permission for ${tool.title}`" @change="toolPolicy(server.id,tool.name,(($event.target as HTMLSelectElement).value||null) as McpPolicy|null)">
              <option value="">Like the server ({{policyLabels[server.policy]}})</option>
              <option v-for="p in policies" :key="p" :value="p">{{policyLabels[p]}}</option>
            </select>
            <span class="sr-only">Now: {{policyLabels[effectivePolicy(server,tool)]}}</span>
          </li>
        </ul>
      </li>
    </ul>
    <p v-else-if="data" class="inline-note">No servers yet.</p>
    <form v-if="editing!==null" class="context-form" @submit.prevent="save">
      <label>Name<input v-model="form.name" required maxlength="60" placeholder="e.g. My calendar"></label>
      <fieldset class="mcp-kind"><legend>Connects through</legend>
        <label><input v-model="form.kind" type="radio" value="stdio"> A program on this PC</label>
        <label><input v-model="form.kind" type="radio" value="http"> An address (HTTPS, or http://localhost)</label>
      </fieldset>
      <template v-if="form.kind==='stdio'">
        <label>Program (full path to the .exe)<input v-model="form.address" required dir="ltr" placeholder="C:\Program Files\nodejs\node.exe"></label>
        <label>Arguments (one per line)<textarea v-model="form.args" rows="3" dir="ltr" placeholder="C:\mcp\calendar\server.js"/></label>
      </template>
      <label v-else>Address<input v-model="form.address" required dir="ltr" placeholder="https://example.com/mcp"></label>
      <label v-if="editing!=='new'" class="context-check"><input v-model="form.changeSecret" type="checkbox"> Change the saved {{form.kind==='http'?'token':'variables'}} (leave empty to remove)</label>
      <label v-if="form.changeSecret">{{form.kind==='http'?'Access token (optional, sent as a Bearer token)':'Environment variables (optional, NAME=value per line, e.g. API keys)'}}
        <textarea v-if="form.kind==='stdio'" v-model="form.secret" rows="2" dir="ltr" autocomplete="off" spellcheck="false"/>
        <input v-else v-model="form.secret" type="password" dir="ltr" autocomplete="off">
      </label>
      <div class="button-row"><button class="primary" :disabled="busy||!form.name.trim()||!form.address.trim()">Save server</button><button type="button" @click="editing=null">Cancel</button></div>
    </form>
    <div v-else class="button-row"><button type="button" :disabled="busy||!data||data.servers.length>=8" @click="startAdd">Add a server</button></div>
    <p v-if="notice" class="inline-note" role="status">{{notice}}</p>
    <details v-if="data?.log.length" class="mcp-log">
      <summary>Activity · {{data.log.length}}</summary>
      <ul><li v-for="(entry,i) in data.log" :key="i"><small>{{when(entry.at)}} · {{entry.server}}<template v-if="entry.tool"> · {{entry.tool}}</template></small><div>{{entry.outcome}}</div></li></ul>
      <button type="button" :disabled="busy" @click="clearLog">Clear activity</button>
    </details>
  </SettingsGroup>
</template>

<style scoped>
.mcp-tools { list-style: none; margin: 8px 0 0; padding: 0; display: grid; gap: 6px; }
.mcp-tools li { display: flex; gap: 10px; justify-content: space-between; align-items: flex-start; padding: 6px 8px; border-radius: 8px; background: rgba(255,255,255,.04); }
.mcp-tools p { margin: 2px 0 0; }
.mcp-changed { color: #ffd27a; }
.mcp-kind { border: 0; padding: 0; margin: 0; display: grid; gap: 4px; }
.mcp-log { margin-top: 10px; font-size: 12px; }
.mcp-log ul { list-style: none; padding: 0; margin: 8px 0; }
.mcp-log li { padding: 5px 0; border-bottom: 1px solid rgba(255,255,255,.08); }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
</style>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { nativeChat, type Summary } from '../chat/chatClient';
import { controlRun } from './actionClient';
import { allowApp, deleteSession, getComputerState, pickApp, revokeApp, saveSession, setAdministratorPowerShell, setDesktopActions, setDirectAppLaunch, setRegisteredAppLaunch,
  type AdministratorRequest, type ComputerState, type PickedApp, type SessionInput, type WorkSession } from './computerClient';
import { contextDate } from './contextClient';
import SettingsGroup from './SettingsGroup.vue';

const emit = defineEmits<{ review: [id: number]; chat: [id: string] }>();
const native = isTauri();
const state = ref<ComputerState>();
const chats = ref<Summary[]>([]);
const busy = ref(false);
const error = ref('');
const picked = ref<PickedApp>();
const appName = ref('');
const aliases = ref('');
const sessionDraft = ref<SessionInput>();
const deletingApp = ref<number>();
const deletingSession = ref<number>();
const adminScript = ref('');
const keepWindow = ref(true);
const sortedSessions = computed(() => [...(state.value?.sessions ?? [])].sort((a,b)=>b.updatedAt-a.updatedAt));
const canEdit = computed(() => !!state.value && !state.value.error && !busy.value);
let disposed = false;
let version = 0;
const off: UnlistenFn[] = [];
function permitted(id: number) { return state.value?.programs.some(program=>program.app.id===id) ?? false; }
function hasChat(id: string | null) { return chats.value.some(chat=>chat.id===id); }
async function refresh() {
  const generation = ++version;
  try {
    const [computer, history] = await Promise.all([getComputerState(), nativeChat.call<Summary[]>('chat_list')]);
    if (!disposed && generation===version) { state.value=computer; chats.value=history; }
  } catch (cause) { if (!disposed && generation===version) error.value=String(cause); }
}
async function run(action: () => Promise<void>) {
  if (!canEdit.value) return;
  busy.value=true;
  error.value='';
  try { await action(); if(!disposed)await refresh(); }
  catch (cause) { if(!disposed)error.value=String(cause); }
  finally { busy.value=false; }
}
function chooseProgram() {
  void run(async () => {
    const item=await pickApp();
    if (disposed) return;
    picked.value=item??undefined;
    if (item) { appName.value=item.name; aliases.value=''; }
  });
}
function confirmProgram() {
  const token=picked.value?.token;
  if (!token) return;
  void run(async () => {
    await allowApp(token,appName.value,aliases.value.split(/[\n,،]+/).map(name=>name.trim()).filter(Boolean));
    picked.value=undefined;
  });
}
function editSession(session?: WorkSession) {
  deletingSession.value=undefined;
  sessionDraft.value={id:session?.id??null,name:session?.name??'',appIds:session?.apps.map(app=>app.id).filter(permitted)??[],
    chatId:session&&hasChat(session.chatId)?session.chatId:null};
}
function submitSession() {
  if (!sessionDraft.value) return;
  const draft=sessionDraft.value;
  void run(async()=>{await saveSession(draft);sessionDraft.value=undefined;});
}
function reviewApps(action: 'launch' | 'resumeSession', id: number) {
  void run(async()=>{
    const runId=await controlRun(action==='launch'?{action,appId:id}:{action,sessionId:id});
    if (!disposed && runId!==null) emit('review',runId);
  });
}
function changeAdministrator(event: Event) {
  const checkbox = event.target as HTMLInputElement;
  const enabled = checkbox.checked;
  checkbox.checked = state.value?.administratorPowerShell ?? false;
  void run(async () => {
    await setAdministratorPowerShell(enabled);
    if (!enabled) adminScript.value='';
  });
}
function reviewAdministrator(request: AdministratorRequest) {
  void run(async () => {
    const id=await controlRun({action:'administratorPowerShell',request});
    if (disposed||id===null) return;
    adminScript.value='';
    emit('review',id);
  });
}
function changeDirectAppLaunch(event: Event) {
  const checkbox = event.target as HTMLInputElement;
  const enabled = checkbox.checked;
  checkbox.checked = state.value?.directAppLaunch ?? false;
  void run(() => setDirectAppLaunch(enabled));
}
function changeRegisteredAppLaunch(event: Event) {
  const checkbox = event.target as HTMLInputElement;
  const enabled = checkbox.checked;
  checkbox.checked = state.value?.registeredAppLaunch ?? false;
  void run(() => setRegisteredAppLaunch(enabled));
}
function changeDesktopActions(event: Event) {
  const checkbox = event.target as HTMLInputElement;
  const enabled = checkbox.checked;
  checkbox.checked = state.value?.desktopActions ?? false;
  void run(() => setDesktopActions(enabled));
}
onMounted(async()=>{
  if (!native) return;
  for(const name of ['buzu-computer-changed','chat-history-changed']){
    try{const stop=await listen(name,refresh);if(disposed){stop();return;}off.push(stop);}
    catch(cause){if(!disposed)error.value=String(cause);}
  }
  await refresh();
});
onBeforeUnmount(()=>{disposed=true;while(off.length)off.pop()?.();});
</script>

<template>
  <p v-if="!native" class="preview-banner">Open Buzu for Windows to manage approved apps and work sessions.</p>
  <p v-if="error||state?.error" class="dashboard-alert" role="alert">{{error||state?.error}}</p>
  <SettingsGroup title="Windows app access" icon="computer-tools">
    <label class="context-check"><input type="checkbox" :checked="state?.registeredAppLaunch" :disabled="!canEdit"
      @change="changeRegisteredAppLaunch"> Open installed Windows apps</label>
    <p class="group-intro">Allow the chat model to ask Buzu to open an app in Start or Windows app registrations when you request it.</p>
  </SettingsGroup>
  <SettingsGroup title="Desktop actions" icon="computer-tools">
    <label class="context-check"><input type="checkbox" :checked="state?.desktopActions" :disabled="!canEdit"
      @change="changeDesktopActions"> Allow desktop actions from local chat</label>
    <p class="group-intro">Use local chat to capture screenshots, control open windows and media, open folders, or display a temporary message.</p>
  </SettingsGroup>
  <SettingsGroup title="Administrator PowerShell" icon="computer-tools">
    <label class="context-check"><input type="checkbox" :checked="state?.administratorPowerShell" :disabled="!canEdit"
      @change="changeAdministrator"> Allow Buzu to request administrator PowerShell</label>
    <p class="group-intro">Review each console or command in Action Center. Windows handles elevation.</p>
    <template v-if="state?.administratorPowerShell">
      <div class="button-row">
        <button :disabled="!canEdit" @click="reviewAdministrator({mode:'console'})">Review opening an admin console</button>
      </div>
      <form class="context-form computer-approval" @submit.prevent="reviewAdministrator({mode:'command',script:adminScript,keepOpen:keepWindow})">
        <label>PowerShell command<textarea v-model="adminScript" rows="5" maxlength="4096" spellcheck="false" dir="ltr"
          :disabled="busy" placeholder="Get-Date"></textarea></label>
        <label class="context-check"><input v-model="keepWindow" type="checkbox" :disabled="busy"> Keep the console open to see output</label>
        <div class="button-row">
          <button class="primary" :disabled="!canEdit||!adminScript.trim()">Review command</button>
        </div>
      </form>
    </template>
  </SettingsGroup>
  <SettingsGroup title="Approved apps" icon="computer-tools">
    <p class="group-intro">Choose an installed Windows app. Then ask Buzu to open it by name, or add it to a recipe.</p>
    <label class="context-check"><input type="checkbox" :checked="state?.directAppLaunch" :disabled="!canEdit"
      @change="changeDirectAppLaunch"> Open approved apps directly from chat</label>
    <p class="group-intro">Allow the chat model to open these approved apps when you request them. Administrator commands and recipes still ask for approval.</p>
    <div class="button-row"><button class="primary" :disabled="!canEdit" @click="chooseProgram">{{busy&&!picked?'Working…':'Choose an application'}}</button></div>
    <form v-if="picked" class="context-form computer-approval" @submit.prevent="confirmProgram">
      <strong>Allow this application?</strong><code>{{picked.path}}</code>
      <label>Application name<input v-model="appName" required maxlength="80" dir="auto"></label>
      <label>Optional names<input v-model="aliases" maxlength="350" dir="auto" placeholder="Separate names with commas"></label>
      <div class="button-row"><button class="primary" :disabled="!canEdit||!appName.trim()">Allow app</button><button type="button" :disabled="busy" @click="picked=undefined">Cancel</button></div>
    </form>
    <ul v-if="state?.programs.length" class="context-list">
      <li v-for="program in state.programs" :key="program.app.id">
        <div class="context-row"><strong dir="auto">{{program.app.name}}</strong><code class="computer-path">{{program.app.path}}</code></div>
        <p v-if="program.aliases.length" class="group-intro" dir="auto">{{program.aliases.join(' · ')}}</p>
        <div class="button-row">
          <button :disabled="!canEdit" @click="reviewApps('launch',program.app.id)">Review launch</button>
          <template v-if="deletingApp===program.app.id">
            <button :disabled="!canEdit" @click="run(async()=>{await revokeApp(program.app.id);deletingApp=undefined;})">Confirm revoke</button>
            <button @click="deletingApp=undefined">Cancel</button>
          </template>
          <button v-else :disabled="!canEdit" @click="deletingApp=program.app.id">Revoke permission</button>
        </div>
      </li>
    </ul>
  </SettingsGroup>
  <SettingsGroup title="Resume a work session" icon="actions">
    <p class="group-intro">Save the apps you use for a project and link a chat. Choose which parts to restore when you return.</p>
    <div class="button-row"><button :disabled="!canEdit||!!sessionDraft||(!state?.programs.length&&!chats.length)" @click="editSession()">New work session</button></div>
    <form v-if="sessionDraft" class="context-form computer-approval" @submit.prevent="submitSession">
      <label>Session name<input v-model="sessionDraft.name" required maxlength="80" dir="auto" placeholder="e.g. Thesis writing"></label>
      <fieldset v-if="state?.programs.length" class="computer-apps">
        <legend>Applications</legend>
        <label v-for="program in state.programs" :key="program.app.id" class="context-check">
          <input v-model="sessionDraft.appIds" type="checkbox" :value="program.app.id"> <span dir="auto">{{program.app.name}}</span>
        </label>
      </fieldset>
      <label>Saved chat<select v-model="sessionDraft.chatId"><option :value="null">No chat</option>
        <option v-for="chat in chats" :key="chat.id" :value="chat.id">{{chat.title}}</option>
      </select></label>
      <div class="button-row">
        <button class="primary" :disabled="!canEdit||!sessionDraft.name.trim()||(!sessionDraft.appIds.length&&!sessionDraft.chatId)">Save session</button>
        <button type="button" :disabled="busy" @click="sessionDraft=undefined">Cancel</button>
      </div>
    </form>
    <ul v-if="sortedSessions.length" class="context-list">
      <li v-for="item in sortedSessions" :key="item.id">
        <div class="context-row"><strong dir="auto">{{item.name}}</strong><time>Saved {{contextDate.format(item.updatedAt)}}</time></div>
        <p v-if="item.apps.length" class="group-intro" dir="auto">{{item.apps.map(app=>app.name).join(' · ')}}</p>
        <p v-if="item.apps.some(app=>!permitted(app.id))" class="group-intro">An application was revoked. Edit this session to resume its apps.</p>
        <p v-if="item.chatId&&!hasChat(item.chatId)" class="group-intro">The linked chat has expired or was deleted.</p>
        <div class="button-row">
          <button v-if="item.apps.length" class="primary" :disabled="!canEdit||item.apps.some(app=>!permitted(app.id))" @click="reviewApps('resumeSession',item.id)">Review &amp; resume apps</button>
          <button v-if="item.chatId&&hasChat(item.chatId)" :disabled="busy" @click="emit('chat',item.chatId)">Open saved chat</button>
          <button :disabled="!canEdit" @click="editSession(item)">Edit</button>
          <template v-if="deletingSession===item.id">
            <button :disabled="!canEdit" @click="run(async()=>{await deleteSession(item.id);if(sessionDraft?.id===item.id)sessionDraft=undefined;deletingSession=undefined;})">Confirm delete</button>
            <button @click="deletingSession=undefined">Cancel</button>
          </template>
          <button v-else :disabled="!canEdit" @click="deletingSession=item.id">Delete session</button>
        </div>
      </li>
    </ul>
  </SettingsGroup>
</template>

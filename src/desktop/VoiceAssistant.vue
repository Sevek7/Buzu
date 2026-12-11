<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import PreferenceControl from './PreferenceControl.vue';
import BuzuVoice from './BuzuVoice.vue';
import {addDenied,splitDenied,sensitivityOptions,wakeSummary,type WakeConfig,type WakeSettings,type WakeStatus} from './voiceAssistant';
import {bytes} from '../speech/speechClient';

const props=defineProps<{privacy:boolean}>();
const emit=defineEmits<{speech:[]}>();
const native=isTauri();
const state=ref<WakeSettings|null>(null),status=ref<WakeStatus>(),error=ref(''),notice=ref(''),working=ref(false);
const denyEntry=ref('');
const received=ref(0),test=ref<''|'listening'|'heard'|'missed'>('');
let disposed=false;const stops:UnlistenFn[]=[];
const denyGroups=computed(()=>{const {apps,words}=splitDenied(state.value?.config.denyList??[]);return [{label:'Apps',items:apps},{label:'Title words',items:words}];});
const summary=computed(()=>wakeSummary(status.value,!!state.value?.model.installed));
async function load(){
 if(!native)return;
 try{const value=await invoke<WakeSettings>('wake_settings');if(disposed)return;state.value=value;status.value=value.status;received.value=value.downloadReceived;}
 catch(cause){if(!disposed)error.value=String(cause);}
}
async function save(patch:Partial<WakeConfig>,done=''){
 if(!state.value||working.value)return;
 working.value=true;error.value='';notice.value='';
 try{
  const latest=await invoke<WakeSettings>('wake_settings');
  const value=await invoke<WakeSettings>('wake_configure',{config:{...latest.config,...patch},revision:latest.revision});
  if(!disposed){state.value=value;status.value=value.status;notice.value=done;}
 }catch(cause){if(!disposed)error.value=String(cause);}
 finally{working.value=false;}
}
function block(){
 if(!state.value)return;
 const next=addDenied(state.value.config.denyList,denyEntry.value);
 if(next.length===state.value.config.denyList.length){error.value=denyEntry.value.trim()?'That is already blocked, or the list is full (40).':'';return;}
 void save({denyList:next},'Added to the block list.').then(()=>{if(!error.value)denyEntry.value='';});
}
function unblock(entry:string){if(state.value)void save({denyList:state.value.config.denyList.filter(item=>item!==entry)});}
async function retry(){
 error.value='';
 try{const value=await invoke<WakeSettings>('wake_retry');if(!disposed)state.value=value;}catch(cause){if(!disposed)error.value=String(cause);}
}
async function runTest(){
 error.value='';test.value='listening';
 try{await invoke('wake_test');}catch(cause){if(!disposed){test.value='';error.value=String(cause);}}
}
onMounted(async()=>{
 await load();
 if(!native)return;
 const results=await Promise.allSettled([
  listen<WakeStatus>('wake-state',e=>{status.value=e.payload;}),
  listen<{received:number}>('wake-download',e=>{received.value=e.payload.received;}),
  listen<{heard:boolean}>('wake-test',e=>{test.value=e.payload.heard?'heard':'missed';}),
  listen('wake-settings-changed',()=>{void load();}),
 ]);
 for(const result of results)if(result.status==='fulfilled'){if(disposed)result.value();else stops.push(result.value);}
});
onBeforeUnmount(()=>{disposed=true;while(stops.length)stops.pop()?.();});
</script>

<template>
 <SettingsGroup title="Hey Buzu" icon="assistant" description="Say “Buzu”, then ask for something. Buzu records your request until you stop talking, writes it down on this PC and answers in the island chat.">
  <p v-if="privacy" class="inline-note">Privacy Shield is on, so Buzu is not listening.</p>
  <template v-if="state">
   <p class="inline-note" role="status"><span class="wake-dot" :class="{on:status?.listening}" aria-hidden="true"/> {{summary}}</p>
   <PreferenceControl label="Listen for “Buzu”" help="Off by default. Say “Hey Buzu”: it works best. Plain “Buzu” also works, but is missed more often with some accents. While on, a small green microphone shows on the island whenever Buzu is listening." :value="state.config.wakeWord" :disabled="working" @change="save({wakeWord:$event===true},$event?'Buzu will listen for his name.':'Buzu stopped listening.')"/>
   <label class="assistant-field">Sensitivity
    <select :value="state.config.sensitivity" :disabled="working" @change="save({sensitivity:($event.target as HTMLSelectElement).value as WakeConfig['sensitivity']})">
     <option v-for="item in sensitivityOptions" :key="item.value" :value="item.value">{{item.label}} — {{item.help}}</option>
    </select>
   </label>
   <PreferenceControl label="Play a sound when Buzu hears his name" help="A short two-note chime the moment he hears “Buzu”, even in Quiet personality. Never while muted or at zero volume." :value="state.config.cueSound" :disabled="working" @change="save({cueSound:$event===true})"/>
   <div class="button-row">
    <button type="button" :disabled="!state.model.installed||test==='listening'||privacy" @click="runTest">{{test==='listening'?'Say “Hey Buzu”…':'Test the wake word'}}</button>
    <button type="button" class="text-button" @click="emit('speech')">Microphone and speech model…</button>
   </div>
   <p v-if="test==='heard'" class="inline-note" role="status">Buzu heard you. 🎉</p>
   <p v-else-if="test==='missed'" class="inline-note" role="status">Buzu didn’t hear his name in 15 seconds. Try “Hey Buzu” a little closer, or raise the sensitivity.</p>
  </template>
  <p v-if="error||state?.error" class="dashboard-alert" role="alert">{{error||state?.error}}</p>
  <p v-if="notice" class="inline-note" role="status">{{notice}}</p>
 </SettingsGroup>

 <BuzuVoice :privacy="privacy"/>

 <SettingsGroup v-if="state" title="Wake word model" icon="speech-models">
  <p class="group-intro">{{state.model.name}} · {{state.model.license}} · {{bytes(state.model.installedSize)}}, built into Buzu. It recognizes only the sound of “Buzu”; it does not write down anything else.</p>
  <p class="inline-note">Backup: {{state.fallback.name}} · {{state.fallback.license}}. Used only if Buzu’s own model can’t start.</p>
  <p v-if="state.fallback.installed&&!state.downloading" class="inline-note">The backup is kept on this PC and fetched again by itself if it ever goes missing.</p>
  <template v-else-if="state.prepareError">
   <p class="inline-note" role="status">The backup wake word model isn’t ready yet: {{state.prepareError}} Buzu will try again by himself.</p>
   <div class="button-row"><button type="button" @click="retry">Try again now</button></div>
  </template>
  <template v-else>
   <p class="inline-note" role="status">Getting the backup wake word model ready…</p>
   <progress v-if="received" :value="received" :max="state.fallback.downloadSize" aria-label="Backup wake word model preparation"/>
  </template>
  <div class="button-row"><a :href="state.model.source" target="_blank" rel="noreferrer">Model source</a><a :href="state.fallback.source" target="_blank" rel="noreferrer">Backup source</a></div>
  <details class="speech-credits"><summary>Third-party licenses</summary><pre>{{state.attribution}}
ONNX Runtime · MIT · Microsoft Corporation</pre></details>
 </SettingsGroup>

 <SettingsGroup v-if="state" title="What Buzu can see and do" icon="privacy" description="When you ask, Buzu takes one look at the app in front: the open folder, selected files, the item under the pointer and selected text. Nothing is watched in the background, and the look reaches local models only.">
  <div class="ability-list">
   <div class="ability-row">
    <span class="ability-label">Files</span>
    <div class="ability-copy"><p>Copy, move, rename, number, open and create folders for what you selected or point at.</p>
     <details class="ability-examples"><summary>Examples</summary><p>“make a copy of these files”, “move this to Documents”, “number these photos Holiday”, “new folder Invoices”, “open this”, “search the web for…”, “start a 10 minute timer”, “switch the taskbar to focus”.</p></details></div>
   </div>
   <div class="ability-row">
    <span class="ability-label">Tidy up &amp; summaries</span>
    <div class="ability-copy"><p>Sorts loose files into folders, finds duplicates and summarizes a selected PDF, Word, text or Markdown file with your local model.</p>
     <details class="ability-examples"><summary>Examples</summary><p>“organize my Downloads” (Images, Documents, Archives, Installers, Videos, Audio, Other), “find duplicate files in this folder”, “summarize this”.</p></details></div>
   </div>
   <div class="ability-row">
    <span class="ability-label">Control the PC</span>
    <div class="ability-copy"><p>Volume, mute, brightness on built-in screens and lock. Sleep always asks first.</p>
     <details class="ability-examples"><summary>Examples</summary><p>“volume 40”, “turn it down”, “mute”, “brightness 70”, “lock the PC”, “go to sleep”.</p></details></div>
   </div>
   <div class="ability-row is-safety">
    <span class="ability-label">Safety</span>
    <ul class="ability-facts">
     <li>File actions need a local model and <strong>Desktop actions</strong> on in Computer Tools.</li>
     <li>Renaming, moving, the Recycle Bin and anything over three items wait for your OK in the island; the last batch can be undone.</li>
     <li>Never deletes permanently: removals go to the Recycle Bin.</li>
     <li>Windows and program folders, drive roots and non-local drives are always off limits.</li>
    </ul>
   </div>
  </div>
  <h3 class="assistant-subtitle">Never look at</h3>
  <p class="group-intro">When one of these is in front, Buzu notes only that it was blocked.</p>
  <div class="deny-groups">
   <div v-for="group in denyGroups" :key="group.label" class="deny-group">
    <span class="deny-group-label">{{group.label}}</span>
    <ul class="assistant-deny" :aria-label="group.label">
     <li v-for="entry in group.items" :key="entry"><span>{{entry}}</span><button type="button" class="deny-remove" :disabled="working" :aria-label="`Remove ${entry}`" @click="unblock(entry)">×</button></li>
     <li v-if="!group.items.length" class="deny-empty">None</li>
    </ul>
   </div>
  </div>
  <form class="deny-add" @submit.prevent="block">
   <input v-model="denyEntry" class="assistant-deny-input" maxlength="64" placeholder="Add app.exe or a title word" aria-label="App or title word to block"/>
   <button type="submit" :disabled="working||!denyEntry.trim()">Block</button>
   <button type="button" class="quiet-link" :disabled="working" @click="save({denyList:[...state.defaultDenyList]},'Block list reset.')">Reset to defaults</button>
  </form>
 </SettingsGroup>

 <SettingsGroup title="Explain this" icon="assistant" description="Ask Buzu about anything on screen. He takes one still picture only when you ask, and a short gold frame shows what was taken.">
  <ul class="assistant-privacy">
   <li><strong>By voice:</strong> point at a window and say “Buzu, explain this” (or “what does this say?”). Ask to “explain this part” to draw the area instead. Voice requests use your local model, so it must be one that can see pictures; otherwise Buzu tells you so and nothing goes to the cloud.</li>
   <li><strong>From the island:</strong> press the scan icon beside Send in Chat (or <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>X</kbd>), then drag over the part you want explained on any monitor (<kbd>Esc</kbd> cancels). The island steps aside while you draw. Anything you typed first becomes the question. It goes to the model selected for chat; a cloud model receives the picture only if you already allowed that provider in AI Models.</li>
   <li>The picture is at most 1024 pixels wide, stays in memory for that one reply and is never saved to disk or chat history. Buzu won’t take it during Privacy Shield, and never of Buzu itself or of apps on your “Never look at” list when you point at them.</li>
  </ul>
 </SettingsGroup>

 <SettingsGroup title="How Buzu listens" icon="privacy">
  <ul class="assistant-privacy">
   <li>Everything happens on this PC. A tiny local model listens only for “Buzu”; audio is never saved and never leaves your computer while it listens.</li>
   <li>Listening pauses automatically during Privacy Shield, game mode and full-screen apps, when Windows is locked, while Buzu is hidden, paused or tucked away, while you record with the voice shortcut, while Buzu replies and while Buzu’s own voice plays.</li>
   <li>After “Buzu”, your request is recorded for at most 15 seconds and ends when you stop talking. Press <kbd>Esc</kbd> to cancel. The text goes to your selected chat model; cloud models receive it only if you connected one.</li>
  </ul>
 </SettingsGroup>
</template>

<style scoped>
.assistant-field{display:grid;gap:6px}
.wake-dot{display:inline-block;width:8px;height:8px;border-radius:50%;background:currentColor;opacity:.35;vertical-align:middle}
.wake-dot.on{background:#3fbf7f;opacity:1;box-shadow:0 0 0 3px rgb(63 191 127 / .25)}
.assistant-subtitle{margin:20px 0 0;font-size:14px}
.assistant-deny{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:6px}
.assistant-deny li{display:inline-flex;align-items:center;gap:1px;height:26px;padding:0 3px 0 10px;border:1px solid var(--line);border-radius:999px;background:var(--control);font-size:12px;color:var(--ink)}
.assistant-deny li.deny-empty{padding-inline-end:10px;color:var(--muted);border-style:dashed;background:transparent}
.deny-remove{display:grid;place-items:center;width:20px;height:20px;padding:0;border:0;border-radius:50%;background:transparent;color:var(--muted);font-size:14px;line-height:1;text-align:center}
.deny-remove:hover:not(:disabled){background:var(--hover);color:var(--ink)}
.deny-groups{display:grid;gap:12px;margin-top:10px}
.deny-group{display:grid;grid-template-columns:96px minmax(0,1fr);gap:12px;align-items:start}
.deny-group-label{padding-top:4px;font-size:11px;font-weight:650;letter-spacing:.04em;text-transform:uppercase;color:var(--muted)}
.deny-add{display:flex;align-items:center;gap:8px;margin-top:14px}
.assistant-deny-input{flex:1;min-width:0;max-width:320px}
.deny-add button[type=submit]{font-size:12px}
.quiet-link{margin-inline-start:auto;padding:6px 4px;border:0;background:transparent;color:var(--muted);font-size:12px;font-weight:450}
.quiet-link:hover:not(:disabled){background:transparent;color:var(--accent);text-decoration:underline}
.ability-list{display:grid;border:1px solid var(--line);border-radius:12px;overflow:hidden}
.ability-row{display:grid;grid-template-columns:150px minmax(0,1fr);gap:16px;padding:13px 16px}
.ability-row+.ability-row{border-top:1px solid var(--line)}
.ability-row.is-safety{background:var(--accent-surface)}
.ability-label{font-size:13px;font-weight:650;color:var(--ink)}
.ability-copy p{font-size:12.5px;line-height:1.55;color:var(--ink)}
.ability-examples{margin-top:4px}
.ability-examples summary{width:max-content;cursor:pointer;font-size:11.5px;color:var(--muted)}
.ability-examples summary:hover{color:var(--accent)}
.ability-examples p{margin-top:4px;color:var(--muted);font-size:12px}
.ability-facts{margin:0;padding-inline-start:16px;display:grid;gap:4px;font-size:12.5px;line-height:1.5;color:var(--ink)}
@media (max-width:640px){.ability-row,.deny-group{grid-template-columns:minmax(0,1fr);gap:4px}.deny-add{flex-wrap:wrap}}
.assistant-privacy{margin:0;padding-inline-start:20px;display:grid;gap:6px;line-height:1.5}
</style>

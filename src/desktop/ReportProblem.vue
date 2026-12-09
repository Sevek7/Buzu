<script setup lang="ts">
import {computed,ref} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import SettingsGroup from './SettingsGroup.vue';
import type {DesktopSnapshot} from './desktopState';
import {diagnosticReport} from './desktopPolicy';
import {reportFeatures,reportSummary} from './problemReport';

/** Settings → Diagnostics: one JSON file the user saves and sends themselves. */
const props=defineProps<{snapshot:DesktopSnapshot;native:boolean}>();
const busy=ref(false),error=ref(''),saved=ref(''),report=ref('');
const summary=computed(()=>report.value?reportSummary(report.value):[]);
const today=()=>{const d=new Date();return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')}`;};
async function optional<T>(name:string):Promise<T|undefined>{try{return await invoke<T>(name);}catch{return undefined;}}
async function prepare(){
 if(busy.value)return;busy.value=true;error.value='';saved.value='';report.value='';
 try{
  const [wake,notify,speech,raw]=await Promise.all([
   optional<{config:{wakeWord:boolean}}>('wake_settings'),
   optional<{config:{enabled:boolean}}>('notify_state'),
   optional<{config:{shortcutEnabled:boolean;dictationEnabled:boolean}}>('speech_settings'),
   optional<Record<string,unknown>>('desktop_diagnostics'),
  ]);
  const features=reportFeatures(props.snapshot,{wakeWord:wake?.config.wakeWord,notificationReactions:notify?.config.enabled,voiceShortcut:speech?.config.shortcutEnabled,dictation:speech?.config.dictationEnabled});
  const diagnostics=raw?diagnosticReport(raw):{unavailable:true};
  report.value=await invoke<string>('problem_report_preview',{features,diagnostics});
 }catch(cause){error.value=String(cause);}
 finally{busy.value=false;}
}
async function save(){
 if(busy.value||!report.value)return;busy.value=true;error.value='';
 try{const name=await invoke<string|null>('problem_report_save',{report:report.value,suggested:`Buzu problem report ${today()}`});if(name){saved.value=name;report.value='';}}
 catch(cause){error.value=String(cause);}
 finally{busy.value=false;}
}
async function reveal(){error.value='';try{await invoke('problem_report_reveal');}catch(cause){error.value=String(cause);}}
</script>

<template>
 <SettingsGroup title="Report a problem" icon="diagnostics">
  <p class="group-intro">Make one file you can attach to a bug report or send to whoever helps you. You see everything in it before you save it, and nothing is uploaded. It never includes chats, transcripts, notification contents, file names or paths, About You, API keys, window titles or app names.</p>
  <div class="button-row">
   <button class="primary" type="button" :disabled="busy||!native" @click="prepare">{{busy&&!report?'Preparing…':'Report a problem…'}}</button>
   <button v-if="saved" type="button" @click="reveal">Open folder</button>
  </div>
  <p v-if="!native" class="inline-note">Available in the Windows app.</p>
  <p v-if="saved" role="status" class="inline-note">Saved “{{saved}}”. Attach it to your message; Buzu doesn’t send it anywhere.</p>
  <p v-if="error" role="alert" class="inline-note warning">{{error}}</p>
  <div v-if="report" class="import-preview">
   <h3>What the report contains</h3>
   <ul><li v-for="item in summary" :key="item.label"><span>{{item.label}}</span><code>{{item.detail}}</code></li></ul>
   <details class="report-text"><summary>Show the whole file</summary><pre dir="ltr">{{report}}</pre></details>
   <div class="button-row"><button class="primary" type="button" :disabled="busy" @click="save">{{busy?'Saving…':'Save report…'}}</button><button type="button" :disabled="busy" @click="report=''">Cancel</button></div>
  </div>
 </SettingsGroup>
</template>

<style scoped>
.report-text{margin:10px 0;font-size:12px}
.report-text pre{max-height:280px;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;font-size:11px;padding:10px;border:1px solid var(--line);border-radius:8px}
</style>

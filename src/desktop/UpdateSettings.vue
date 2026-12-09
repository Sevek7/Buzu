<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import PreferenceControl from './PreferenceControl.vue';
import {lastChecked,newer,progressText,type UpdateStatus} from './updateState';

defineProps<{enabled:boolean}>();
const emit=defineEmits<{edit:[path:string,value:unknown]}>();
const native=isTauri();
const status=ref<UpdateStatus|null>(null),error=ref(''),confirming=ref(false),now=ref(Date.now());
let stop:UnlistenFn|undefined,disposed=false;
const offered=computed(()=>status.value&&newer(status.value)?status.value.available:null);
async function run(name:'updates_status'|'updates_check'){
 error.value='';
 try{status.value=await invoke<UpdateStatus>(name);now.value=Date.now();}catch(cause){error.value=String(cause);}
}
async function install(){
 error.value='';confirming.value=false;
 // On success Buzu closes, the installer runs and starts the new version.
 try{await invoke('updates_install');}catch(cause){error.value=String(cause);}
}
async function call(name:'updates_cancel'|'updates_open_release'){
 error.value='';
 try{await invoke(name);}catch(cause){error.value=String(cause);}
}
onMounted(async()=>{
 if(!native)return;
 await run('updates_status');
 const unlisten=await listen<UpdateStatus>('buzu-update-state',event=>{status.value=event.payload;now.value=Date.now();});
 if(disposed)unlisten();else stop=unlisten;
});
onBeforeUnmount(()=>{disposed=true;stop?.();});

</script>

<template>
 <SettingsGroup title="Buzu for Windows" icon="updates">
  <p class="group-intro">Version {{status?.currentVersion??'…'}} · Windows preview. Buzu looks for new versions on its GitHub Releases page. A download installs only if it matches the checksum published with that release.</p>
  <PreferenceControl label="Check for updates automatically" help="About a minute after Buzu starts, then at most once a day. Never during Privacy Shield or game mode. Nothing downloads or installs until you choose to." :value="enabled" @change="emit('edit','companion.autoUpdate',$event)"/>
  <div class="button-row">
   <button class="primary" type="button" :disabled="!native||!status||status.checking||status.installing" @click="run('updates_check')">{{status?.checking?'Checking…':'Check now'}}</button>
   <button type="button" :disabled="!native" @click="call('updates_open_release')">Open releases page</button>
  </div>
  <p v-if="status" class="inline-note" role="status">{{lastChecked(status.lastCheckMs,now)}}<template v-if="status.result"> · {{status.result}}</template></p>
  <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
 </SettingsGroup>
 <SettingsGroup v-if="offered" :title="`Buzu ${offered.version} is available`" icon="updates">
  <p v-if="offered.notes" class="group-intro update-notes" dir="auto">{{offered.notes}}</p>
  <template v-if="status?.installing">
   <progress :value="status.downloaded" :max="status.total??undefined" aria-label="Update download"/>
   <p class="inline-note" role="status">{{progressText(status)}} Buzu will close, update and reopen.</p>
   <div class="button-row"><button type="button" :disabled="status.verifying" @click="call('updates_cancel')">Cancel download</button></div>
  </template>
  <div v-else class="button-row">
   <template v-if="!offered.installable"><p class="inline-note">This release has no verified Windows installer yet. You can download it from the release page.</p><button class="primary" type="button" @click="call('updates_open_release')">Open release page</button></template>
   <template v-else-if="!confirming"><button class="primary" type="button" @click="confirming=true">Download and install</button><button type="button" @click="call('updates_open_release')">Open release page</button></template>
   <template v-else><p class="inline-note">Buzu will download {{offered.version}}, check it against the release's checksum, restore the Windows taskbar, close, install and reopen.</p><button class="primary" type="button" @click="install">Install now</button><button type="button" @click="confirming=false">Not now</button></template>
  </div>
 </SettingsGroup>
</template>

<style scoped>
.update-notes{white-space:pre-line}
progress{width:100%}
</style>

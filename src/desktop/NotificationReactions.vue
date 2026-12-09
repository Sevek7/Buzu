<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import PreferenceControl from './PreferenceControl.vue';
import {appChoices,toggleApp,type NotifyConfig,type NotifyState} from './notificationReactions';

const native=isTauri();
const state=ref<NotifyState|null>(null),busy=ref(false),error=ref('');
const choices=computed(()=>state.value?appChoices(state.value.config,state.value.recent):[]);
let stop:UnlistenFn|undefined,disposed=false;
async function run(task:()=>Promise<NotifyState>){
 if(busy.value)return;busy.value=true;error.value='';
 try{state.value=await task();}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
const save=(config:NotifyConfig)=>run(()=>invoke<NotifyState>('notify_configure',{config}));
const requestAccess=()=>run(()=>invoke<NotifyState>('notify_request_access'));
function openWindowsSettings(){void invoke('notify_open_settings').catch(cause=>{error.value=String(cause);});}
onMounted(async()=>{
 if(!native)return;
 await run(()=>invoke<NotifyState>('notify_state'));
 const unlisten=await listen<NotifyState>('notify-state',e=>{state.value=e.payload;});
 if(disposed)unlisten();else stop=unlisten;
});
onBeforeUnmount(()=>{disposed=true;stop?.();});
</script>

<template>
 <SettingsGroup title="React to notifications" icon="notifications">
  <p class="group-intro">When a Windows notification arrives from an app you choose, Buzu looks up and shows who it's from in a bubble. Off by default. Never during Do Not Disturb, presentations, games or full-screen apps, and Privacy Shield pauses reactions (Buzu never reads the text then). Nothing is saved.</p>
  <p v-if="state?.error" class="dashboard-alert" role="alert">{{state.error}}</p>
  <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
  <template v-if="state">
   <template v-if="state.access!=='allowed'">
    <p class="inline-note">{{state.access==='unavailable'?'This version of Windows doesn’t let Buzu read notifications.':state.access==='denied'?'Windows is blocking notification access for apps.':'Buzu needs your permission to read notifications.'}}</p>
    <div v-if="state.access!=='unavailable'" class="button-row"><button class="primary" type="button" :disabled="busy" @click="requestAccess">Allow notification access</button><button type="button" @click="openWindowsSettings">Open Windows settings</button></div>
   </template>
   <PreferenceControl label="React to notifications" :help="state.listening?'Watching for new notifications.':state.config.enabled?'Starting…':'Off.'" :value="state.config.enabled" :disabled="busy||state.access!=='allowed'" @change="save({...state.config,enabled:$event===true})"/>
   <PreferenceControl label="Show the sender and first line" help="Turn off to show only the app's name." :value="state.config.showText" :disabled="busy" @change="save({...state.config,showText:$event===true})"/>
   <PreferenceControl label="Every app" help="Otherwise only the apps ticked below." :value="state.config.allApps" :disabled="busy" @change="save({...state.config,allApps:$event===true})"/>
   <fieldset v-if="!state.config.allApps" class="context-form" :disabled="busy">
    <legend>Apps Buzu reacts to</legend>
    <p v-if="!choices.length" class="inline-note">Turn this on and get a notification: apps that send one appear here to choose.</p>
    <label v-for="app in choices" :key="app.id" class="context-check"><input type="checkbox" :checked="app.chosen" @change="save(toggleApp(state.config,{id:app.id,name:app.name},($event.target as HTMLInputElement).checked))"> <span dir="auto">{{app.name||app.id}}</span></label>
   </fieldset>
  </template>
 </SettingsGroup>
</template>

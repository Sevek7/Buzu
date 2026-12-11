<script setup lang="ts">
import {onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import PreferenceControl from './PreferenceControl.vue';
import {clipboardDays,clipboardLimits,type ClipboardConfig,type ClipboardState} from './clipboard';

const native=isTauri();
const state=ref<ClipboardState|null>(null),busy=ref(false),error=ref(''),confirmOff=ref(false),confirmClear=ref(false);
const limits=clipboardLimits.map(id=>({id,label:`${id} items`}));
const days=clipboardDays.map(id=>({id,label:id===1?'1 day':`${id} days`}));
let stop:UnlistenFn|undefined,disposed=false;
async function run(task:()=>Promise<ClipboardState>){
 if(busy.value)return;busy.value=true;error.value='';
 try{state.value=await task();}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
const save=(patch:Partial<ClipboardConfig>)=>state.value&&run(()=>invoke<ClipboardState>('clipboard_configure',{config:{...state.value!.config,...patch}}));
function setEnabled(on:boolean){
 // Turning it off deletes the saved history, so ask first when there is some.
 if(!on&&state.value?.items.length&&!confirmOff.value){confirmOff.value=true;return;}
 confirmOff.value=false;void save({enabled:on});
}
const clear=()=>{confirmClear.value=false;return run(()=>invoke<ClipboardState>('clipboard_clear'));};
onMounted(async()=>{
 if(!native)return;
 await run(()=>invoke<ClipboardState>('clipboard_state'));
 const unlisten=await listen('clipboard-changed',()=>{if(!disposed)void invoke<ClipboardState>('clipboard_state').then(s=>{state.value=s;}).catch(()=>{});});
 if(disposed)unlisten();else stop=unlisten;
});
onBeforeUnmount(()=>{disposed=true;stop?.();});
</script>

<template>
 <SettingsGroup title="Clipboard history" icon="privacy">
  <p class="group-intro">Buzu remembers what you copy (text, pictures and files) so you can paste it again from the island’s Clips tab, the taskbar button, the shortcut or by voice: “show my clipboard”, “paste the second one”. It stays on this PC, encrypted for your Windows account, and is never sent anywhere. Nothing is recorded under Privacy Shield, from password managers and other apps on your “Never look at” list, or when an app marks a copy as private.</p>
  <p v-if="state?.error" class="dashboard-alert" role="alert">{{state.error}}</p>
  <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
  <template v-if="state">
   <PreferenceControl label="Keep clipboard history" :help="state.config.enabled?(state.listening?`Recording. ${state.items.length} saved.`:'Starting…'):'Off. Nothing is recorded.'" :value="state.config.enabled" :disabled="busy" @change="setEnabled($event===true)"/>
   <div v-if="confirmOff" class="inline-note warning" role="alert">Turning it off deletes the {{state.items.length}} saved {{state.items.length===1?'item':'items'}}. <div class="button-row"><button type="button" class="danger" @click="setEnabled(false)">Turn off and delete</button><button type="button" @click="confirmOff=false">Keep it on</button></div></div>
   <template v-if="state.config.enabled">
    <PreferenceControl label="Pause recording" help="Keeps what’s saved but records nothing new until you resume." :value="state.config.paused" :disabled="busy" @change="save({paused:$event===true})"/>
    <PreferenceControl label="How many to keep" help="The oldest copies make room for new ones." kind="select" :value="state.config.limit" :options="limits" :disabled="busy" @change="save({limit:Number($event)})"/>
    <PreferenceControl label="Keep each copy for" help="Older copies are deleted." kind="select" :value="state.config.days" :options="days" :disabled="busy" @change="save({days:Number($event)})"/>
    <PreferenceControl label="Shortcut" help="Opens the history over the app you’re in; a click pastes straight into it." :value="state.config.shortcutEnabled" :disabled="busy" @change="save({shortcutEnabled:$event===true})"/>
    <PreferenceControl v-if="state.config.shortcutEnabled" label="Keys" kind="select" :value="state.config.shortcut" :options="state.shortcuts.map(id=>({id,label:id.replace(/\+/g,' + ')}))" :disabled="busy" @change="save({shortcut:String($event)})"/>
    <div class="button-row">
     <button v-if="!confirmClear" type="button" :disabled="busy||!state.items.length" @click="confirmClear=true">Clear history</button>
     <template v-else><button type="button" class="danger" @click="clear">Delete {{state.items.length}} {{state.items.length===1?'item':'items'}}</button><button type="button" @click="confirmClear=false">Cancel</button></template>
    </div>
   </template>
  </template>
 </SettingsGroup>
</template>

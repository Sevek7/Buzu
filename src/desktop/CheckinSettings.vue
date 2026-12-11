<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import {checkinOutcome,defaultCheckin,fromTime,toTime,type CheckinSettings,type CheckinState} from './checkin';

const native=isTauri();
const state=ref<CheckinState>(),form=ref<CheckinSettings>({...defaultCheckin});
const busy=ref(false),error=ref(''),notice=ref('');
const quietFrom=computed({get:()=>toTime(form.value.quietStart),set:v=>{form.value.quietStart=fromTime(v);}});
const quietTo=computed({get:()=>toTime(form.value.quietEnd),set:v=>{form.value.quietEnd=fromTime(v);}});
let stop:UnlistenFn|undefined,disposed=false;
async function run(task:()=>Promise<void>){
 if(busy.value)return;busy.value=true;error.value='';notice.value='';
 try{await task();}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
function accept(next:CheckinState,resetForm=false){state.value=next;if(resetForm)form.value={...next.settings};}
const save=()=>run(async()=>{accept(await invoke<CheckinState>('checkin_configure',{settings:form.value}),true);notice.value=form.value.enabled?'Check-ins saved.':'Check-ins are off.';});
const checkNow=()=>run(async()=>{accept(await invoke<CheckinState>('checkin_now'));});
const clearLog=()=>run(async()=>{accept(await invoke<CheckinState>('checkin_clear_log'));});
const when=(at:number)=>new Date(at).toLocaleString([], {weekday:'short',hour:'numeric',minute:'2-digit'});
onMounted(async()=>{
 if(!native)return;
 try{accept(await invoke<CheckinState>('checkin_state'),true);}catch(cause){error.value=String(cause);}
 const unlisten=await listen('checkin-changed',async()=>{try{accept(await invoke<CheckinState>('checkin_state'));}catch{/* closed */}});
 if(disposed)unlisten();else stop=unlisten;
});
onBeforeUnmount(()=>{disposed=true;stop?.();});
</script>

<template>
 <SettingsGroup title="Check-ins" icon="behavior">
  <p class="group-intro">Every so often Buzu looks for a real reason to speak up, and stays quiet otherwise: a long stretch at the computer without a break, reminders you haven't looked at, a paused focus timer, or a low battery. Never during quiet hours, Do not disturb, presentations, games or full-screen apps, and never more than your daily limit. Nothing leaves this PC.</p>
  <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
  <form class="context-form" @submit.prevent="save">
   <label class="context-check"><input v-model="form.enabled" type="checkbox" :disabled="busy"> Let Buzu check in</label>
   <template v-if="form.enabled">
    <label>Look every<input v-model.number="form.intervalMinutes" type="number" min="15" max="120" :disabled="busy"> minutes</label>
    <label>Quiet hours from<input v-model="quietFrom" type="time" :disabled="busy"> to<input v-model="quietTo" type="time" :disabled="busy"></label>
    <label>At most<input v-model.number="form.maxPerDay" type="number" min="1" max="12" :disabled="busy"> check-ins a day</label>
    <label class="context-check"><input v-model="form.sitting" type="checkbox" :disabled="busy"> Suggest a break after</label>
    <label v-if="form.sitting"><input v-model.number="form.sittingMinutes" type="number" min="45" max="240" :disabled="busy"> minutes without one</label>
    <label class="context-check"><input v-model="form.reminders" type="checkbox" :disabled="busy"> Mention reminders I haven't looked at</label>
    <label class="context-check"><input v-model="form.focus" type="checkbox" :disabled="busy"> Mention a focus timer left paused</label>
    <label class="context-check"><input v-model="form.battery" type="checkbox" :disabled="busy"> Warn when the battery is low (20% and 10%)</label>
    <label class="context-check"><input v-model="form.localWording" type="checkbox" :disabled="busy"> Let the local model word it in Buzu's voice (only when it's already running)</label>
   </template>
   <div class="button-row">
    <button class="primary" :disabled="busy">Save</button>
    <button v-if="state?.settings.enabled" type="button" :disabled="busy" @click="checkNow">Check now</button>
   </div>
  </form>
  <p v-if="notice" class="inline-note" role="status">{{notice}}</p>
  <p v-if="state?.settings.enabled" class="inline-note">At the computer for {{state.activeMinutes}} min without a break<template v-if="state.nextCheck"> · next look {{when(state.nextCheck)}}</template>.</p>
  <details v-if="state?.log.length" class="context-log">
   <summary>Why Buzu spoke up (or didn't) · {{state.log.length}}</summary>
   <ul>
    <li v-for="(entry,i) in state.log" :key="i"><small>{{when(entry.at)}} · {{checkinOutcome(entry.outcome)}}</small><div dir="auto">{{entry.text}}</div></li>
   </ul>
   <button type="button" :disabled="busy" @click="clearLog">Clear log</button>
  </details>
 </SettingsGroup>
</template>

<style scoped>
.context-log{margin-top:10px;font-size:12px}
.context-log summary{cursor:pointer;color:var(--panel-link,#c9aedf)}
.context-log ul{list-style:none;padding:0;margin:8px 0}
.context-log li{padding:6px 0;border-bottom:1px solid var(--panel-line,#3a2d46)}
.context-log small{color:var(--panel-muted,#b2a4bd)}
</style>

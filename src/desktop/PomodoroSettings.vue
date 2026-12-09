<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import {defaultPomodoro,idlePomodoro,phaseLabel,pomodoroProblem,type PomodoroAction,type PomodoroSettings,type PomodoroView} from './pomodoro';

const native=isTauri();
const view=ref<PomodoroView>(idlePomodoro()),form=ref<PomodoroSettings>({...defaultPomodoro});
const busy=ref(false),error=ref(''),notice=ref('');
const problem=computed(()=>pomodoroProblem(form.value));
let stop:UnlistenFn|undefined,disposed=false;
function accept(next:PomodoroView,resetForm=false){view.value=next;if(resetForm)form.value={...next.settings};}
async function run(task:()=>Promise<void>){
 if(busy.value)return;busy.value=true;error.value='';notice.value='';
 try{await task();}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
const save=()=>run(async()=>{accept(await invoke<PomodoroView>('pomodoro_settings',{settings:form.value}),true);notice.value='Focus timer saved.';});
const act=(action:PomodoroAction)=>run(async()=>{accept(await invoke<PomodoroView>('pomodoro_control',{action}));});
onMounted(async()=>{
 if(!native)return;
 try{accept(await invoke<PomodoroView>('pomodoro_state'),true);}catch(cause){error.value=String(cause);}
 const unlisten=await listen<PomodoroView>('pomodoro-state',e=>{view.value=e.payload;});
 if(disposed)unlisten();else stop=unlisten;
});
onBeforeUnmount(()=>{disposed=true;stop?.();});
</script>

<template>
 <SettingsGroup title="Focus timer (Pomodoro)" icon="notifications">
  <p class="group-intro">Work in focused blocks with short breaks, and a longer break after a few sessions. Buzu gives a gentle nudge when it's time to switch. The clock holds during Privacy Shield and while Buzu is paused; in a game or full-screen app the nudge waits until you're back. You can also say “Buzu, start a focus session”.</p>
  <p v-if="view.error" class="dashboard-alert" role="alert">{{view.error}}</p>
  <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
  <p class="inline-note" role="status">
   <template v-if="view.phase==='idle'">Not running.</template>
   <template v-else>{{phaseLabel(view.phase)}}{{view.paused?' · paused':view.held?' · on hold':''}} · {{view.completed}} session{{view.completed===1?'':'s'}} done<template v-if="view.endsAt"> · until {{new Date(view.endsAt).toLocaleTimeString([], {hour:'numeric',minute:'2-digit'})}}</template>.</template>
  </p>
  <div class="button-row">
   <button v-if="view.phase==='idle'||view.phase==='ready'" class="primary" type="button" :disabled="busy" @click="act('start')">Start focus</button>
   <button v-else-if="view.paused" type="button" :disabled="busy" @click="act('resume')">Resume</button>
   <button v-else type="button" :disabled="busy||view.held" @click="act('pause')">Pause</button>
   <button v-if="view.phase!=='idle'&&view.phase!=='ready'" type="button" :disabled="busy" @click="act('skip')">Skip to next</button>
   <button v-if="view.phase!=='idle'" type="button" :disabled="busy" @click="act('stop')">Stop</button>
  </div>
  <form class="context-form" @submit.prevent="save">
   <label>Focus (minutes)<input v-model.number="form.work" type="number" min="1" max="180" :disabled="busy"></label>
   <label>Short break (minutes)<input v-model.number="form.shortBreak" type="number" min="1" max="60" :disabled="busy"></label>
   <label>Long break (minutes)<input v-model.number="form.longBreak" type="number" min="1" max="120" :disabled="busy"></label>
   <label>Long break after every<input v-model.number="form.longEvery" type="number" min="2" max="12" :disabled="busy"> sessions</label>
   <label class="context-check"><input v-model="form.autoStartWork" type="checkbox" :disabled="busy"> Start the next focus session automatically after a break</label>
   <p v-if="problem" class="inline-note" role="alert">{{problem}}</p>
   <div class="button-row"><button class="primary" :disabled="busy||!!problem">Save</button><button type="button" :disabled="busy" @click="form={...defaultPomodoro}">Defaults</button></div>
  </form>
  <p v-if="notice" class="inline-note" role="status">{{notice}}</p>
 </SettingsGroup>
</template>

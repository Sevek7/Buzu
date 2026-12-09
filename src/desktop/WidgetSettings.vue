<script setup lang="ts">
import {onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import PreferenceControl from './PreferenceControl.vue';
import type {CompanionPreferences} from './desktopState';
import type {WidgetLocation,WidgetState} from './widgets';

const props=defineProps<{prefs:CompanionPreferences}>();
const emit=defineEmits<{edit:[path:string,value:unknown]}>();
const native=isTauri();
const state=ref<WidgetState>({location:null,countdown:null}),query=ref(''),results=ref<WidgetLocation[]>([]);
const busy=ref(false),error=ref(''),label=ref('Countdown'),when=ref('');
let stop:UnlistenFn|undefined,disposed=false;
async function load(){if(!native)return;try{state.value=await invoke<WidgetState>('widgets_state');}catch(cause){error.value=String(cause);}}
async function run(task:()=>Promise<void>){
 if(busy.value)return;busy.value=true;error.value='';
 try{await task();}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
const search=()=>run(async()=>{results.value=await invoke<WidgetLocation[]>('widgets_geocode',{query:query.value});if(!results.value.length)error.value='No city found with that name.';});
const choose=(location:WidgetLocation|null)=>run(async()=>{
 await invoke('widgets_set_location',{location});results.value=[];query.value='';
 if(location&&!props.prefs.widgetWeather)emit('edit','companion.widgetWeather',true);
 if(!location&&props.prefs.widgetWeather)emit('edit','companion.widgetWeather',false);
 await load();
});
const startCountdown=()=>run(async()=>{
 const target=new Date(when.value).getTime();
 if(!Number.isFinite(target))throw Error('Choose a date and time.');
 await invoke('widgets_set_countdown',{countdown:{label:label.value.trim()||'Countdown',targetMs:target}});await load();
});
const cancelCountdown=()=>run(async()=>{await invoke('widgets_set_countdown',{countdown:null});await load();});
onMounted(async()=>{await load();if(native){const unlisten=await listen('buzu-widgets-changed',()=>{void load();});if(disposed)unlisten();else stop=unlisten;}});
onBeforeUnmount(()=>{disposed=true;stop?.();});
</script>

<template>
 <SettingsGroup title="Widgets" icon="notifications">
  <p class="group-intro">Small cards in the island’s Home. They update only while the island is open on Home.</p>
  <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
  <PreferenceControl label="Weather" :help="state.location?`For ${state.location.name}${state.location.detail?`, ${state.location.detail}`:''}. Refreshed at most every 30 minutes. It can also nudge Buzu's mood.`:'Search for your city below to turn this on.'" :value="prefs.widgetWeather" :disabled="!state.location&&!prefs.widgetWeather" @change="emit('edit','companion.widgetWeather',$event)"/>
  <form class="context-form" @submit.prevent="search">
   <label>City<input v-model="query" dir="auto" maxlength="80" :disabled="busy" :placeholder="state.location?`Change from ${state.location.name}`:'e.g. Cairo'" autocomplete="off"></label>
   <div class="button-row"><button class="primary" :disabled="busy||query.trim().length<2">Search</button><button v-if="state.location" type="button" :disabled="busy" @click="choose(null)">Remove city</button></div>
  </form>
  <ul v-if="results.length" class="context-list" aria-label="Matching cities">
   <li v-for="city in results" :key="`${city.latitude},${city.longitude}`"><p dir="auto">{{city.name}}<small v-if="city.detail"> · {{city.detail}}</small></p><div class="button-row"><button :disabled="busy" @click="choose(city)">Use this city</button></div></li>
  </ul>
  <PreferenceControl label="Temperature unit" kind="select" :value="prefs.weatherUnit" :options="[{id:'c',label:'Celsius (°C)'},{id:'f',label:'Fahrenheit (°F)'}]" @change="emit('edit','companion.weatherUnit',$event)"/>
  <p class="inline-note">Weather data by Open-Meteo.com (open-meteo.com), licensed CC BY 4.0. Only your chosen city's coordinates are sent; nothing is fetched during Privacy Shield.</p>
  <PreferenceControl label="CPU & memory" help="Shows processor and memory use, sampled every 2 seconds only while you look at it." :value="prefs.widgetSystem" @change="emit('edit','companion.widgetSystem',$event)"/>
  <PreferenceControl label="Countdown" help="Quick timers (5, 10, 25 minutes or your own) from the island, or a date below. Buzu lets you know when it reaches zero, even with the island closed." :value="prefs.widgetCountdown" @change="emit('edit','companion.widgetCountdown',$event)"/>
  <p v-if="state.countdown" class="inline-note">Counting down to “{{state.countdown.label}}” at {{new Date(state.countdown.targetMs).toLocaleString()}}. <button type="button" class="text-button" :disabled="busy" @click="cancelCountdown">Cancel</button></p>
  <form v-else class="context-form" @submit.prevent="startCountdown">
   <label>Countdown label<input v-model="label" dir="auto" maxlength="40" :disabled="busy"></label>
   <label>Ends at<input v-model="when" type="datetime-local" :disabled="busy" required></label>
   <div class="button-row"><button class="primary" :disabled="busy||!when">Start countdown</button></div>
  </form>
 </SettingsGroup>
</template>

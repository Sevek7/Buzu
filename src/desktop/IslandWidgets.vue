<script setup lang="ts">
import {computed,ref,watch,watchEffect} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import type {CompanionPreferences} from './desktopState';
import IslandFocus from './IslandFocus.vue';
import type {PomodoroView} from './pomodoro';
import {glanceTiles,timerTile} from './islandHome';
import {gigabytes,memoryPercent,temperature,weatherIcon,weatherLabel,type SystemLoad,type WidgetCountdown,type WidgetLocation,type WidgetWeather} from './widgets';

/** The Home "glance" row: equal tiles for weather, computer load and one
 * Timer. Every refresh here runs only while `active` (the expanded Home is
 * on screen); disabled tiles disappear and the rest share the row. */
const props=defineProps<{prefs:CompanionPreferences;location:WidgetLocation|null;countdown:WidgetCountdown|null;active:boolean;native:boolean;pomodoro:PomodoroView|null}>();
const emit=defineEmits<{weather:[WidgetWeather|null];settings:[];pomodoro:[PomodoroView]}>();
const weather=ref<WidgetWeather|null>(null),weatherError=ref(''),load=ref<SystemLoad|null>(null);
// Tile choice only needs to know whether a timer runs, not the live seconds.
const tiles=computed(()=>glanceTiles(props.prefs,timerTile(props.pomodoro,props.countdown,0)));
const memory=computed(()=>load.value?memoryPercent(load.value):0);
const weatherTitle=computed(()=>{
 const w=weather.value;if(!w)return '';
 const range=w.high!==null&&w.low!==null?` · H ${temperature(w.high,props.prefs.weatherUnit)} L ${temperature(w.low,props.prefs.weatherUnit)}`:'';
 return `${weatherLabel(w.code,w.isDay)} in ${w.location}${range}`;
});

watch(()=>props.location,()=>{weather.value=null;weatherError.value='';});
watchEffect(onCleanup=>{
 if(!props.native||!props.active||!props.prefs.widgetWeather||!props.location)return;
 let timer:ReturnType<typeof setTimeout>|undefined,stopped=false;
 const refresh=async()=>{
  try{
   const result=await invoke<WidgetWeather|null>('widgets_weather');
   if(stopped)return;weather.value=result;weatherError.value='';emit('weather',result);
   // Refresh once the 30-minute cache goes stale, only while still visible.
   if(result)timer=setTimeout(refresh,Math.max(60_000,result.fetchedMs+30*60_000-Date.now()+1000));
  }catch(cause){if(!stopped){weatherError.value=String(cause);timer=setTimeout(refresh,5*60_000);}}
 };
 void refresh();
 onCleanup(()=>{stopped=true;clearTimeout(timer);});
});
watchEffect(onCleanup=>{
 if(!props.native||!props.active||!props.prefs.widgetSystem)return;
 let timer:ReturnType<typeof setTimeout>|undefined,stopped=false;
 const sample=async()=>{
  try{const value=await invoke<SystemLoad>('widgets_system');if(!stopped)load.value=value;}catch{/* hidden while unavailable */}
  if(!stopped)timer=setTimeout(sample,2000);
 };
 void sample();
 onCleanup(()=>{stopped=true;clearTimeout(timer);});
});
</script>

<template>
 <section v-if="tiles.length" class="home-glance" :style="{'--glance-tiles':tiles.length}" aria-label="At a glance">
  <template v-for="tile in tiles" :key="tile">
   <article v-if="tile==='weather'" class="glance-tile glance-weather" :title="weatherTitle||undefined" aria-label="Weather">
    <template v-if="weather">
     <span class="glance-label" dir="auto">{{weather.location}}</span>
     <strong class="glance-value"><span class="glance-weather-icon" aria-hidden="true">{{weatherIcon(weather.code,weather.isDay)}}</span>{{temperature(weather.temperature,prefs.weatherUnit)}}</strong>
     <small class="glance-detail">{{weatherLabel(weather.code,weather.isDay)}}</small>
    </template>
    <template v-else-if="!location">
     <span class="glance-label">Weather</span>
     <button type="button" class="text-button" @click="emit('settings')">Choose your city</button>
    </template>
    <template v-else>
     <span class="glance-label">Weather</span>
     <small class="glance-detail" role="status" :title="weatherError||undefined">{{weatherError?'Unavailable':'Loading…'}}</small>
    </template>
   </article>
   <article v-else-if="tile==='system'" class="glance-tile glance-system" aria-label="Computer load" :title="load&&load.memoryTotal?`Memory ${gigabytes(load.memoryUsed)} of ${gigabytes(load.memoryTotal)}`:undefined">
    <span class="glance-label">System</span>
    <div class="glance-meter"><span>CPU</span><meter min="0" max="100" :value="load?.cpu??0" :aria-label="`CPU ${load?.cpu??0}%`"/><b>{{load?.cpu==null?'–':`${load.cpu}%`}}</b></div>
    <div class="glance-meter"><span>RAM</span><meter min="0" max="100" :value="memory" :aria-label="`Memory ${memory}%`"/><b>{{load?`${memory}%`:'–'}}</b></div>
   </article>
   <IslandFocus v-else :pomodoro="pomodoro" :countdown="countdown" :active="active" @pomodoro="emit('pomodoro',$event)"/>
  </template>
 </section>
</template>

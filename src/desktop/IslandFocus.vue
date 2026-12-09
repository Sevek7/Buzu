<script setup lang="ts">
import {computed,nextTick,ref,watch,watchEffect} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import IslandIcon from './IslandIcon.vue';
import {remaining,type WidgetCountdown} from './widgets';
import {running,sessionDots,type PomodoroAction,type PomodoroView} from './pomodoro';
import {timerPresets,timerTile,validMinutes} from './islandHome';

/** The island's one Timer tile: the focus timer and the countdown together.
 * Native owns both clocks; this re-renders once a second only while the
 * expanded Home is visible and something is actually counting down. */
const props=defineProps<{pomodoro:PomodoroView|null;countdown:WidgetCountdown|null;active:boolean}>();
const emit=defineEmits<{pomodoro:[PomodoroView]}>();
const now=ref(Date.now()),busy=ref(false),failure=ref(''),menuOpen=ref(false),custom=ref(15);
const menu=ref<HTMLElement>(),chevron=ref<HTMLButtonElement>();
const tile=computed(()=>timerTile(props.pomodoro,props.countdown,now.value));
const ticking=computed(()=>props.active&&(!!props.countdown||(!!props.pomodoro&&running(props.pomodoro))));
watchEffect(onCleanup=>{
 if(!ticking.value)return;
 let timer:ReturnType<typeof setTimeout>|undefined;
 const tick=()=>{now.value=Date.now();timer=setTimeout(tick,1000-now.value%1000+5);};
 tick();
 onCleanup(()=>clearTimeout(timer));
});
watch(()=>props.active,active=>{if(!active)menuOpen.value=false;});
async function act(action:PomodoroAction){
 if(busy.value)return;busy.value=true;failure.value='';menuOpen.value=false;
 try{emit('pomodoro',await invoke<PomodoroView>('pomodoro_control',{action}));}
 catch(cause){failure.value=String(cause);}
 finally{busy.value=false;}
}
async function setCountdown(minutes:number|null){
 if(busy.value||(minutes!==null&&!validMinutes(minutes)))return;busy.value=true;failure.value='';menuOpen.value=false;
 try{await invoke('widgets_set_countdown',{countdown:minutes===null?null:{label:`${minutes}-minute timer`,targetMs:Date.now()+Math.round(minutes*60_000)}});}
 catch(cause){failure.value=String(cause);}
 finally{busy.value=false;}
}
async function toggleMenu(){
 menuOpen.value=!menuOpen.value;
 if(menuOpen.value){await nextTick();menu.value?.querySelector<HTMLElement>('button')?.focus();}
}
function closeMenu(focusChevron=false){menuOpen.value=false;if(focusChevron)chevron.value?.focus();}
function menuFocusOut(event:FocusEvent){if(!(event.relatedTarget instanceof Node)||!event.currentTarget||!(event.currentTarget as HTMLElement).contains(event.relatedTarget))menuOpen.value=false;}
const work=computed(()=>props.pomodoro?.settings.work??25);
</script>

<template>
 <article class="glance-tile glance-timer" :data-kind="tile.kind" :data-phase="pomodoro?.phase" aria-label="Timer" @focusout="menuFocusOut" @keydown.escape.stop="menuOpen&&closeMenu(true)">
  <template v-if="tile.kind==='idle'">
   <span class="glance-label">Timer</span>
   <strong class="glance-value">{{work}}:00</strong>
   <div class="timer-start">
    <button type="button" class="timer-start-main" :disabled="busy||!pomodoro" :title="`Start a ${work}-minute focus session`" @click="act('start')"><IslandIcon name="play"/>Start</button>
    <button ref="chevron" type="button" class="timer-start-more" aria-label="More timers" title="More timers" aria-haspopup="menu" :aria-expanded="menuOpen" :disabled="busy" @click="toggleMenu"><IslandIcon name="expand"/></button>
   </div>
   <div v-if="menuOpen" ref="menu" class="timer-menu" role="menu" aria-label="Choose a timer">
    <button v-if="pomodoro" type="button" role="menuitem" @click="act('start')">Focus · {{work}} min</button>
    <button v-for="m in timerPresets" :key="m" type="button" role="menuitem" @click="setCountdown(m)">Countdown · {{m}} min</button>
    <form class="timer-custom" @submit.prevent="setCountdown(custom)">
     <input v-model.number="custom" type="number" min="1" max="1440" aria-label="Custom minutes">
     <span>min</span>
     <button type="submit" :disabled="!validMinutes(custom)">Start</button>
    </form>
   </div>
  </template>
  <template v-else-if="tile.kind==='focus'">
   <span class="glance-label">{{tile.label}}<template v-if="tile.held"> · on hold</template><template v-else-if="tile.paused"> · paused</template><span class="timer-dots" aria-hidden="true">{{pomodoro?sessionDots(pomodoro):''}}</span></span>
   <strong v-if="tile.timed&&tile.remainingMs!==null" class="glance-value" role="timer">{{remaining(tile.remainingMs)}}</strong>
   <strong v-else class="glance-value">Ready?</strong>
   <div class="timer-controls">
    <button v-if="!tile.timed" type="button" class="timer-icon" aria-label="Start focus" title="Start focus" :disabled="busy" @click="act('start')"><IslandIcon name="play"/></button>
    <button v-else-if="tile.paused" type="button" class="timer-icon" aria-label="Resume" title="Resume" :disabled="busy" @click="act('resume')"><IslandIcon name="play"/></button>
    <button v-else type="button" class="timer-icon" aria-label="Pause" title="Pause" :disabled="busy||tile.held" @click="act('pause')"><IslandIcon name="pause"/></button>
    <button v-if="tile.timed" type="button" class="timer-icon" aria-label="Skip to the next phase" title="Skip" :disabled="busy" @click="act('skip')"><IslandIcon name="next"/></button>
    <button type="button" class="timer-icon" aria-label="Stop focus timer" title="Stop" :disabled="busy" @click="act('stop')"><IslandIcon name="stop"/></button>
    <small v-if="tile.also!==null" class="timer-also" :title="countdown?.label">+ {{remaining(tile.also)}}</small>
   </div>
  </template>
  <template v-else>
   <span class="glance-label" dir="auto" :title="tile.label">{{tile.label}}</span>
   <strong class="glance-value" role="timer">{{remaining(tile.remainingMs)}}</strong>
   <div class="timer-controls">
    <button type="button" class="timer-icon" aria-label="Cancel countdown" title="Cancel countdown" :disabled="busy" @click="setCountdown(null)"><IslandIcon name="stop"/></button>
   </div>
  </template>
  <small v-if="failure" class="glance-error" role="alert" :title="failure">{{failure}}</small>
 </article>
</template>

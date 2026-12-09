<script setup lang="ts">
// Voice macros on the island's Home: one button per saved Action Center
// recipe. Macros that close apps or run tools show their steps and wait for
// Confirm; the result arrives when the run ends. Mounted only while the
// expanded Home is visible, so nothing here runs in the background.
import {onBeforeUnmount,onMounted,ref} from 'vue';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import {getRoutines,runRoutine,type Routine} from './actionClient';

const emit=defineEmits<{more:[]}>();
const routines=ref<Routine[]>([]),asking=ref<Routine|null>(null),busy=ref(false),message=ref(''),ok=ref(true);
let stops:UnlistenFn[]=[],closed=false;
async function refresh(){try{routines.value=await getRoutines();}catch{routines.value=[];}}
async function run(routine:Routine,confirmed=false){
 if(busy.value)return;
 if(routine.confirm&&!confirmed){asking.value=routine;return;}
 busy.value=true;message.value='';asking.value=null;
 try{await runRoutine(routine.id,confirmed);ok.value=true;message.value=`Running “${routine.name}”…`;}
 catch(cause){ok.value=false;message.value=String(cause);}
 finally{busy.value=false;}
}
onMounted(async()=>{
 void refresh();
 const listeners=await Promise.allSettled([
  listen('buzu-actions-changed',()=>void refresh()),
  listen<{message:string;ok:boolean}>('buzu-routine-result',e=>{message.value=e.payload.message;ok.value=e.payload.ok;}),
 ]);
 for(const item of listeners)if(item.status==='fulfilled'){if(closed)item.value();else stops.push(item.value);}
});
onBeforeUnmount(()=>{closed=true;for(const stop of stops)stop();stops=[];});
</script>

<template>
 <section v-if="routines.length" class="home-macros" aria-label="Macros">
  <div v-if="asking" class="macro-confirm" role="alertdialog" aria-label="Confirm macro">
   <strong dir="auto">Run “{{asking.name}}”?</strong>
   <ul><li v-for="(step,index) in asking.steps" :key="index" dir="auto">{{step}}</li></ul>
   <div class="macro-buttons">
    <button type="button" class="primary-button" :disabled="busy" @click="run(asking,true)">Confirm</button>
    <button type="button" :disabled="busy" @click="asking=null">Cancel</button>
   </div>
  </div>
  <div v-else class="macro-list">
   <span class="macro-label" aria-hidden="true">Macros</span>
   <button v-for="routine in routines.slice(0,4)" :key="routine.id" type="button" :disabled="busy" :title="routine.steps.join(' · ')" @click="run(routine)"><span dir="auto">{{routine.name}}</span></button>
   <button v-if="routines.length>4" type="button" class="macro-more" :title="`${routines.length-4} more in Action Center`" @click="emit('more')">More</button>
  </div>
  <p v-if="message" class="macro-result" :class="{'is-error':!ok}" role="status" dir="auto">{{message}}</p>
 </section>
</template>

<style scoped>
.home-macros{display:grid;gap:8px}
.macro-list,.macro-buttons{display:flex;align-items:center;gap:8px;min-width:0;overflow:hidden}
.macro-label{flex:none;color:var(--panel-muted);font-size:11px}
.macro-list button,.macro-buttons button{flex:0 1 auto;min-width:0;height:28px;padding:0 12px;border-radius:999px;border:1px solid var(--panel-line);background:transparent;color:var(--surface-text);font-size:11px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.macro-list button span{display:block;overflow:hidden;text-overflow:ellipsis}
.macro-list button:enabled:hover,.macro-buttons button:enabled:hover{background:var(--hover-tint);color:var(--hover-ink)}
.macro-list .macro-more{flex:none;border-color:transparent;color:var(--panel-link)}
.macro-buttons .primary-button{border-color:var(--panel-gold);background:var(--panel-gold);color:var(--panel-ink)}
.macro-confirm{display:grid;gap:8px;padding:12px;border-radius:12px;background:var(--panel-selected);border:1px solid color-mix(in srgb,var(--panel-gold) 40%,transparent);font-size:11px}
.macro-confirm strong{font-size:13px;font-weight:600}
.macro-confirm ul{margin:0;padding-left:16px;max-height:84px;overflow:auto;color:var(--panel-muted)}
.macro-result{margin:0;font-size:11px;color:var(--panel-muted)}
.macro-result.is-error{color:#ff9a9a}
</style>

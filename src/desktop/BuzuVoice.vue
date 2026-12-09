<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import SettingsGroup from './SettingsGroup.vue';
import PreferenceControl from './PreferenceControl.vue';
import {decodePcm} from './spokenReply';
import {DEFAULT_VOICE,voiceGroups,voiceLabel,voiceName,voiceStatus,type VoiceConfig,type VoiceSettings} from './buzuVoice';

const props=defineProps<{privacy:boolean}>();
const native=isTauri();
const state=ref<VoiceSettings|null>(null),error=ref(''),notice=ref(''),working=ref(false);
const previewing=ref(''),speed=ref(1),changing=ref(false);
let disposed=false,previewToken=0,context:AudioContext|null=null,source:AudioBufferSourceNode|null=null;
const stops:UnlistenFn[]=[];
const ready=computed(()=>state.value?.voice.state==='ready');
const status=computed(()=>state.value?voiceStatus(state.value):'');
const others=computed(()=>voiceGroups((state.value?.voices??[]).filter(voice=>voice!==DEFAULT_VOICE)));
const timing=computed(()=>state.value?.timing?`Last answer: first sound ${(state.value.timing.requestMs/1000).toFixed(1)} s after sending (${(state.value.timing.sentenceMs/1000).toFixed(2)} s after its first sentence was written).`:'');
async function load(){
 if(!native)return;
 try{const value=await invoke<VoiceSettings>('tts_settings');if(disposed)return;state.value=value;speed.value=value.config.speed;}
 catch(cause){if(!disposed)error.value=String(cause);}
}
async function save(patch:Partial<VoiceConfig>,done=''){
 if(!state.value||working.value)return;
 working.value=true;error.value='';notice.value='';
 try{
  const latest=await invoke<VoiceSettings>('tts_settings');
  const value=await invoke<VoiceSettings>('tts_configure',{config:{...latest.config,...patch},revision:latest.revision});
  if(!disposed){state.value=value;speed.value=value.config.speed;notice.value=done;}
 }catch(cause){if(!disposed)error.value=String(cause);}
 finally{working.value=false;}
}
async function retry(){
 error.value='';
 try{const value=await invoke<VoiceSettings>('tts_retry');if(!disposed)state.value=value;}catch(cause){if(!disposed)error.value=String(cause);}
}
function stopPreview(){try{source?.stop();}catch{/* ended */}source=null;previewing.value='';}
async function preview(voice:string){
 if(!state.value)return;
 stopPreview();error.value='';previewing.value=voice;
 try{previewToken=await invoke<number>('tts_preview',{voice,speed:speed.value});}
 catch(cause){if(!disposed){previewing.value='';error.value=String(cause);}}
}
function togglePreview(voice:string){if(previewing.value===voice)stopPreview();else void preview(voice);}
function play(payload:{token:number;rate?:number;pcm?:string;error?:string}){
 if(disposed||payload.token!==previewToken)return;
 if(payload.error||!payload.pcm||!payload.rate){previewing.value='';error.value=payload.error??'Buzu couldn’t say that';return;}
 context??=new AudioContext();void context.resume();
 const samples=decodePcm(payload.pcm),buffer=context.createBuffer(1,samples.length,payload.rate);
 buffer.copyToChannel(samples as Float32Array<ArrayBuffer>,0);
 const node=context.createBufferSource();node.buffer=buffer;node.connect(context.destination);
 node.onended=()=>{if(source===node){source=null;previewing.value='';}};
 source=node;node.start();
}
onMounted(async()=>{
 await load();
 if(!native)return;
 const results=await Promise.allSettled([
  listen<{received:number}>('tts-download',e=>{if(state.value)state.value={...state.value,downloadReceived:e.payload.received};}),
  listen('tts-state',()=>void load()),
  listen<{token:number;rate?:number;pcm?:string;error?:string}>('tts-preview',e=>play(e.payload)),
 ]);
 for(const result of results)if(result.status==='fulfilled'){if(disposed)result.value();else stops.push(result.value);}
});
onBeforeUnmount(()=>{disposed=true;stopPreview();void context?.close();while(stops.length)stops.pop()?.();});
</script>

<template>
 <SettingsGroup title="Buzu’s voice" icon="voice" description="Buzu answers out loud in English, in a natural voice made on this PC. He starts speaking as soon as the first sentence of his answer is ready. Press Esc or Stop to silence him.">
  <template v-if="state">
   <div class="voice-current">
    <span>Voice: <strong>{{voiceLabel(state.config.voice)}}</strong></span>
    <button type="button" class="text-button" :disabled="!ready||props.privacy" :aria-label="`Preview ${voiceName(state.config.voice)}`" @click="togglePreview(state.config.voice)">{{previewing===state.config.voice?'■':'▶'}}</button>
   </div>
   <p v-if="status" class="inline-note" role="status">{{status}}</p>
   <div v-if="state.voice.state==='failed'" class="button-row"><button type="button" @click="retry">Try again now</button></div>
   <details class="voice-change" :open="changing" @toggle="changing=($event.target as HTMLDetailsElement).open">
    <summary>Change voice</summary>
    <p class="inline-note">Heart is Buzu’s own voice and always stays. Pick another one if you like; it is only a choice, nothing is downloaded or removed.</p>
    <div class="button-row"><button type="button" :disabled="working||state.config.voice===DEFAULT_VOICE" @click="save({voice:DEFAULT_VOICE},'Buzu speaks with Heart again.')">Reset to Heart</button></div>
    <div v-for="group in others" :key="group.label" class="voice-group">
     <h3>{{group.label}}</h3>
     <ul role="radiogroup" :aria-label="group.label">
      <li v-for="voice in group.voices" :key="voice" :class="{chosen:state.config.voice===voice}">
       <label><input type="radio" name="buzu-voice" :value="voice" :checked="state.config.voice===voice" :disabled="working" @change="save({voice},`${voiceName(voice)} is Buzu’s voice now.`)"/> {{voiceName(voice)}}</label>
       <button type="button" class="text-button" :disabled="!ready||props.privacy" :aria-label="`Preview ${voiceName(voice)}`" @click="togglePreview(voice)">{{previewing===voice?'■':'▶'}}</button>
      </li>
     </ul>
    </div>
   </details>
   <PreferenceControl label="Speak answers to voice requests" help="When you ask with “Buzu” or the voice shortcut, Buzu says his answer out loud." :value="state.config.voiceReplies" :disabled="working" @change="save({voiceReplies:$event===true})"/>
   <PreferenceControl label="Also speak chat answers" help="Off by default. Buzu also reads out answers to messages you type." :value="state.config.chatReplies" :disabled="working" @change="save({chatReplies:$event===true})"/>
   <label class="voice-speed">Speaking speed <strong>{{speed.toFixed(2)}}×</strong>
    <input v-model.number="speed" type="range" min="0.5" max="2" step="0.05" :disabled="working" aria-label="Speaking speed" @change="save({speed})"/>
   </label>
   <p v-if="privacy" class="inline-note">Privacy Shield is on, so Buzu stays silent.</p>
   <p v-else class="inline-note">Buzu is silent while muted, at zero volume or with Privacy Shield on. English answers are spoken; Arabic stays in the chat.</p>
   <p v-if="timing" class="inline-note">{{timing}}</p>
   <p class="group-intro">{{state.model.name}} · {{state.model.license}} · <a :href="state.model.source" target="_blank" rel="noreferrer">Model source</a></p>
  </template>
  <p v-if="error||state?.error" class="dashboard-alert" role="alert">{{error||state?.error}}</p>
  <p v-if="notice" class="inline-note" role="status">{{notice}}</p>
 </SettingsGroup>
</template>

<style scoped>
.voice-current{display:flex;align-items:center;gap:8px}
.voice-change summary{cursor:pointer;font-weight:600;padding:4px 0}
.voice-speed{display:grid;gap:6px}
.voice-group h3{margin:6px 0;font-size:13px;opacity:.8}
.voice-group ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:6px}
.voice-group li{display:flex;align-items:center;justify-content:space-between;gap:4px;padding:4px 6px 4px 10px;border-radius:10px;background:rgb(127 127 127 / .1)}
.voice-group li.chosen{outline:2px solid rgb(155 110 230 / .7)}
.voice-group label{display:flex;align-items:center;gap:6px;cursor:pointer}
</style>

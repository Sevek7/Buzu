<script setup lang="ts">
import {computed,ref,watch} from 'vue';
import {speechCall,speechBusy,type SpeechStatus} from './speechClient';
import IslandIcon from '../desktop/IslandIcon.vue';
import './speech.css';
const props=withDefaults(defineProps<{status:SpeechStatus;chatBusy:boolean;level?:number;listening?:boolean}>(),{level:0,listening:false});
const emit=defineEmits<{use:[text:string];settings:[]}>();
const text=ref(''),error=ref(''),pending=ref(false);const busy=computed(()=>speechBusy(props.status));
watch(()=>[props.status.id,props.status.phase,props.status.text] as const,()=>{text.value=props.status.phase==='ready'?props.status.text:'';},{immediate:true});
async function command(name:string){pending.value=true;error.value='';try{await speechCall(name);}catch(e){error.value=String(e)}finally{pending.value=false;}}
const headline=computed(()=>props.status.wake&&['starting','recording','processing'].includes(props.status.phase)?(props.status.phase==='processing'?'Got it…':'I’m listening…'):({idle:'Voice message',starting:'Opening microphone…',recording:'Recording',processing:'Transcribing…',ready:props.status.hotkeyMode?'Voice message ready':'Review your transcript',error:'Recording failed'}[props.status.phase]));
</script>
<template>
 <section class="speech-panel" aria-label="Voice message">
  <div class="voice-heading">
   <span :class="{'is-listening':listening}"><IslandIcon name="mic"/></span>
   <div><h1>{{headline}}</h1><p v-if="status.phase==='idle'">Record up to 60 seconds and review the transcript before sending.</p></div>
  </div>
  <p v-if="status.phase==='recording'&&status.wake" class="speech-recording" role="status">Ask away. Buzu sends it when you pause.</p>
  <span v-if="status.phase==='recording'&&status.wake" class="voice-level" aria-hidden="true"><i :style="{transform:`scaleX(${level})`}"/></span>
  <p v-else-if="status.phase==='recording'" class="speech-recording" role="status"><span aria-hidden="true">●</span> Recording · {{status.seconds}} / 60 seconds</p>
  <p v-if="status.hotkeyMode && (status.phase==='recording'||status.phase==='ready') && !status.sendRequested">
   {{status.hotkeyMode==='hold'?'Release the shortcut to send to a new chat.':'Press the shortcut again to send to a new chat.'}} Esc cancels.
  </p>
  <p v-if="status.phase==='starting'" role="status">Checking the model and opening only your selected microphone.</p>
  <p v-if="status.phase==='processing'" role="status">The microphone is closed. Your selected speech model is working locally.</p>
  <p v-if="status.error" class="speech-error" role="alert">{{status.error}}</p><p v-if="error" class="speech-error" role="alert">{{error}}</p>
  <label v-if="status.phase==='ready'&&!status.hotkeyMode"><span class="sr-only">Transcript</span><textarea v-model="text" dir="auto" rows="4" maxlength="8000" spellcheck="true"/></label>
  <div class="button-row">
   <button v-if="!busy&&!(status.hotkeyMode&&status.phase==='ready')" class="primary-button" :disabled="pending||chatBusy" @click="command('speech_start')">{{status.phase==='ready'?'Record again':'Start recording'}}</button>
   <button v-if="status.phase==='recording'||status.phase==='ready'&&status.hotkeyMode" class="primary-button" :disabled="pending||status.sendRequested" @click="command('speech_stop')">{{status.hotkeyMode?'Send to Buzu':'Finish recording'}}</button>
   <button v-if="status.phase!=='idle'" :disabled="pending" @click="command('speech_cancel')">{{busy?'Cancel':'Discard'}}</button>
   <button v-if="status.phase==='ready'&&!status.hotkeyMode" class="primary-button" :disabled="!text.trim()||chatBusy||pending" @click="emit('use',text.trim())">Use in chat</button>
  </div>
  <p v-if="chatBusy" class="speech-detail">Finish the current chat reply or press Stop before starting voice input.</p>
  <button class="text-button voice-settings-link" @click="emit('settings')">Voice &amp; Audio settings <IslandIcon name="chevron"/></button>
 </section>
</template>
<style scoped>
.voice-heading { display: flex; align-items: flex-start; gap: 12px; }
.voice-heading > span { display: grid; place-items: center; flex: none; width: 36px; height: 36px; border-radius: 10px; background: var(--panel-selected); color: var(--panel-gold); }
.voice-heading svg { width: 18px; height: 19px; }
.voice-heading > span.is-listening { box-shadow: 0 0 0 2px var(--panel-gold), 0 0 14px 2px color-mix(in srgb, var(--panel-gold) 55%, transparent); animation: voice-listen-pulse 1.4s ease-in-out infinite; }
.voice-level { display: block; height: 4px; border-radius: 2px; background: var(--panel-line); overflow: hidden; }
.voice-level i { display: block; height: 100%; background: var(--panel-gold); transform-origin: left center; transition: transform 80ms linear; }
@keyframes voice-listen-pulse { 50% { box-shadow: 0 0 0 2px var(--panel-gold), 0 0 22px 5px color-mix(in srgb, var(--panel-gold) 35%, transparent); } }
@media (prefers-reduced-motion: reduce) { .voice-heading > span.is-listening { animation: none; } .voice-level i { transition: none; } }
:global(.reduce-motion) .voice-heading > span.is-listening { animation: none; }
.voice-heading h1 { font-size: 18px; }
.voice-heading p { margin: 3px 0 0; line-height: 1.5; }
.button-row > button { border-radius: 8px; padding: 8px 11px; }
.button-row > button:not(.primary-button) { border: 1px solid var(--panel-line); }
.voice-settings-link { justify-self: start; display: flex; align-items: center; gap: 3px; }
.voice-settings-link svg { width: 12px; height: 13px; }
</style>

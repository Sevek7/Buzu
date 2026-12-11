<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref,watch} from 'vue';
import {shortcutFromEvent} from '../desktop/islandInteraction';
import SettingsGroup from '../desktop/SettingsGroup.vue';
import ExplainShortcut from './ExplainShortcut.vue';
import {speechCall,bytes,languageOptions,type SpeechConfig,type SpeechSettings} from './speechClient';
import {languageName} from './modelLibrary';
import {useSpeechLibrary} from './useSpeechLibrary';
import './speech.css';
const emit=defineEmits<{models:[]}>();
const {state,error,notice,working,load,action,isDisposed}=useSpeechLibrary();
const draft=ref<SpeechConfig>(),dirty=ref(false),recordKey=ref<false|'voice'|'dictation'>(false),devices=ref<{id:string;name:string;default:boolean}[]>([]);
const selected=computed(()=>state.value?.models.find(m=>m.id===state.value?.config.model));
const languages=computed(()=>selected.value?languageOptions(selected.value):[]);
watch(state,value=>{if(value&&!dirty.value)draft.value={...value.config};});
async function save(){if(!draft.value)return;const {language,device,shortcut,shortcutEnabled,shortcutMode,dictationEnabled,dictationShortcut}=draft.value;const edited={language,device,shortcut,shortcutEnabled,shortcutMode,dictationEnabled,dictationShortcut};await action(async()=>{const latest=await speechCall<SpeechSettings>('speech_settings');await speechCall('speech_configure',{config:{...latest.config,...edited},revision:latest.revision});if(!isDisposed()){dirty.value=false;notice.value='Microphone and shortcut settings saved.';}});}
async function microphones(){try{const list=await speechCall<typeof devices.value>('speech_devices');if(!isDisposed())devices.value=list;}catch(e){if(!isDisposed())error.value=String(e);}}
function keydown(event:KeyboardEvent){if(recordKey.value&&!(document.activeElement as HTMLElement|null)?.closest('[data-shortcut-recorder]'))recordKey.value=false;if(!recordKey.value)return;event.preventDefault();event.stopPropagation();if(event.key==='Escape'){recordKey.value=false;return;}if(event.repeat)return;const chord=shortcutFromEvent(event);if(chord&&draft.value){if(recordKey.value==='dictation')draft.value.dictationShortcut=chord;else draft.value.shortcut=chord;dirty.value=true;recordKey.value=false;}}
onMounted(()=>window.addEventListener('keydown',keydown,true));
onBeforeUnmount(()=>window.removeEventListener('keydown',keydown,true));
</script>
<template>
 <SettingsGroup title="Speak to Buzu" icon="speech-models" description="Set your microphone and the shortcut for sending a voice message to a new chat.">
 <div class="speech-settings" @change="dirty=true">
  <template v-if="state&&draft&&selected">
   <div class="speech-current-model"><div><small>Active speech model</small><strong>{{selected.name}} · {{state.config.quant}}</strong><span>{{selected.files[state.config.quant]?.installed&&state.vadReady?`Downloaded · ${bytes(selected.files[state.config.quant]!.size)}`:'Download required before recording'}}</span></div><button @click="emit('models')">Manage speech models</button></div>
   <p class="speech-detail">{{state.engine}} · Up to 60 seconds per recording · Models unload after each recording</p>
   <label>Spoken language<select v-model="draft.language" :disabled="working||state.busy"><option value="auto">Automatic · active model's languages</option><option v-if="draft.language!=='auto'&&!languages.includes(draft.language)" :value="draft.language">{{languageName(draft.language)}} · not supported by the active model</option><option v-for="code in languages" :key="code" :value="code">{{languageName(code)}}</option></select></label>
   <label>Microphone<select v-model="draft.device" :disabled="working||state.busy"><option :value="null">System default microphone</option><option v-if="draft.device&&!devices.some(d=>d.id===draft!.device)" :value="draft.device">Saved microphone · refresh to check</option><option v-for="d in devices" :key="d.id" :value="d.id">{{d.name}}{{d.default?' · Default':''}}</option></select></label><button class="text-button" :disabled="state.busy" @click="microphones">Refresh microphone list</button>
   <label class="speech-check"><input v-model="draft.shortcutEnabled" type="checkbox" :disabled="working||state.busy">Enable global voice shortcut</label>
   <label>Shortcut behavior
    <select v-model="draft.shortcutMode" :disabled="working||state.busy||!draft.shortcutEnabled">
     <option value="toggle">Press to record, press again to send</option>
     <option value="hold">Hold to record, release to send</option>
    </select>
   </label>
   <div class="button-row"><button data-shortcut-recorder :disabled="working||state.busy||!draft.shortcutEnabled" @click="recordKey=recordKey?false:'voice'" @blur="recordKey=false">{{recordKey==='voice'?'Press your shortcut… (Esc cancels)':draft.shortcut}}</button><span class="speech-detail">Default: Ctrl + `. The shortcut sends the transcript to the selected chat provider.</span></div>
   <p v-if="state.config.shortcutEnabled&&!state.shortcutAvailable" class="speech-error">The saved voice shortcut is unavailable. Choose another and save.</p>
   <h3 class="speech-subtitle">Dictation into any app</h3>
   <label class="speech-check"><input v-model="draft.dictationEnabled" type="checkbox" :disabled="working||state.busy">Type what I say into the app in front</label>
   <div class="button-row"><button data-shortcut-recorder :disabled="working||state.busy||!draft.dictationEnabled" @click="recordKey=recordKey?false:'dictation'" @blur="recordKey=false">{{recordKey==='dictation'?'Press your shortcut… (Esc cancels)':draft.dictationShortcut}}</button><span class="speech-detail">Default: Ctrl + Alt + D. Click into a text box, press it and talk; Buzu stops when you pause (or press it again) and types the words there. Never into password fields or apps on your Voice Assistant “Never look at” list, and nothing is sent anywhere.</span></div>
   <ExplainShortcut/>
   <div class="button-row"><button class="primary" :disabled="working||state.busy||recordKey!==false" @click="save">{{working?'Saving…':'Save voice settings'}}</button><button :disabled="working" @click="dirty=false;load()">Reload saved settings</button></div>
   <p class="speech-detail">The microphone opens only when you start recording. Raw audio is not saved. Sending a transcript uses your selected chat provider.</p>
   <details class="speech-credits"><summary>Third-party licenses</summary><pre>{{state.attribution}}</pre></details>
  </template>
  <p v-if="error||state?.error" class="speech-error" role="alert">{{error||state?.error}}</p><p v-if="notice" class="model-notice" role="status">{{notice}}</p>
 </div>
 </SettingsGroup>
</template>

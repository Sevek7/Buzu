<script setup lang="ts">
import {computed,onMounted,ref} from 'vue';
import {nativeChat,providerNames,type Models,type Profile} from './chatClient';
import './chat.css';
import LocalModels from './LocalModels.vue';
const state=ref<Models>(),choice=ref('local'),draft=ref<Profile>(),key=ref(''),removeKey=ref(false),busy=ref(false),error=ref(''),notice=ref('');
const local=computed(()=>choice.value==='local');
function select(id:string){choice.value=id;const p=state.value?.profiles.find(p=>p.id===id);draft.value=p?{...p}:undefined;key.value='';removeKey.value=false;notice.value='';}
async function load(){try{state.value=await nativeChat.call<Models>('chat_settings');select(state.value.selected);error.value=state.value.error??'';}catch(e){error.value=String(e)}}
async function save(){if(!draft.value||busy.value)return;busy.value=true;error.value='';notice.value='';try{state.value=await nativeChat.call<Models>('chat_configure',{profile:draft.value,key:removeKey.value?'':key.value||null});select(state.value.selected);notice.value='Model saved. New messages use this provider.';}catch(e){error.value=String(e)}finally{key.value='';busy.value=false;}}
async function probe(){busy.value=true;error.value='';notice.value='';try{const models=await nativeChat.call<string[]>('chat_probe');notice.value=models.length?`Installed locally: ${models.join(', ')}`:'No local model installed. Run scripts/setup-local-model.ps1.';}catch(e){error.value=String(e)}finally{busy.value=false;}}
onMounted(load);
</script>
<template>
 <section class="model-settings" aria-label="AI model settings">
  <div v-if="!state&&!error" role="status">Loading models…</div>
  <template v-if="state&&draft">
   <label>Provider<select :value="choice" :disabled="busy" @change="select(($event.target as HTMLSelectElement).value)"><option v-for="(name,id) in providerNames" :key="id" :value="id">{{name}}</option></select></label>
   <LocalModels v-if="local" :selected-model="state.selected==='local'?state.profiles.find(p=>p.id==='local')?.model:undefined" @selected="load"/>
   <p v-if="local" class="model-note">The model stays loaded between replies so answers start quickly, until Local AI sleep in Performance frees it. Advanced connection settings are below.</p>
   <label>Model ID<input v-model.trim="draft.model" :disabled="busy" maxlength="160" :placeholder="local?'qwen3.5:4b':'Enter a model ID available to your account'" autocomplete="off"></label>
   <label v-if="local||choice==='compatible'">{{local?'Ollama address':'API base URL'}}<input v-model.trim="draft.endpoint" :disabled="busy" type="url" autocomplete="off" placeholder="https://provider.example/v1" @input="draft.cloudConsent=false"></label>
   <template v-if="!local">
    <p class="model-note">Requests go to <strong>{{draft.endpoint}}</strong>. Your provider may charge for usage. Buzu never switches providers automatically.</p>
    <label>API key<input v-model="key" :disabled="busy||removeKey" type="password" autocomplete="new-password" spellcheck="false" :placeholder="draft.hasKey?'Saved securely · leave blank to keep':'Paste your API key'"></label>
    <label v-if="draft.hasKey" class="model-check"><input v-model="removeKey" type="checkbox" :disabled="busy">Remove saved key</label>
    <label class="model-check"><input v-model="draft.cloudConsent" type="checkbox" :disabled="busy">Allow sending my messages and this conversation's recent history to this provider.</label>
    <small>Keys are protected by your Windows account and excluded from settings export. Chat history is stored locally.</small>
   </template>
   <div class="model-actions"><button class="chat-primary" :disabled="busy" @click="save">{{busy?'Working…':'Save & use model'}}</button><button v-if="local&&state.selected==='local'" :disabled="busy" @click="probe">Check local models</button></div>
  </template>
  <p v-if="error" class="chat-error" role="alert">{{error}}</p><p v-if="notice" class="model-notice" role="status">{{notice}}</p>
 </section>
</template>

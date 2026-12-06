<script setup lang="ts">
import {onBeforeUnmount,onMounted,ref} from 'vue';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import {nativeChat} from './chatClient';
import offers from './localModels.json';
const emit=defineEmits<{selected:[]}>();
defineProps<{selectedModel?:string}>();
interface State {runtimeInstalled:boolean;runtimeBytes:number;installed:{id:string;bytes:number}[]}
interface Progress {requestId:string;stage:string;status:string;completed:number;total:number}
const state=ref<State>(),busy=ref(''),progress=ref<Progress>(),error=ref(''),notice=ref('');let requestId='',disposed=false,unlisten:UnlistenFn|undefined;
const size=(bytes:number)=>`${(bytes/1e9).toFixed(1)} GB`;
const installed=(id:string)=>state.value?.installed.find(m=>m.id===id);
async function load(){try{const value=await nativeChat.call<State>('model_status');if(!disposed)state.value=value;}catch(e){if(!disposed)error.value=String(e)}}
async function run(id:string){if(busy.value)return;requestId=crypto.randomUUID();busy.value=id;error.value='';notice.value='';progress.value=undefined;try{
 unlisten=await listen<Progress>('model-progress',e=>{if(!disposed&&e.payload.requestId===requestId)progress.value=e.payload});if(disposed)return;
 state.value=await nativeChat.call<State>(id==='runtime'?'model_runtime_install':'model_download',id==='runtime'?{requestId}:{requestId,id});if(!disposed)notice.value=id==='runtime'?'Runtime installed. Choose a model to download.':'Model downloaded and verified. Select Use model when ready.';
}catch(e){if(!disposed)error.value=String(e)}finally{unlisten?.();unlisten=undefined;requestId='';if(!disposed){busy.value='';await load();}}}
async function stop(){if(requestId)try{await nativeChat.call('chat_cancel',{requestId});}catch(e){error.value=String(e)}}
async function use(id:string){error.value='';try{await nativeChat.call('model_use',{id});notice.value='Local model selected.';emit('selected');}catch(e){error.value=String(e)}}
onMounted(load);onBeforeUnmount(()=>{disposed=true;if(requestId)void nativeChat.call('chat_cancel',{requestId}).catch(()=>{});unlisten?.();unlisten=undefined;});
</script>
<template><section class="local-models" aria-label="Download local models">
 <div class="local-models-heading"><h2>Local model library</h2><button :disabled="!!busy" @click="load">Refresh</button></div>
 <p>Your model stays on your computer. Download sizes are approximate and may change; shared layers can reduce additional download size.</p>
 <div v-if="state&&!state.runtimeInstalled" class="runtime-install"><strong>Install the local runtime first</strong><p>Ollama · about {{size(state.runtimeBytes)}} download, plus space for extraction. No background model starts on launch.</p><button :disabled="!!busy" class="chat-primary" @click="run('runtime')">Install local runtime</button></div>
 <article v-for="offer in offers" :key="offer.id" class="local-model-row"><div><strong>{{offer.label}}</strong><span v-if="offer.recommended" class="model-recommended">Recommended</span><p>{{offer.description}}</p><small>{{installed(offer.id)?`Installed · ${size(installed(offer.id)!.bytes)}`:`About ${size(offer.approximateBytes)} download`}}</small></div><div class="local-model-buttons"><button v-if="installed(offer.id)" :disabled="!!busy||selectedModel===offer.id" :aria-pressed="selectedModel===offer.id" @click="use(offer.id)">{{selectedModel===offer.id?'Selected':'Use model'}}</button><button v-else :disabled="!!busy||!state?.runtimeInstalled" @click="run(offer.id)">{{busy===offer.id?'Downloading…':'Download'}}</button></div></article>
 <div v-if="busy" class="model-download-progress" role="status"><strong>{{progress?.status||'Preparing download…'}}</strong><progress :value="progress?.total?progress.completed:undefined" :max="progress?.total||1"/><small v-if="progress?.total">{{size(progress.completed)}} / {{size(progress.total)}}</small><button @click="stop">Cancel download</button></div>
 <p v-if="error" class="chat-error" role="alert">{{error}}</p><p v-if="notice" class="model-notice" role="status">{{notice}}</p>
</section></template>

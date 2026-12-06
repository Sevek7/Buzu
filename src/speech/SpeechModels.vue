<script setup lang="ts">
import {computed,ref,watch} from 'vue';
import {speechCall,bytes} from './speechClient';
import {useSpeechLibrary} from './useSpeechLibrary';
import {activateConfig,downloadedQuants,filterModels,languageName,modelBytes,sortModels,supportedLanguages,type ModelSort} from './modelLibrary';
import SpeechModelCard from './SpeechModelCard.vue';
import './speechModels.css';
const {state,error,notice,working,load,action,isDisposed}=useSpeechLibrary();
const query=ref(''),language=ref(''),sort=ref<ModelSort>('recommended'),limit=ref(12),cancelling=ref(false);
const installed=computed(()=>state.value?.models.filter(m=>downloadedQuants(m).length)??[]);
const totalBytes=computed(()=>installed.value.reduce((sum,m)=>sum+modelBytes(m),0));
const allLanguages=computed(()=>[...new Set(state.value?.models.flatMap(supportedLanguages)??[])].sort((a,b)=>languageName(a).localeCompare(languageName(b))));
const benchmarkLanguage=computed(()=>language.value||'en');
const filtered=computed(()=>sortModels(filterModels(state.value?.models??[],query.value,language.value),sort.value,benchmarkLanguage.value,state.value?.config.model??''));
const downloaded=computed(()=>filtered.value.filter(m=>downloadedQuants(m).length));
const available=computed(()=>filtered.value.filter(m=>!downloadedQuants(m).length));
const blocked=computed(()=>working.value||!!state.value?.busy||!!state.value?.downloading);
watch([query,language,sort],()=>{limit.value=12;});
async function activate(id:string,quant:string){await action(async()=>{const latest=await speechCall<NonNullable<typeof state.value>>('speech_settings');const model=latest.models.find(m=>m.id===id);if(!model)throw Error('This model is no longer available. Refresh the list.');const config=activateConfig(latest.config,model,quant);await speechCall('speech_configure',{config,revision:latest.revision});if(!isDisposed())notice.value=`${model.name} (${quant}) is active.${config.language!==latest.config.language?' Spoken language changed to Automatic for this model.':''}`;});}
async function download(id:string,quant:string){await action(async()=>{await speechCall('speech_download',{id,quant});if(!isDisposed())notice.value='Download verified. Choose Use model when you want to record with it.';});}
async function remove(id:string,quant:string){await action(async()=>{await speechCall('speech_delete',{id,quant});if(!isDisposed())notice.value=`${quant} removed. Other downloaded sizes were kept.`;});}
async function cancel(){cancelling.value=true;try{await speechCall('speech_download_cancel');}catch(e){error.value=String(e);}finally{cancelling.value=false;}}
</script>
<template>
 <div class="speech-library" aria-label="Speech model library">
  <div class="model-library-summary">
   <span><strong>{{installed.length}}</strong> {{installed.length===1?'model downloaded':'models downloaded'}}</span>
   <span>{{bytes(totalBytes)}} in model files</span>
   <button :disabled="working" aria-label="Refresh speech models" @click="load">↻ Refresh</button>
  </div>
  <div class="model-library-filters"><label class="model-search"><span class="visually-hidden">Search speech models</span><input v-model="query" type="search" placeholder="Search models by name or language…"></label><label><span class="visually-hidden">Filter by supported language</span><select v-model="language" aria-label="Filter by supported language"><option value="">All languages</option><option v-for="code in allLanguages" :key="code" :value="code">{{languageName(code)}}</option></select></label><label><span class="visually-hidden">Sort speech models</span><select v-model="sort" aria-label="Sort speech models"><option value="recommended">Suggested first</option><option value="size">Smallest download</option><option value="accuracy">Reference accuracy</option><option value="speed">Reference CPU speed</option></select></label></div>
  <details class="model-rating-guide"><summary>About accuracy &amp; speed ratings</summary><p>These are Handy reference benchmarks, not measurements on your computer. Accuracy scores compare <strong>{{languageName(benchmarkLanguage)}}</strong> recognition using {{state?.benchmarkSource?.dataset.toUpperCase()??'FLEURS'}}. A score is an index, not the percentage of words recognized correctly. Higher is better; the error percentage below it is lower-is-better.</p><p>CPU speed uses Handy's {{state?.benchmarkSource?.machine??'reference'}} machine and transcribe.cpp {{state?.benchmarkSource?.engine??'reference engine'}}. Ratings are for each model's {{state?.benchmarkSource?.quant??'default'}} size. Other sizes and unmeasured languages show no rating. Real results depend on your device, accent and recording.</p></details>
  <p v-if="state?.busy" class="model-library-warning" role="status">Voice input is active. Finish or cancel it before changing downloads or the active model.</p>
  <p v-if="state&&!state.vadReady&&installed.length" class="model-library-warning">The shared speech detector is missing. Choose Finish setup on a downloaded model.</p>
  <div v-if="state?.downloading" class="model-library-download" role="status"><span>{{state.downloadProgress?`Downloading ${state.models.find(m=>m.id===state!.downloadProgress!.targetId)?.name??'speech model'} · ${bytes(state.downloadProgress.received)} / ${bytes(state.downloadProgress.total)}`:'A speech download is in progress.'}}</span><button :disabled="cancelling" @click="cancel">{{cancelling?'Cancelling…':'Cancel download'}}</button></div>
  <p v-if="error||state?.error" class="model-library-error" role="alert">{{error||state?.error}}</p><p v-if="notice" class="model-library-notice" role="status">{{notice}}</p>
  <template v-if="state">
   <section class="model-list-section" aria-labelledby="downloaded-models-heading"><header><h2 id="downloaded-models-heading">Downloaded models <span>{{downloaded.length}}</span></h2><small>Ready on this device</small></header><p v-if="!downloaded.length" class="model-list-empty">{{installed.length?'No downloaded models match these filters.':'No speech models downloaded yet. Choose one below to get started.'}}</p><SpeechModelCard v-for="model in downloaded" :key="model.id" :model="model" :config="state.config" :installed="true" :blocked="blocked" :language="benchmarkLanguage" :progress="state.downloadProgress" :vad-ready="state.vadReady" @activate="activate" @download="download" @remove="remove" @cancel="cancel"/></section>
   <section class="model-list-section" aria-labelledby="available-models-heading"><header><h2 id="available-models-heading">Available to download <span>{{available.length}}</span></h2><small>Downloads are optional</small></header><p v-if="!available.length" class="model-list-empty">No additional models match these filters.</p><SpeechModelCard v-for="model in available.slice(0,limit)" :key="model.id" :model="model" :config="state.config" :installed="false" :blocked="blocked" :language="benchmarkLanguage" :progress="state.downloadProgress" :vad-ready="state.vadReady" @activate="activate" @download="download" @remove="remove" @cancel="cancel"/><button v-if="available.length>limit" class="model-show-more" @click="limit+=12">Show {{Math.min(12,available.length-limit)}} more models <span>{{limit}} of {{available.length}} shown</span></button></section>
   <p class="model-library-footnote">{{state.vadReady?`Shared speech detector: ${bytes(state.vadBytes??1241056)}. `:''}}Models load only when you record and unload when finished. Manage microphone and shortcut settings in Voice &amp; Audio.</p>
  </template><p v-else-if="!error" role="status" class="model-list-empty">Loading your speech models…</p>
 </div>
</template>

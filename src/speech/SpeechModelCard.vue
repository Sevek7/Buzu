<script setup lang="ts">
import {computed,ref,watch} from 'vue';
import {bytes,type SpeechConfig,type SpeechModel,type SpeechProgress} from './speechClient';
import {downloadedQuants,languageName,modelBytes,preferredQuant,quantLabel,quantOrder,reference,supportedLanguages} from './modelLibrary';
const props=defineProps<{model:SpeechModel;config:SpeechConfig;installed:boolean;blocked:boolean;language:string;progress?:SpeechProgress|null;vadReady:boolean}>();
const emit=defineEmits<{activate:[id:string,quant:string];download:[id:string,quant:string];remove:[id:string,quant:string];cancel:[]}>();
const selected=ref(preferredQuant(props.model,props.config,props.installed));
const other=ref(preferredQuant(props.model,props.config,false));
const removePending=ref(false),details=ref(false);
const downloaded=computed(()=>downloadedQuants(props.model));
const choices=computed(()=>quantOrder(props.model).filter(q=>props.model.files[q]!.installed===props.installed));
const available=computed(()=>quantOrder(props.model).filter(q=>!props.model.files[q]!.installed));
watch(()=>choices.value.join('|'),()=>{if(!choices.value.includes(selected.value))selected.value=preferredQuant(props.model,props.config,props.installed);removePending.value=false;});
watch(()=>available.value.join('|'),()=>{if(!available.value.includes(other.value))other.value=preferredQuant(props.model,props.config,false);});
const active=computed(()=>props.config.model===props.model.id);
const activeReady=computed(()=>active.value&&props.model.files[props.config.quant]?.installed&&props.vadReady);
const inUse=computed(()=>active.value&&props.config.quant===selected.value);
const stats=computed(()=>reference(props.model,props.language,selected.value));
const langs=computed(()=>supportedLanguages(props.model).sort((a,b)=>{const rank=(s:string)=>s==='en'?0:s==='ar'?1:2;return rank(a)-rank(b)||languageName(a).localeCompare(languageName(b));}));
const progressHere=computed(()=>props.progress?.targetId===props.model.id?props.progress:null);
const percent=computed(()=>progressHere.value?Math.min(100,Math.round(progressHere.value.received/progressHere.value.total*100)):0);
const description=computed(()=>props.model.description.replace(/\blive\b/ig,'').replace(/\s+/g,' ').trim()||`${props.model.family} speech recognition model.`);
</script>
<template>
 <article class="model-card" :class="{'model-card-active':activeReady}" :aria-label="model.name" :data-model-id="model.id">
  <div class="model-card-main">
   <div class="model-card-title"><h3>{{model.name}}</h3><span v-if="activeReady" class="model-badge model-badge-active">✓ Active · {{config.quant}}</span><span v-else-if="active" class="model-badge">Selected · {{model.files[config.quant]?.installed?'setup needed':'download needed'}}</span><span v-else-if="model.id==='whisper-small'" class="model-badge">Starter choice</span></div>
   <p class="model-card-description">{{description}}</p>
   <div class="model-card-languages"><span v-if="langs.length===1">{{languageName(langs[0]!)}} only</span><template v-else><span v-for="code in langs.slice(0,2)" :key="code">{{languageName(code)}}</span><button class="model-language-more" :aria-expanded="details" @click="details=!details">{{langs.length>2?`+${langs.length-2} languages`:'Language details'}}</button></template></div>
  </div>
  <div class="model-card-scores" :aria-label="`Handy reference scores for ${model.name}`">
   <div class="model-score"><span>Accuracy score <small>({{languageName(language)}})</small></span><div><meter v-if="stats.accuracy!==undefined" min="0" max="100" :value="stats.accuracy" :aria-label="`Accuracy score in ${languageName(language)}, not a percentage of correct words`"/><span v-else class="model-empty-meter"/><strong>{{stats.accuracy!==undefined?`${stats.accuracy}/100`:'—'}}</strong></div><small>{{stats.error!==undefined?`${stats.error.toFixed(2)}% benchmark error`:'No measurement for this language / size'}}</small></div>
   <div class="model-score"><span>CPU speed score</span><div><meter v-if="stats.speed!==undefined" min="0" max="100" :value="stats.speed" aria-label="CPU speed score on Handy's reference machine"/><span v-else class="model-empty-meter"/><strong>{{stats.speed!==undefined?`${stats.speed}/100`:'—'}}</strong></div><small>{{stats.cpuSpeed!==undefined?`${stats.cpuSpeed.toFixed(2)}× realtime · reference CPU`:'No CPU measurement for this size'}}</small></div>
  </div>
  <div class="model-card-footer">
   <label class="model-size"><span class="visually-hidden">{{model.name}} {{installed?'downloaded size':'download size'}}</span><select v-if="choices.length>1" v-model="selected" :disabled="blocked" :aria-label="`${model.name} model size`" @change="removePending=false"><option v-for="q in choices" :key="q" :value="q">{{q}} · {{quantLabel(q)}} · {{bytes(model.files[q]!.size)}}</option></select><span v-else>{{selected}} · {{bytes(model.files[selected]?.size??0)}}</span></label>
   <span v-if="installed" class="model-disk-note">Downloaded{{downloaded.length>1?` · ${downloaded.length} sizes / ${bytes(modelBytes(model))}`:''}}</span><span v-else class="model-disk-note">Not downloaded</span>
   <div class="model-card-actions"><button class="model-info-button" :aria-expanded="details" :aria-label="`Details for ${model.name}`" @click="details=!details">Details</button><template v-if="installed"><button v-if="vadReady" :class="{'model-use-button':!inUse}" :disabled="blocked||inUse" @click="emit('activate',model.id,selected)">{{inUse?'In use':'Use model'}}</button><button v-else class="model-use-button" :disabled="blocked" @click="emit('download',model.id,selected)">Finish setup</button><button class="model-delete-button" :disabled="blocked" :aria-label="`Delete ${model.name} ${selected}`" @click="removePending=!removePending">Delete</button></template><button v-else class="model-use-button" :disabled="blocked" @click="emit('download',model.id,selected)">Download · {{bytes(model.files[selected]?.size??0)}}</button></div>
  </div>
  <div v-if="progressHere" class="model-card-progress" role="status"><div><span>{{progressHere.id==='silero-vad-v6.2'?'Downloading shared speech detector':`Downloading ${progressHere.targetQuant}`}} · {{percent}}%</span><button @click="emit('cancel')">Cancel download</button></div><progress :value="progressHere.received" :max="progressHere.total"/></div>
  <div v-if="removePending" class="model-delete-confirm" role="group" :aria-label="`Confirm deletion of ${model.name}`"><p>Delete {{selected}} and free {{bytes(model.files[selected]?.size??0)}}?{{inUse?' This is the active size; choose another downloaded model before recording again.':''}}</p><div><button :disabled="blocked" @click="removePending=false;emit('remove',model.id,selected)">Confirm delete</button><button @click="removePending=false">Keep model</button></div></div>
  <div v-if="details" class="model-card-details">
   <h4>Supported languages · {{langs.length}}</h4><p class="model-all-languages">{{langs.map(languageName).join(', ')}}</p>
   <dl><div><dt>Model family</dt><dd>{{model.family}}</dd></div><div><dt>License</dt><dd>{{model.license}}</dd></div><div><dt>Repository</dt><dd>{{model.repository}}</dd></div><div><dt>Reference precision</dt><dd>{{model.benchmarks?.quant??'Not measured'}}</dd></div></dl>
   <p v-if="model.capabilities?.streaming" class="model-capability-note">This model supports streaming. Buzu currently transcribes after you finish recording.</p>
   <div v-if="installed&&available.length" class="model-other-sizes"><h4>Get another size</h4><p>Downloaded sizes stay available until you delete them. Smaller files can trade recognition quality for space.</p><label><span class="visually-hidden">Another size for {{model.name}}</span><select v-model="other" :disabled="blocked" :aria-label="`Another size for ${model.name}`"><option v-for="q in available" :key="q" :value="q">{{q}} · {{quantLabel(q)}} · {{bytes(model.files[q]!.size)}}</option></select></label><button :disabled="blocked" @click="emit('download',model.id,other)">Download this size</button></div>
  </div>
 </article>
</template>

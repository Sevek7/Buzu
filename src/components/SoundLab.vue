<script setup lang="ts">
import {computed,onBeforeUnmount,onMounted,ref,shallowRef} from 'vue';
import ThemeToggle from './ThemeToggle.vue';
import SoundControls from './SoundControls.vue';
import {SoundEngine,type PlaybackState} from '../audio/SoundEngine';
import {voiceIds,originalSoundIds,expressionSoundIds,soundEffectIds,parameterSpecs,type SoundParameters,type SoundPatch,type VoiceId,type SoundId,type SoundEffectId} from '../audio/AudioTypes';
import {soundEffects} from '../audio/SoundEffects';
import {voiceIdentities,soundPresets,felineSoundDescriptions,creatureSoundDescriptions} from '../audio/SoundPresets';
import {createSoundPatch,variationLabels} from '../audio/SoundVariations';
import {encodeWav,parsePatch,serializePatch} from '../audio/AudioExport';
import type {AudioStats} from '../audio/SoundSynthesizer';
const engine=new SoundEngine(),patch=ref(createSoundPatch('happyChirp','woodBongoBounce')),playback=ref<PlaybackState>('idle'),message=ref('M is unchanged. M2 adds playful double taps, rounder attacks and a soft humming finish.'),error=ref('');
const comparisonVoices:readonly VoiceId[]=['woodBongo','woodBongoBounce'];
const showOtherVoices=ref(false),visibleVoiceIds=computed(()=>showOtherVoices.value?voiceIds:comparisonVoices);
const libraryGroups=[{label:'مشاعر جديدة',ids:expressionSoundIds},{label:'Little expressions',ids:originalSoundIds}];
const masterVolume=ref(.35),muted=ref(false),loop=ref(false),busy=ref(false),dirty=ref(true),name=ref(''),saved=ref<SoundPatch[]>([]),stats=shallowRef<AudioStats|null>(null);
const canvas=ref<HTMLCanvasElement>(),importInput=ref<HTMLInputElement>();
const selectedVoice=computed(()=>voiceIdentities[patch.value.voice]);
const selectedSound=computed(()=>({...soundPresets[patch.value.sound],description:selectedVoice.value.creature?creatureSoundDescriptions[patch.value.sound]:patch.value.voice==='kittenMew'&&patch.value.sound==='happyChirp'?'نونوة فرحانة واحدة متصلة، بتفتح تدريجيًا وتقفل بنعومة.':selectedVoice.value.feline?felineSoundDescriptions[patch.value.sound]:soundPresets[patch.value.sound].description}));
const variationLabel=computed(()=>variationLabels[patch.value.variation%3]);
const peakDb=computed(()=>stats.value&&stats.value.peak>0?`${(20*Math.log10(stats.value.peak)).toFixed(1)} dBFS`:'—');
let frame:number|null=null,observer:ResizeObserver|null=null,wave:Float32Array|null=null;
function draw(){
  const el=canvas.value;if(!el)return;const box=el.getBoundingClientRect(),ratio=Math.min(2,devicePixelRatio||1),width=Math.max(1,Math.round(box.width*ratio)),height=Math.max(1,Math.round(box.height*ratio));
  if(el.width!==width||el.height!==height){el.width=width;el.height=height;}const ctx=el.getContext('2d');if(!ctx)return;ctx.clearRect(0,0,width,height);
  const dark=document.documentElement.dataset.theme==='dark';ctx.strokeStyle=dark?'#55465f':'#e7ddea';ctx.lineWidth=1;
  for(let i=1;i<8;i++){const x=width*i/8;ctx.beginPath();ctx.moveTo(x,14*ratio);ctx.lineTo(x,height-14*ratio);ctx.stroke();}
  ctx.beginPath();ctx.moveTo(0,height/2);ctx.lineTo(width,height/2);ctx.stroke();
  if(wave){ctx.beginPath();for(let i=0;i<wave.length/2;i++){const x=i/(wave.length/2-1)*width,y=height/2-wave[i*2]*height*.39;i?ctx.lineTo(x,y):ctx.moveTo(x,y);}for(let i=wave.length/2-1;i>=0;i--)ctx.lineTo(i/(wave.length/2-1)*width,height/2-wave[i*2+1]*height*.39);ctx.closePath();ctx.fillStyle=dirty.value?(dark?'#766980':'#ccbdd7'):(dark?'#bf9de8':'#9a6dbd');ctx.fill();}
  if(playback.value==='playing'){const x=engine.getProgress()*width;ctx.fillStyle=dark?'#f3e5ff':'#70448e';ctx.fillRect(x,6*ratio,2*ratio,height-12*ratio);}
}
function animate(){draw();frame=playback.value==='playing'?requestAnimationFrame(animate):null;}
function stopDrawing(){if(frame!==null)cancelAnimationFrame(frame);frame=null;draw();}
engine.onState=(state,detail)=>{playback.value=state;if(detail)error.value=detail;if(state==='playing'){if(frame===null)animate();}else stopDrawing();};
engine.onBuffer=(buffer,data)=>{stats.value=data;dirty.value=false;const samples=buffer.getChannelData(0),points=360;wave=new Float32Array(points*2);for(let i=0;i<points;i++){let low=0,high=0;for(let j=Math.floor(i*samples.length/points);j<Math.floor((i+1)*samples.length/points);j++){low=Math.min(low,samples[j]);high=Math.max(high,samples[j]);}wave[i*2]=high*3.3;wave[i*2+1]=low*3.3;}draw();};
function stop(){engine.stopAll();loop.value=false;engine.setLoop(false);}
function changed(){engine.stopAll();error.value='';dirty.value=true;stats.value=null;draw();}
function keepEffect(next:SoundPatch):SoundPatch{return patch.value.effect?{...next,effect:patch.value.effect}:next;}
function chooseSound(sound:SoundId){patch.value=keepEffect(createSoundPatch(sound,patch.value.voice,patch.value.seed,patch.value.variation));name.value='';changed();}
function chooseVoice(voice:VoiceId){patch.value=keepEffect(createSoundPatch(patch.value.sound,voice,patch.value.seed,patch.value.variation));name.value='';changed();}
async function play(){error.value='';await engine.play(patch.value);}
async function auditionEffect(effect:SoundEffectId){patch.value={...patch.value,effect};changed();message.value=`مقارنة: ${soundEffects[effect].label} — نفس الصوت والإعدادات.`;await play();}
async function audition(voice:VoiceId){chooseVoice(voice);await play();}
async function auditionSound(sound:SoundId){chooseSound(sound);await play();}
function edit(key:keyof SoundParameters,value:number){const spec=parameterSpecs.find(s=>s.key===key)!;if(!Number.isFinite(value))return;patch.value={...patch.value,parameters:{...patch.value.parameters,[key]:Math.max(spec.min,Math.min(spec.max,value))}};changed();}
function variation(delta:number){patch.value=keepEffect(createSoundPatch(patch.value.sound,patch.value.voice,patch.value.seed,Math.max(0,Math.min(9999,patch.value.variation+delta))));name.value='';changed();}
function generate(){const seed=new Uint32Array(1);crypto.getRandomValues(seed);patch.value=keepEffect(createSoundPatch(patch.value.sound,patch.value.voice,seed[0],(patch.value.variation+1)%10000));name.value='';changed();}
function reset(){patch.value=createSoundPatch(patch.value.sound,patch.value.voice);name.value='';changed();message.value='Factory preset restored.';}
function volume(value:number){masterVolume.value=value;engine.setVolume(value);}
function toggleMute(){muted.value=!muted.value;muted.value?engine.mute():engine.unmute();}
function setLoop(value:boolean){loop.value=value;engine.setLoop(value);}
function setSeed(event:Event){const value=Number((event.target as HTMLInputElement).value);if(!Number.isInteger(value)||value<0||value>0xffffffff){error.value='Use a seed from 0 to 4294967295.';return;}patch.value=keepEffect(createSoundPatch(patch.value.sound,patch.value.voice,value,patch.value.variation));changed();}
function save(){
  const title=(name.value||patch.value.name).trim();if(!title||title.length>64){error.value='Choose a name with 1–64 characters.';return;}
  if(saved.value.some(p=>p.name.toLowerCase()===title.toLowerCase())){error.value='That name is already saved. Choose a different name.';return;}
  if(saved.value.length>=32){error.value='The shelf holds 32 variations. Export JSON to keep more.';return;}
  const next=[...saved.value,parsePatch(serializePatch({...patch.value,name:title}))];
  try{localStorage.setItem('buzu-sound-variations-v1',JSON.stringify(next));saved.value=next;message.value=`Saved “${title}” in this browser.`;error.value='';}catch{error.value='Browser storage is unavailable. Export JSON to keep this variation.';}
}
function loadSaved(event:Event){const index=Number((event.target as HTMLSelectElement).value);if(!Number.isInteger(index)||!saved.value[index])return;patch.value=parsePatch(serializePatch(saved.value[index]));name.value=patch.value.name;changed();message.value=`Loaded “${patch.value.name}”.`;}
function download(bytes:BlobPart,type:string,extension:string,snapshot:SoundPatch=patch.value){const url=URL.createObjectURL(new Blob([bytes],{type})),a=document.createElement('a');a.href=url;a.download=`buzu-${snapshot.sound}-${snapshot.voice}-v${snapshot.variation}-${snapshot.seed}${snapshot.effect&&snapshot.effect!=='none'?`-fx-${snapshot.effect}`:''}.${extension}`;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000);}
function exportJson(){try{download(serializePatch({...patch.value,name:name.value.trim()||patch.value.name}),'application/json','json');message.value='Preset JSON exported.';error.value='';}catch(e){error.value=(e as Error).message;}}
async function exportWav(){busy.value=true;error.value='';try{const snapshot=parsePatch(serializePatch(patch.value)),buffer=await engine.render(snapshot);download(encodeWav(buffer),'audio/wav','wav',snapshot);message.value='Stereo PCM16 WAV exported at 48 kHz.';}catch(e){error.value=(e as Error).message;}finally{busy.value=false;}}
async function importJson(event:Event){const input=event.target as HTMLInputElement,file=input.files?.[0];if(!file)return;try{if(file.size>65536)throw Error('Preset files must be smaller than 64 KB.');const valid=parsePatch(await file.text());patch.value=valid;name.value=valid.name;changed();message.value=`Imported “${valid.name}”.`;}catch(e){error.value=(e as Error).message;}finally{input.value='';}}
const leaving=()=>{if(document.hidden)stop();};
onMounted(()=>{try{const rows:unknown=JSON.parse(localStorage.getItem('buzu-sound-variations-v1')??'[]');if(Array.isArray(rows))saved.value=rows.slice(0,32).flatMap(row=>{try{return [parsePatch(JSON.stringify(row))];}catch{return [];}});}catch{}observer=new ResizeObserver(draw);if(canvas.value)observer.observe(canvas.value);document.addEventListener('visibilitychange',leaving);draw();});
onBeforeUnmount(()=>{stopDrawing();observer?.disconnect();document.removeEventListener('visibilitychange',leaving);engine.onState=undefined;engine.onBuffer=undefined;void engine.destroy();});
</script>
<template>
  <div class="sound-lab">
    <header class="topbar lab-topbar"><a class="brand" href="#" aria-label="Return to Motion Studio"><span class="brand-name">Buzu<span class="brand-period">.</span></span><span class="brand-caption">Sound Lab</span></a><div class="topbar-actions"><a class="controls-toggle lab-back" href="#">Motion Studio</a><ThemeToggle/></div></header>
    <main class="lab-main">
      <div class="lab-intro"><div><h1>Bongo, with a little bounce.</h1><p dir="auto">M keeps its warm wooden voice. M2 adds a playful rhythm and a soft humming finish.</p></div><span class="candidate-note">Original M + new M2</span></div>
      <button class="controls-toggle voice-archive-toggle" :aria-expanded="showOtherVoices" @click="showOtherVoices=!showOtherVoices">{{showOtherVoices?'إخفاء التجارب القديمة':'كل الأصوات السابقة'}}</button>
      <section class="voice-candidates" :class="{'voice-comparison':!showOtherVoices}" aria-label="Voice identity candidates">
        <article v-for="voice in visibleVoiceIds" :key="voice" class="voice-candidate" :class="[`voice-${voice}`,{selected:patch.voice===voice}]"><button class="voice-select" :aria-pressed="patch.voice===voice" :aria-label="`Select ${voiceIdentities[voice].label}`" @click="chooseVoice(voice)"><span class="voice-letter">{{voiceIdentities[voice].letter}}</span><span><strong>{{voiceIdentities[voice].label}}</strong><small dir="auto">{{voiceIdentities[voice].description}}</small></span></button><button class="audition-voice" :aria-label="`Audition ${voiceIdentities[voice].letter}: ${voiceIdentities[voice].label}`" @click="audition(voice)">Hear {{voiceIdentities[voice].letter}} <span aria-hidden="true">▷</span></button></article>
      </section>
      <div class="lab-workspace">
        <aside class="sound-bank" aria-label="Sound library"><section v-for="group in libraryGroups" :key="group.label" class="sound-bank-group"><h2>{{group.label}}</h2><div v-for="sound in group.ids" :key="sound" class="sound-row" :class="{selected:patch.sound===sound}"><button class="sound-select" :aria-pressed="patch.sound===sound" @click="chooseSound(sound)"><strong>{{soundPresets[sound].label}}</strong><small>{{Math.round(soundPresets[sound].duration*1000)}} ms · original</small></button><button class="sound-audition" :aria-label="`Play ${soundPresets[sound].label}`" @click="auditionSound(sound)">▷</button></div></section></aside>
        <section class="sound-desk" aria-label="Sound preview and variations">
          <div class="now-heading"><div><span class="current-voice">{{selectedVoice.letter}} · {{selectedVoice.label}}</span><h2>{{selectedSound.label}}</h2><p dir="auto">{{selectedSound.description}}</p></div><span class="patch-state">{{dirty?'Ready to shape':'Rendered preview'}}</span></div>
          <details class="effect-panel" aria-label="Sound effect comparison"><summary>تلوين الصوت (اختياري) · {{soundEffects[patch.effect??'none'].label}}</summary><p>تغييرات على نبرة الصوت، منفصلة عن اختيار المشاعر.</p><div class="effect-options"><button v-for="effect in soundEffectIds" :key="effect" :aria-pressed="(patch.effect??'none')===effect" :aria-label="`Preview effect: ${soundEffects[effect].label}`" @click="auditionEffect(effect)"><strong>{{soundEffects[effect].label}}</strong><small>{{soundEffects[effect].description}}</small></button></div></details>
          <div class="waveform-frame"><canvas ref="canvas" class="sound-waveform" role="img" aria-label="Audio waveform with playback position"/><div class="waveform-caption"><span>{{Math.round(patch.parameters.duration*1000)}} ms gesture</span><span class="sound-meter" :data-peak="stats?.peak" :data-rms="stats?.rms">Peak {{peakDb}}</span><span>{{playback==='playing'?'Playing':playback==='preparing'?'Preparing…':'Preview'}}</span></div></div>
          <div class="sound-transport"><button class="sound-play" :disabled="playback==='preparing'" @click="play">{{playback==='preparing'?'Preparing…':'▶ Play'}}</button><button @click="stop">■ Stop</button><button :disabled="!engine.lastBuffer" @click="play">Replay</button><label class="loop-toggle"><input type="checkbox" aria-label="Loop Preview" :checked="loop" @change="setLoop(($event.target as HTMLInputElement).checked)"/>Loop preview</label></div>
          <div class="master-row"><label for="sound-master">Master volume <output>{{Math.round(masterVolume*100)}}%</output></label><input id="sound-master" aria-label="Master volume" type="range" min="0" max="1" step=".01" :value="masterVolume" @input="volume(Number(($event.target as HTMLInputElement).value))"/><button :aria-pressed="muted" @click="toggleMute">{{muted?'Unmute':'Mute'}}</button></div>
          <section class="variation-panel" aria-label="Variation controls"><div class="variation-heading"><h3>Same creature, another take.</h3><span>{{variationLabel}} · {{patch.variation+1}}</span></div><div class="variation-buttons"><button :disabled="patch.variation===0" @click="variation(-1)">Previous variation</button><button @click="generate">Generate variation</button><button :disabled="patch.variation===9999" @click="variation(1)">Next variation</button></div><div class="seed-row"><label>Seed <input type="number" aria-label="Variation seed" min="0" max="4294967295" step="1" :value="patch.seed" @change="setSeed"/></label><button @click="reset">Reset to preset</button></div></section>
          <section class="save-panel" aria-label="Preset management"><label for="variation-name">Keep this take</label><div class="save-row"><input id="variation-name" v-model="name" aria-label="Variation name" maxlength="64" :placeholder="patch.name"/><button @click="save">Save current variation</button></div><select aria-label="Saved variations" value="" :disabled="!saved.length" @change="loadSaved"><option value="" disabled>Saved variations ({{saved.length}}/32)</option><option v-for="(row,index) in saved" :key="row.name" :value="index">{{row.name}}</option></select><div class="export-row"><button @click="exportJson">Export preset JSON</button><button @click="importInput?.click()">Import preset JSON</button><button :disabled="busy" @click="exportWav">{{busy?'Rendering WAV…':'Export WAV'}}</button><input ref="importInput" class="file-input" type="file" accept=".json,application/json" aria-label="Import preset file" @change="importJson"/></div></section>
          <p v-if="error" class="lab-error" role="alert">{{error}}</p><p v-else class="lab-message" role="status">{{message}}</p>
          <p class="lab-footnote">Preview starts only when you press Play or Hear. Leaving the lab stops playback. Sounds stay separate from animations in this phase.</p>
        </section>
        <SoundControls :parameters="patch.parameters" @edit="edit"/>
      </div>
    </main>
  </div>
</template>






<script setup lang="ts">
import {ref,watch} from 'vue';
import {emotionSet02Names,emotionSet03Names,isEmotionName,type EmotionName} from '../character/characterTypes';
import {behaviors} from '../animation/AnimationStateMachine';
import type {AnimationStatus} from '../animation/AnimationController';
const props=defineProps<{status:AnimationStatus}>();
const emit=defineEmits<{reaction:[name:EmotionName,intensity:number];hold:[name:EmotionName,intensity:number];clear:[]}>();
const mode=ref<'once'|'hold'>('once'),intensity=ref(1);
watch(()=>props.status.emotionIntensity,value=>{if(mode.value==='hold'&&props.status.emotion)intensity.value=value;});
function changeMode(){if(mode.value==='hold'&&props.status.emotion)intensity.value=props.status.emotionIntensity;}
function choose(name:EmotionName){if(mode.value==='hold')emit('hold',name,intensity.value);else emit('reaction',name,intensity.value);}
function changeIntensity(event:Event){intensity.value=Number((event.target as HTMLInputElement).value);if(mode.value==='hold'&&props.status.emotion)emit('hold',props.status.emotion,intensity.value);}
</script>
<template>
  <section class="emotion-panel" aria-label="Expression Set 02" :data-emotion="status.emotion??'neutral'">
    <h3 class="motion-group-heading expressions-heading">Expression Set 02</h3>
    <label class="emotion-mode"><span>Playback</span><select v-model="mode" aria-label="Emotion playback" :disabled="status.paused||status.dragging" @change="changeMode"><option value="once">Play once</option><option value="hold">Hold</option></select></label>
    <div class="expressions emotion-buttons" role="group" aria-label="Expression Set 02 emotions">
      <button v-for="name in emotionSet02Names" :key="name" :disabled="status.paused||status.dragging" :aria-pressed="mode==='hold'?status.emotion===name:status.animation===name" @click="choose(name)">{{behaviors[name].label}}</button>
    </div>
    <h3 class="motion-group-heading expressions-heading">Expression Set 03 <small>٩ مشاعر جديدة</small></h3>
    <div class="expressions emotion-buttons" role="group" aria-label="Expression Set 03 emotions">
      <button v-for="name in emotionSet03Names" :key="name" :disabled="status.paused||status.dragging" :aria-pressed="mode==='hold'?status.emotion===name:status.animation===name" @click="choose(name)">{{behaviors[name].label}}</button>
    </div>
    <label class="speed-row" for="emotion-intensity"><span>Emotion intensity</span><output>{{Math.round(intensity*100)}}%</output></label>
    <input id="emotion-intensity" aria-label="Emotion intensity" class="speed-slider" type="range" min="0" max="1" step="0.05" :value="intensity" :disabled="status.paused||status.dragging" @input="changeIntensity"/>
    <div class="emotion-footer"><span role="status" aria-label="Current emotional state">{{status.emotion?behaviors[status.emotion].label:isEmotionName(status.animation)?behaviors[status.animation].label:'Neutral'}}{{status.emotion?(status.emotionSuspended?' · interrupted':' · held'):''}}{{status.emotion?' · '+Math.round(status.emotionIntensity*100)+'%':''}}</span><button :disabled="!status.emotion||status.paused" @click="emit('clear')">Clear emotion</button></div>
  </section>
</template>
<style scoped>
.emotion-panel{margin-top:15px;padding-top:2px;border-top:1px solid #eee4f2}
.emotion-mode{display:flex;align-items:center;justify-content:space-between;gap:12px;margin:0 0 9px;color:#9985a8;font-size:10px}
.emotion-mode select{border:1px solid #e5d9ec;border-radius:7px;background:#fffdff;color:#856592;padding:5px;font:inherit}
.emotion-buttons{grid-template-columns:repeat(3,1fr);margin-bottom:12px}
.emotion-buttons button{padding:9px 3px;text-align:center;font-size:10px}
.emotion-footer{display:flex;align-items:center;justify-content:space-between;gap:5px;font-size:10px;color:#9985a8;margin-top:5px}
.emotion-footer button{border:0;background:none;padding:4px;color:#8a6b9b;font-size:10px}
</style>

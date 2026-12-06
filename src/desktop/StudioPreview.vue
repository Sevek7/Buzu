<script setup lang="ts">
import {onBeforeUnmount,onMounted,ref,watch} from 'vue';
import FlameRenderer from '../flame/FlameRenderer.vue';
import {FlameRig} from '../flame/FlameRig';
import {AnimationController,type FrameRateLimit} from '../animation/AnimationController';
import {FlameExpressionPlayback} from '../flame/FlameExpressionPlayback';
import type {FlameExpression} from '../flame/flameDesign';
import type {FlameOutfit} from '../flame/flameOutfit';
import type {AccessoryChoice} from '../flame/flameAccessories';
import {configureFlameTracking} from '../flame/flameTracking';
// An authoring preview, not an assistant: reuse the actual rig/playback without
// constructing a voice player, fetching audio or relaying frames over IPC.
const props=defineProps<{outfit:FlameOutfit;accessory?:AccessoryChoice;color?:string;view:number;headOnly:boolean;expression:FlameExpression;request:number;fps:FrameRateLimit;paused:boolean;idleMotion:boolean;reducedMotion:boolean}>();
const art=ref<InstanceType<typeof FlameRenderer>>(),area=ref<HTMLElement>();
let controller:AnimationController|undefined,rig:FlameRig|undefined,playback:FlameExpressionPlayback|undefined,observer:IntersectionObserver|undefined;
let inView=true,lastPaused:boolean|undefined;
function lifecycle(){const paused=props.paused||!inView;if(controller&&lastPaused!==paused){lastPaused=paused;paused?controller.pause():controller.resume();}}
function play(){playback?.play(props.expression,props.request,false,1,.6);}
onMounted(()=>{
 const svg=art.value?.svg;if(!svg)throw Error('Studio preview did not mount.');
 svg.setAttribute('aria-label','Live Buzu outfit and expression preview');
 rig=new FlameRig(svg);
 controller=new AnimationController(state=>{playback?.update();rig?.render(state,props.fps===15?.1:.05);});
 playback=new FlameExpressionPlayback(controller,rig,()=>{});
 rig.setOutfit(props.outfit);rig.setAccessories(props.accessory);rig.setOutfitColor(props.outfit,props.color??null);rig.setBodyVisible(!props.headOnly);rig.setView(props.view,true);
 controller.setBodyVisible(!props.headOnly);controller.setIdleBodyMotion(props.idleMotion);controller.setFrameRateLimit(props.fps);controller.setReducedMotion(props.reducedMotion?true:null);configureFlameTracking(controller,'off');
 controller.start();play();lifecycle();
 if(area.value){observer=new IntersectionObserver(entries=>{inView=entries[0]?.isIntersecting??false;lifecycle();});observer.observe(area.value);}
});
watch(()=>props.accessory,value=>rig?.setAccessories(value));
watch(()=>[props.expression,props.request],play);
watch(()=>[props.outfit,props.color],()=>{rig?.setOutfit(props.outfit);rig?.setOutfitColor(props.outfit,props.color??null);});
watch(()=>props.view,value=>rig?.setView(value,controller?.paused));
watch(()=>props.headOnly,value=>{controller?.setBodyVisible(!value);rig?.setBodyVisible(!value);});
watch(()=>props.fps,value=>controller?.setFrameRateLimit(value));
watch(()=>props.idleMotion,value=>controller?.setIdleBodyMotion(value));
watch(()=>props.reducedMotion,value=>controller?.setReducedMotion(value?true:null));
watch(()=>props.paused,lifecycle);
onBeforeUnmount(()=>{observer?.disconnect();playback?.cancel();controller?.destroy();});
</script>
<template><div ref="area" class="studio-preview-art" :class="{'preview-head-only':headOnly}"><FlameRenderer ref="art"/></div></template>
<style scoped>.studio-preview-art{width:100%;height:340px;display:grid;place-items:center}.studio-preview-art :deep(svg){display:block;width:225px;height:100%;overflow:visible}.studio-preview-art.preview-head-only :deep(svg){width:230px;height:240px}@media(max-width:1000px){.studio-preview-art{height:210px}.studio-preview-art :deep(svg){width:150px}.studio-preview-art.preview-head-only :deep(svg){width:160px;height:175px}}</style>

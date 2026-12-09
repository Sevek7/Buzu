<script setup lang="ts">
import {onMounted,onBeforeUnmount,ref,watch} from 'vue';
import {FlameVoicePlayer,type VoiceStatus} from '../audio/FlameVoicePlayer';
import FlameRenderer from './FlameRenderer.vue';
import {FlameRig} from './FlameRig';
import type {BehaviorName} from '../character/characterTypes';
import type {FlameExpression} from './flameDesign';
import type {FlameOutfit} from './flameOutfit';
import type {AccessoryChoice} from './flameAccessories';
import {AnimationController,type AnimationStatus,type FrameRateLimit} from '../animation/AnimationController';
import {FlameExpressionPlayback} from './FlameExpressionPlayback';
import type {FlameArmJoints} from './flameArms';
import {configureFlameTracking,type FlameTrackingMode} from './flameTracking';
import {attachFlameInteractions} from '../interactions/attachFlameInteractions';
import type {InteractionReaction} from '../interactions/BuzuInteractionEngine';
import {FlameSuspension} from './FlameSuspension';
import type {ConversationCue} from '../chat/conversationActing';
import type {Mood} from '../character/characterTypes';
const props=defineProps<{view:number;outfit:FlameOutfit;outfitColor?:string;accessory?:AccessoryChoice;cinemaGlasses?:boolean;nativeDrag?:boolean;voiceEnabled?:boolean;voiceVolume?:number;bodyVisible:boolean;idleBodyMotion?:boolean;listeningToMusic?:boolean;frameRate?:FrameRateLimit;expression:FlameExpression;expressionRequest:number;trackingMode:FlameTrackingMode;pointerSource?:'window'|'desktop';flameStrength:number;approachProfile?:'quiet'|'balanced'|'playful';reducedMotion?:boolean;restingMood?:Mood;accessibleLabel?:string;speechLevel?:()=>number|null}>();
const emit=defineEmits<{ready:[AnimationController];status:[AnimationStatus];expressionComplete:[request:number];voiceStatus:[status:VoiceStatus];interaction:[name:FlameExpression|null];nativeDrag:[]}>();
const artwork=ref<InstanceType<typeof FlameRenderer>>(),area=ref<HTMLElement>();
let controller:AnimationController|undefined,rig:FlameRig|undefined,playback:FlameExpressionPlayback|undefined,voice:FlameVoicePlayer|undefined;
let interactions:ReturnType<typeof attachFlameInteractions>|undefined,interactionRequest=0,dizzyStarted=0;
const suspension=new FlameSuspension();
let conversationOwned=false,conversationRequest=1_000_000,moodRequest=3_000_000;
// Resting mood (time/battery) only shades the idle state; any performance,
// drag or conversation owns the character until it returns to idle.
const restingIdle=()=>!conversationOwned&&!playback?.isPlaying&&!voice?.currentCue&&!controller?.isDragging&&controller?.machine.current==='idle';
function rest(){if(props.restingMood!==undefined&&controller&&restingIdle())controller.setMood(props.restingMood);}
const canNodToMusic=()=>!conversationOwned&&!playback?.isPlaying&&!voice?.currentCue;

function expression(){
 conversationOwned=false;
 if(!controller)return;
 interactions?.interrupt();emit('interaction',null);
 suspension.reset();
 const cue=props.voiceEnabled!==false?voice?.select(props.expression)??null:null;
 playback?.play(props.expression,props.expressionRequest,cue??false);voice?.play(props.expression,controller.elapsedSeconds,cue);
}
function react(reaction:InteractionReaction,held:boolean){
 conversationOwned=false;
 if(!controller||!rig||!playback||!voice)return;
 if(!held)suspension.reset();
 const request=--interactionRequest,selected=props.voiceEnabled!==false&&reaction.speak?voice.select(reaction.voiceKey):null;
 // Pass the same cue to pose timing and audio. Direct clicks omit only the
 // caller's introductory wait; recording samples/envelopes remain unchanged.
 const cue=selected&&reaction.interrupt?{...selected,onset:0}:selected;
 if(held){
  dizzyStarted=controller.elapsedSeconds;
  playback.cancel();controller.clearEmotion();controller.setEmotion('dizzy');
  rig.setExpression('dizzy',false,1.1);if(cue)rig.setVoiceCue(cue);
 }else playback.play(reaction.name,request,cue??false,reaction.strength,reaction.interrupt?.35:undefined);
 if(!held||reaction.speak)voice.play(reaction.voiceKey,controller.elapsedSeconds,cue);emit('interaction',reaction.name);
}
function dragStart(){
 conversationOwned=false;
 playback?.cancel();suspension.reset();rig?.setExpression('frightened',false,.65);rig?.setVoiceCue(null);controller?.clearEmotion();
 emit('interaction','frightened');emit('expressionComplete',props.expressionRequest);
}
onMounted(()=>{
 const svg=artwork.value?.svg;if(!svg||!area.value)throw Error('Flame character failed to mount.');
 rig=new FlameRig(svg);voice=new FlameVoicePlayer();voice.setEnabled(props.voiceEnabled!==false);
 voice.setVolume(props.voiceVolume??1);
 voice.onStatus=value=>emit('voiceStatus',value);void voice.prepare();
 controller=new AnimationController(s=>{
  playback?.update();const speech=voice?.update(controller!.elapsedSeconds,controller!.paused);
  // At 15 FPS drawing samples are ~67 ms apart; retain their full elapsed time
  // in the visual springs/transitions instead of clamping them to 50 ms.
  const maxDelta=props.frameRate===15?.1:.05;
  interactions?.update();const spoken=props.speechLevel?.()??null;rig!.setVoiceLevel(spoken!==null||(speech?.active??false),spoken??speech?.level??0);rig!.render(suspension.sample(s,controller!.elapsedSeconds,controller!.isDragging,maxDelta,props.bodyVisible),maxDelta);
 });
 playback=new FlameExpressionPlayback(controller,rig,request=>{
  if(request===moodRequest)return;
  if(request===conversationRequest){conversationOwned=false;return;}
  if(request<0){voice?.stop();interactions?.settled();emit('interaction',null);}else emit('expressionComplete',request);
 });
 const head=svg.querySelector<SVGGraphicsElement>('[data-flame-part="head"]');if(!head)throw Error('Flame head failed to mount.');
 interactions=attachFlameInteractions({area:area.value,svg,head,controller,voice,react,dragStart,nativeDrag:()=>props.nativeDrag===true,onNativeDrag:()=>emit('nativeDrag'),
  dragEnd:dizzy=>{if(!dizzy){rig?.setExpression('neutral',false,1.2);emit('interaction',null);}},
  dragVoice:name=>{const cue=voice!.select(name);rig!.setVoiceCue(cue);voice!.play(name,controller!.elapsedSeconds,cue);},
  recoverDizzy:cancelled=>playback?.recover(interactionRequest,2.8,!cancelled&&controller!.elapsedSeconds-dizzyStarted<.7?.35:0),
  available:()=>!conversationOwned&&!playback?.isPlaying&&controller?.machine.current==='idle'&&!voice?.currentCue,
  externalPointer:()=>props.pointerSource==='desktop',trackingEnabled:()=>props.trackingMode!=='off',approachProfile:()=>props.approachProfile??'balanced'
 });
 controller.onStatus=s=>{if(s.paused)interactions?.cancel();rest();voice?.update(controller!.elapsedSeconds,s.paused);emit('status',s);};
 rig.setView(props.view,true);rig.setOutfit(props.outfit);rig.setOutfitColor(props.outfit,props.outfitColor??null);
 rig.setAccessories(props.accessory);rig.setBodyVisible(props.bodyVisible);rig.setFlameStrength(props.flameStrength);configureFlameTracking(controller,props.trackingMode);
 controller.setMusicPose(props.listeningToMusic?canNodToMusic:null);
 rig.setCinemaGlasses(props.cinemaGlasses===true);
 controller.setReducedMotion(props.reducedMotion?true:null);controller.setIdleBodyMotion(props.idleBodyMotion!==false);controller.setBodyVisible(props.bodyVisible);controller.setFrameRateLimit(props.frameRate??'unlimited');controller.start();expression();emit('ready',controller);
});
watch(()=>props.accessory,value=>rig?.setAccessories(value));
watch(()=>props.cinemaGlasses,value=>rig?.setCinemaGlasses(value===true));
watch(()=>props.view,v=>rig?.setView(v,controller?.paused));watch(()=>props.outfit,v=>rig?.setOutfit(v));watch(()=>[props.expression,props.expressionRequest],expression);
watch(()=>[props.outfit,props.outfitColor],()=>rig?.setOutfitColor(props.outfit,props.outfitColor??null));
watch(()=>props.voiceEnabled,value=>{voice?.setEnabled(value!==false);if(value===false)rig?.setVoiceLevel(false,0);});
watch(()=>props.voiceVolume,value=>voice?.setVolume(value??1));
watch(()=>props.bodyVisible,v=>{controller?.setBodyVisible(v);rig?.setBodyVisible(v);});
watch(()=>props.idleBodyMotion,v=>controller?.setIdleBodyMotion(v!==false));
watch(()=>props.listeningToMusic,value=>controller?.setMusicPose(value?canNodToMusic:null));
watch(()=>props.frameRate,v=>controller?.setFrameRateLimit(v??'unlimited'));
watch(()=>props.reducedMotion,v=>controller?.setReducedMotion(v?true:null));
watch(()=>props.flameStrength,v=>rig?.setFlameStrength(v));
watch(()=>props.restingMood,v=>{if(!v||v==='neutral')controller?.setMood('neutral');else rest();});
watch(()=>props.trackingMode,mode=>{if(controller)configureFlameTracking(controller,mode);});
function playMotion(name:BehaviorName){
 conversationOwned=false;
 interactions?.interrupt();emit('interaction',null);void voice?.unlock();voice?.stop();playback?.cancel();
 suspension.reset();
 rig?.setExpression('neutral',false);rig?.setVoiceCue(null);controller?.clearEmotion();controller?.idlePose();
 if(controller?.play(name))voice?.play(name,controller.elapsedSeconds);emit('expressionComplete',props.expressionRequest);
}
function auditionVoice(name:'idle_content'|'attention_call'|'startup_welcome'){
 conversationOwned=false;
 if(!controller)return;interactions?.interrupt();emit('interaction',null);void voice?.unlock();playback?.cancel();
 suspension.reset();
 rig?.setExpression('neutral',false);rig?.setVoiceCue(null);controller.clearEmotion();controller.idlePose();
 voice?.play(name,controller.elapsedSeconds);emit('expressionComplete',props.expressionRequest);
}
onBeforeUnmount(()=>{playback?.cancel();interactions?.destroy();voice?.destroy();controller?.destroy();});
function clearConversation(){
 if(!conversationOwned||!controller||!rig)return;conversationOwned=false;voice?.stop();playback?.cancel();rig.setVoiceCue(null);controller.clearEmotion();controller.idlePose();rig.setExpression('neutral',false,1);
}
function conversationCue(cue:ConversationCue){
 if(!controller||!rig||!playback||controller.paused||controller.isDragging||(!conversationOwned&&(playback.isPlaying||voice?.currentCue||controller.machine.current!=='idle')))return false;
 interactions?.interrupt();suspension.reset();voice?.stop();playback.cancel();rig.setVoiceCue(null);controller.clearEmotion();controller.idlePose();conversationOwned=true;
 if(cue.phase==='waiting'||cue.phase==='responding'){rig.setExpression(cue.phase==='waiting'?'thinking':'neutral',false,1,cue.phase==='waiting'?.75:1);return true;}
 const recording=cue.voice&&props.voiceEnabled!==false&&(props.voiceVolume??1)>0?voice?.select('idle_content')??null:null;
 playback.play(cue.phase==='error'?'worried':'proud',++conversationRequest,recording??false,cue.phase==='error'?.5:.35);
 if(recording)voice?.play('idle_content',controller.elapsedSeconds,recording);return true;
}
/** Silent ambient/charging beat through the existing playback; refused while anything else owns Buzu. */
function moodCue(name:FlameExpression,strength:number,speak:boolean){
 if(!controller||!rig||!playback||controller.paused||!restingIdle())return false;
 const cue=speak&&props.voiceEnabled!==false&&(props.voiceVolume??1)>0?voice?.select(name)??null:null;
 playback.play(name,++moodRequest,cue??false,strength);if(cue)voice?.play(name,controller.elapsedSeconds,cue);return true;
}
defineExpose({playMotion,auditionVoice,conversationCue,clearConversation,moodCue,unlockVoice:()=>voice?.unlock(),exportSvg:()=>rig?.exportSvg()??'',
 // Launch-only acting uses the existing playback/rig clock, with no recording.
 entrancePose:(name:'proud'|'neutral')=>{conversationOwned=false;if(controller){voice?.stop();rig?.clearVoice();playback?.play(name,props.expressionRequest,false,1,.55);}},
 finishNativeDrag:(cancelled=false)=>interactions?.finishNativeDrag(cancelled),
 trackNativePointer:(x:number,y:number,dpr:number,time:number)=>interactions?.trackNativePointer(x,y,dpr,time),
 trackDesktopPointer:(x:number,y:number)=>interactions?.trackDesktopPointer(x,y),
 setArmJoints:(side:'Left'|'Right',pose:FlameArmJoints|null)=>rig?.setArmJoints(side,pose,controller?.paused),
 setJointGuides:(visible:boolean)=>rig?.setJointGuides(visible),
 resetRig:()=>{conversationOwned=false;interactions?.reset();suspension.reset();emit('interaction',null);voice?.stop();rig?.clearVoice();playback?.cancel();rig?.resetArmJoints();rig?.setView(0,true);rig?.setExpression('neutral',true);}
});
</script>
<template><div ref="area" class="flame-character" role="group" tabindex="0" :aria-label="accessibleLabel??'بوزو الجديد: حرّك المؤشر للتتبع، اضغط عدة مرات لتغيّر رد فعله، أو اسحبه برفق أو بسرعة'"><FlameRenderer ref="artwork"/></div></template>
<style scoped>.flame-character{width:100%;height:100%;touch-action:none;user-select:none;cursor:grab}.flame-character:active{cursor:grabbing}.flame-character:focus-visible{outline:2px solid #d5a5ff;outline-offset:7px;border-radius:35%}</style>

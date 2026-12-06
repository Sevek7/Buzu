<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
import BuzuRenderer from '../character/BuzuRenderer.vue';
import { BuzuRig } from '../character/BuzuRig';
import { AnimationController, type AnimationStatus } from '../animation/AnimationController';
import { attachPointerController } from '../interactions/pointerController';
import type { BehaviorName, Mood, HeadRotation, PlayOptions, EarFoldTarget,LimbSide,ArmPose,FootPose,ExpressionActionName,EmotionName,EmotionOptions } from '../character/characterTypes';
import type {HandStyle} from '../character/handStyles';
import {FlameVoicePlayer,type VoiceStatus} from '../audio/FlameVoicePlayer';
const props = withDefaults(defineProps<{ debug?: boolean; headDebug?:boolean;limbDebug?:boolean;handStyle?:HandStyle;voiceEnabled?:boolean }>(), { debug: false,headDebug:false,limbDebug:false,handStyle:'paws-only',voiceEnabled:true });
const emit = defineEmits<{ ready: [controller: AnimationController]; status: [status: AnimationStatus];voiceStatus:[status:VoiceStatus] }>();
const artwork = ref<InstanceType<typeof BuzuRenderer>>();
const area = ref<HTMLElement>();
let controller: AnimationController | undefined, rig: BuzuRig | undefined, detach: (() => void) | undefined;
let voice:FlameVoicePlayer|undefined,lifted=false,airborne=false,liftTime=0;
onMounted(() => {
  const svg = artwork.value?.svg;
  if (!svg || !area.value) throw new Error('Buzu character failed to mount');
  rig = new BuzuRig(svg); rig.setDebug(props.debug);rig.setHeadDebug(props.headDebug);rig.setLimbDebug(props.limbDebug);
  rig.setHandStyle(props.handStyle);
  voice=new FlameVoicePlayer();voice.setEnabled(props.voiceEnabled);voice.onStatus=status=>emit('voiceStatus',status);void voice.prepare();
  controller = new AnimationController(s => {
    const speech=voice?.update(controller!.elapsedSeconds,controller!.paused);
    if(lifted&&!airborne&&controller!.elapsedSeconds-liftTime>1.5&&!voice?.currentCue){airborne=true;voice?.play('drag_airborne',controller!.elapsedSeconds);}
    // Preserve the controller state; the drawing adapter receives a modest
    // speech modulation only while an actual recorded source is active.
    rig!.render(speech?.active&&!s.reducedMotion?{...s,mouthOpen:Math.max(s.mouthOpen*.3,speech.level*.3)}:s);
  });
  controller.onAction=name=>{lifted=false;if(name)voice?.play(name,controller!.elapsedSeconds);else voice?.stop();};
  controller.onStatus = status => {voice?.update(controller!.elapsedSeconds,status.paused);emit('status', status);};
  detach = attachPointerController(area.value, svg, controller,{
    lift:()=>{lifted=true;airborne=false;liftTime=controller!.elapsedSeconds;voice?.play('drag_lift',liftTime);},
    land:()=>{lifted=false;voice?.play('drag_land',controller!.elapsedSeconds);},cancel:()=>{lifted=false;voice?.stop();}
  });
  controller.start(); emit('ready', controller);
});
watch(() => props.debug, value => rig?.setDebug(value));
watch(() => props.headDebug,value=>rig?.setHeadDebug(value));
watch(()=>props.limbDebug,value=>rig?.setLimbDebug(value));
watch(()=>props.handStyle,value=>{rig?.setHandStyle(value);if(controller)rig?.render(controller.state);});
watch(()=>props.voiceEnabled,value=>voice?.setEnabled(value));
onBeforeUnmount(() => { voice?.destroy();detach?.(); controller?.destroy(); });
defineExpose({
  unlockVoice:()=>voice?.unlock(),
  playExpression:(name:ExpressionActionName,options?:EmotionOptions)=>controller?.playExpression(name,options)??false,
  setEmotion:(name:EmotionName,options?:EmotionOptions)=>controller?.setEmotion(name,options)??false,clearEmotion:()=>controller?.clearEmotion(),
  replayExpression:()=>controller?.replayExpression()??false,setEmotesEnabled:(enabled:boolean)=>controller?.setEmotesEnabled(enabled),
  play: (name: BehaviorName, options?:PlayOptions) => controller?.play(name,options) ?? false,
  setEarFold:(side:EarFoldTarget,amount:number)=>controller?.setEarFold(side,amount),resetEarFold:()=>controller?.resetEarFold(),
  setArmPose:(side:LimbSide,pose:Partial<ArmPose>)=>controller?.setArmPose(side,pose),setFootPose:(side:LimbSide,pose:Partial<FootPose>)=>controller?.setFootPose(side,pose),resetLimbs:()=>controller?.resetLimbs(),
  setMood: (mood: Mood) => controller?.setMood(mood), lookAt: (x: number, y: number) => controller?.lookAt(x,y),
  setHeadRotation:(rotation:Partial<HeadRotation>)=>controller?.setHeadRotation(rotation),
  resetHeadRotation:()=>controller?.resetHeadRotation(),setMouseHeadTracking:(enabled:boolean)=>controller?.setMouseHeadTracking(enabled),
  pause: () => controller?.pause(), resume: () => controller?.resume(), reset: () => controller?.reset(),
  destroy: () => { voice?.destroy();detach?.(); controller?.destroy(); },
});
</script>
<template>
  <div ref="area" class="character-slot" tabindex="0" role="group" aria-label="Interact with Buzu. Move to look, click or press Enter for a happy bounce, drag to lift.">
    <BuzuRenderer ref="artwork" />
  </div>
</template>
<style scoped>
.character-slot { width: 100%; aspect-ratio: 640 / 700; touch-action: none; user-select: none; -webkit-user-select: none; border-radius: 40%; }
.character-slot:focus-visible { outline: 2px solid #9465b5; outline-offset: 5px; }
.character-slot :deep([data-rig="BuzuRoot"]) { cursor: grab; }
.character-slot:active :deep([data-rig="BuzuRoot"]) { cursor: grabbing; }
</style>

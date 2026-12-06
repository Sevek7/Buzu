<script setup lang="ts">
import { ref, shallowRef } from 'vue';
import ThemeToggle from './ThemeToggle.vue';
import BuzuCharacter from './BuzuCharacter.vue';
import AnimationControls from './AnimationControls.vue';
import { initialAnimationStatus, type AnimationController, type AnimationStatus } from '../animation/AnimationController';
import type { EarSide, EarFoldTarget,LimbSide } from '../character/characterTypes';
import HandStylePicker from './HandStylePicker.vue';
import {parseHandStyle,type HandStyle} from '../character/handStyles';
const controller = shallowRef<AnimationController>();
const character=ref<InstanceType<typeof BuzuCharacter>>(),voiceEnabled=ref(true),voiceMessage=ref('Recorded Buzu voices · 7 variants per group');
function unlockVoice(){if(voiceEnabled.value)void character.value?.unlockVoice();}
const status = shallowRef<AnimationStatus>(initialAnimationStatus());
const showControls = ref(true), debug = ref(false), headDebug=ref(false), speed = ref(1);
const earSide=ref<EarSide>('left');
const foldTarget=ref<EarFoldTarget>('both');
const limbSide=ref<LimbSide>('left'),limbDebug=ref(false);
const handStyle=ref<HandStyle>(parseHandStyle(new URLSearchParams(window.location.search).get('hands')));
function changeHandStyle(value:HandStyle){handStyle.value=value;const url=new URL(window.location.href);url.searchParams.set('hands',value);history.replaceState(null,'',url);}
function setSpeed(value: number) { speed.value = value; if (controller.value) controller.value.speed = value; }
</script>
<template>
  <div class="preview-shell" @pointerdown.capture="unlockVoice" @keydown.capture="unlockVoice">
    <header class="topbar">
      <a class="brand" href="./" aria-label="Buzu character studio"><span class="brand-name">Buzu<span class="brand-period">.</span></span><span class="brand-caption">Character studio</span></a>
      <div class="topbar-actions">
        <a class="controls-toggle lab-link" href="#sound-lab" aria-label="Open Sound Lab"><svg viewBox="0 0 20 20" width="17" height="17" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M4 8v4M8 4v12M12 6v8M16 8v4"/></svg><span>Sound Lab</span></a>
        <ThemeToggle/>
        <button class="controls-toggle" :aria-pressed="voiceEnabled" :aria-label="voiceEnabled?'Mute Buzu voice':'Enable Buzu voice'" @click="voiceEnabled=!voiceEnabled">{{voiceEnabled?'🔊':'🔇'}}</button>
        <button class="controls-toggle" :aria-expanded="showControls" aria-controls="motion-panel" @click="showControls = !showControls">{{ showControls ? 'Hide controls' : 'Show controls' }}<svg viewBox="0 0 20 20" width="17" height="17" aria-hidden="true"><path d="M3 5h14M3 10h14M3 15h14M7 3v4M13 8v4M8 13v4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/></svg></button>
      </div>
    </header>
    <HandStylePicker :model-value="handStyle" :status="status" @update:model-value="changeHandStyle" @play="name=>controller?.play(name,{side:limbSide})" @pause="status.paused?controller?.resume():controller?.pause()"/>
    <main class="studio" :class="{ 'with-controls': showControls }">
      <section class="character-stage" aria-label="Buzu preview">
        <BuzuCharacter ref="character" :voice-enabled="voiceEnabled" :debug="debug" :head-debug="headDebug" :limb-debug="limbDebug" :hand-style="handStyle" @ready="controller = $event" @status="status = $event" @voice-status="voiceMessage=$event.error||($event.loading?'Loading selected voice…':$event.playing?'Buzu speaking · '+$event.playing:'Recorded Buzu voices · 7 variants per group')" />
        <p class="interaction-hint" role="status">{{voiceEnabled?voiceMessage:'Buzu voice muted'}}</p>
        <p class="interaction-hint">Move to catch my eye. Tap to say hello. Drag to lift.</p>
      </section>
      <AnimationControls v-if="showControls" id="motion-panel" :status="status" :debug="debug" :head-debug="headDebug" :speed="speed" :ear-side="earSide" @ear-side="earSide=$event" :fold-target="foldTarget" @fold-target="foldTarget=$event" :limb-side="limbSide" :limb-debug="limbDebug" @limb-side="limbSide=$event" @limb-debug="limbDebug=$event"
        @play="(name,options)=>controller?.play(name,options)" @idle="controller?.idlePose()" @reset="controller?.reset()"
        @replay-expression="controller?.replayExpression()" @emotes="controller?.setEmotesEnabled($event)"
        @emotion-reaction="(name,intensity)=>controller?.playExpression(name,{intensity})" @emotion-hold="(name,intensity)=>controller?.setEmotion(name,{intensity})" @emotion-clear="controller?.clearEmotion()"
        @pause="status.paused ? controller?.resume() : controller?.pause()"
        @reduced="controller?.setReducedMotion($event)" @debug="debug = $event" @speed="setSpeed"
        @head-rotation="controller?.setHeadRotation($event)" @head-reset="controller?.resetHeadRotation()"
        @head-tracking="controller?.setMouseHeadTracking($event)" @head-debug="headDebug=$event"
        @ear-fold="(side,amount)=>controller?.setEarFold(side,amount)" @ear-fold-reset="controller?.resetEarFold()"
        @arm-pose="(side,pose)=>controller?.setArmPose(side,pose)" @foot-pose="(side,pose)=>controller?.setFootPose(side,pose)" @limb-reset="controller?.resetLimbs()"/>
    </main>
    <footer class="footer"><span>Made of a little magic.</span><span>Phase 5 · Soft limbs & little gestures</span></footer>
  </div>
</template>
<style scoped>
@media(max-width:1149px){
  .character-stage :deep(.character-slot){max-width:min(560px,max(220px,calc((100svh - 454px)*.914)))}
  .studio{padding-bottom:190px}
}
@media(min-width:1150px) and (max-height:900px){
  .studio{min-height:min(500px,calc(100svh - 355px))}
  .character-stage :deep(.character-slot){max-width:min(480px,calc((100svh - 355px)*.914))}
  .studio :deep(.controls){max-height:calc(100svh - 355px)}
}
</style>

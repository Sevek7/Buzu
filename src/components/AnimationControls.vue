<script setup lang="ts">
import { behaviors } from '../animation/AnimationStateMachine';
import { bodyBehaviorNames,signatureMoveNames, expressionBehaviorNames,expressionSetNames,restingExpressionNames, earBehaviorNames, type EarSide, type PlayOptions, type BehaviorName, type EarFoldTarget } from '../character/characterTypes';
import type { AnimationStatus } from '../animation/AnimationController';
import type { HeadRotation } from '../character/characterTypes';
import HeadRotationControls from './HeadRotationControls.vue';
import EarFoldControls from './EarFoldControls.vue';
import LimbStudio from './LimbStudio.vue';
import EmotionControls from './EmotionControls.vue';
import type {EmotionName} from '../character/characterTypes';
import type { LimbSide,ArmPose,FootPose } from '../character/characterTypes';
const signatureCaptions={blowKiss:'بوسة طايرة',magicWish:'أمنية سحرية',sneeze:'عطسة كرتونية',courtesyBow:'تحية لطيفة',victoryHop:'احتفال بالنصر',balanceWobble:'لحظة اتزان',moonwalk:'خطوات القمر'};
defineProps<{ status: AnimationStatus; debug: boolean; speed: number; headDebug:boolean; earSide:EarSide; foldTarget:EarFoldTarget;limbSide:LimbSide;limbDebug:boolean }>();
const emit = defineEmits<{
  play: [name: BehaviorName, options?:PlayOptions]; idle: []; reset: []; pause: []; reduced: [value: boolean];
  replayExpression:[];emotes:[enabled:boolean];
  emotionReaction:[name:EmotionName,intensity:number];emotionHold:[name:EmotionName,intensity:number];emotionClear:[];
  debug: [value: boolean]; speed: [value: number];
  headRotation:[rotation:Partial<HeadRotation>];headReset:[];headTracking:[enabled:boolean];headDebug:[enabled:boolean];
  earSide:[side:EarSide];
  earFold:[side:EarSide,amount:number];earFoldReset:[];foldTarget:[target:EarFoldTarget];
  armPose:[side:LimbSide,pose:Partial<ArmPose>];footPose:[side:LimbSide,pose:Partial<FootPose>];limbReset:[];limbSide:[side:LimbSide];limbDebug:[value:boolean];
}>();
</script>
<template>
  <aside class="controls" aria-label="Animation controls">
    <div class="panel-heading"><h2>Motion studio</h2><span class="panel-dot" aria-hidden="true"></span></div>
    <p class="panel-caption">Little steps. Lots of personality.</p>
    <h3 class="motion-group-heading">Body & hands</h3>
    <div class="expressions body-motions">
      <button v-for="name in bodyBehaviorNames" :key="name" :class="{ 'walk-button': name === 'walk' }" :aria-pressed="status.animation === name" :disabled="status.paused || status.dragging"
        @click="name === 'walk' && status.animation === 'walk' ? emit('idle') : emit('play', name)">
        <span>{{ name === 'walk' && status.animation === 'walk' ? 'Stop walking' : behaviors[name].label }}</span>
        <small v-if="name === 'walk'">Out and back</small>
      </button>
    </div>
    <section aria-label="Signature moves">
      <h3 class="motion-group-heading">Showtime · ٧ حركات جديدة</h3>
      <div class="expressions signature-moves">
        <button v-for="name in signatureMoveNames" :key="name" :aria-pressed="status.animation===name" :disabled="status.paused||status.dragging" @click="emit('play',name)"><span>{{behaviors[name].label}}</span><small>{{signatureCaptions[name]}}</small></button>
      </div>
    </section>
    <section class="expression-panel" aria-label="Expression Set 01">
    <h3 class="motion-group-heading expressions-heading">Expressions</h3>
    <div class="expressions expression-set" role="group" aria-label="Expressions">
      <button v-for="name in expressionSetNames" :key="name" :aria-pressed="status.animation===name" :disabled="status.paused||status.dragging" @click="emit('play',name)">{{behaviors[name].label}}</button>
    </div>
    <h4 class="resting-heading">لحظات بوزو · Little moments</h4>
    <div class="expressions expression-set resting-set" role="group" aria-label="Resting expressions">
      <button v-for="name in restingExpressionNames" :key="name" :aria-pressed="status.animation===name" :disabled="status.paused||status.dragging" @click="emit('play',name)">{{behaviors[name].label}}</button>
    </div>
    <div class="expression-options">
      <button :disabled="status.paused||status.dragging||!status.lastExpression" @click="emit('replayExpression')">Replay expression</button>
      <label><input type="checkbox" aria-label="Emote overlays" :checked="status.emotesEnabled" @change="emit('emotes',($event.target as HTMLInputElement).checked)"/>Emotes</label>
    </div>
    </section>
    <EmotionControls :status="status" @reaction="(name,intensity)=>emit('emotionReaction',name,intensity)" @hold="(name,intensity)=>emit('emotionHold',name,intensity)" @clear="emit('emotionClear')"/>
    <h3 class="motion-group-heading expressions-heading">More reactions</h3>
    <div class="expressions">
      <button v-for="name in expressionBehaviorNames" :key="name" :aria-pressed="status.animation === name" :disabled="status.paused || status.dragging" @click="emit('play', name)">{{ behaviors[name].label }}</button>
    </div>
    <h3 class="motion-group-heading expressions-heading">Ears</h3>
    <label class="ear-side-row" for="curious-ear-side"><span>Curious ear side</span><select id="curious-ear-side" :value="earSide" @change="emit('earSide',($event.target as HTMLSelectElement).value as EarSide)"><option value="left">Left · screen left</option><option value="right">Right · screen right</option></select></label>
    <div class="expressions ear-motions">
      <button v-for="name in earBehaviorNames" :key="name" :aria-pressed="status.animation === name" :disabled="status.paused || status.dragging" @click="emit('play',name,{side:earSide})">{{behaviors[name].label}}</button>
    </div>
    <LimbStudio :status="status" :side="limbSide" :debug="limbDebug" @arm="(side,pose)=>emit('armPose',side,pose)" @foot="(side,pose)=>emit('footPose',side,pose)" @reset="emit('limbReset')" @side="emit('limbSide',$event)" @debug="emit('limbDebug',$event)" @play="(name,options)=>emit('play',name,options)"/>
    <div class="transport"><button @click="emit('idle')">Idle</button><button @click="emit('reset')">Reset</button><button class="pause" @click="emit('pause')">{{ status.paused ? 'Resume' : 'Pause' }}</button></div>
    <HeadRotationControls :status="status" :head-debug="headDebug" @rotation="emit('headRotation',$event)" @reset="emit('headReset')" @tracking="emit('headTracking',$event)" @debug="emit('headDebug',$event)"/>
    <EarFoldControls :status="status" :target="foldTarget" @fold="(side,amount)=>emit('earFold',side,amount)" @reset="emit('earFoldReset')" @play="emit('play','softEarCurl',{side:$event})" @target="emit('foldTarget',$event)"/>
    <div class="settings">
      <label class="check-row"><span>Reduced motion</span><input type="checkbox" :checked="status.reduced" @change="emit('reduced', ($event.target as HTMLInputElement).checked)"/></label>
      <label class="check-row"><span>Show rig</span><input type="checkbox" :checked="debug" @change="emit('debug', ($event.target as HTMLInputElement).checked)"/></label>
      <label class="speed-row" for="animation-speed"><span>Animation speed</span><output>{{ speed.toFixed(1) }}×</output></label>
      <input id="animation-speed" class="speed-slider" aria-label="Animation speed" type="range" min="0.5" max="1.5" step="0.1" :value="speed" @input="emit('speed', Number(($event.target as HTMLInputElement).value))"/>
    </div>
    <div v-if="debug" class="debug-readout" role="status"><span>{{ status.animation }}</span><span>{{ status.fps }} fps</span><span>Fold L {{(status.earFoldLeft*100).toFixed(0)}}% / R {{(status.earFoldRight*100).toFixed(0)}}%</span><span v-if="status.queued">Queued: {{ status.queued }}</span><span v-if="status.dragging">Dragging</span></div>
  </aside>
</template>
<style scoped>
.signature-moves button{padding:9px 7px;text-align:center;font-size:10px}
.signature-moves small{display:block;margin-top:3px;font-size:9px;font-weight:400;opacity:.72}
.expression-set{grid-template-columns:repeat(3,1fr)}
.expression-set button{text-align:center;padding:10px 4px}
.resting-heading{margin:12px 0 7px;font-size:10px;font-weight:500;color:#9985a8}
.resting-set button{background:#f5eef9;border-color:#e6d8ee;font-size:10px}
.expression-options{display:flex;align-items:center;justify-content:space-between;gap:8px;margin-top:8px;color:#9985a8;font-size:10px}
.expression-options button{border:0;background:none;color:#8a6b9b;padding:4px 0;font-size:10px}
.expression-options label{display:flex;align-items:center;gap:4px}
.expression-options input{accent-color:#b390ca}
@media(max-width:1149px){
  .expression-panel{position:fixed;z-index:10;bottom:12px;left:14px;right:14px;max-width:520px;margin:0 auto;padding:11px 14px 9px;border:1px solid #e7daee;border-radius:13px;background:#fffdfef5;box-shadow:0 5px 26px #79518e12}
  .expression-panel .expressions-heading{margin:0 0 8px;font-size:11px}
  .expression-options{margin-top:5px}
}
</style>

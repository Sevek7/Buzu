<script setup lang="ts">
import type { AnimationStatus } from '../animation/AnimationController';
import type { ArmPose,FootPose,LimbSide,BehaviorName,PlayOptions } from '../character/characterTypes';
import { limbBehaviorNames } from '../character/characterTypes';
import { behaviors } from '../animation/AnimationStateMachine';
defineProps<{status:AnimationStatus;side:LimbSide;debug:boolean}>();
const emit=defineEmits<{arm:[side:LimbSide,pose:Partial<ArmPose>];foot:[side:LimbSide,pose:Partial<FootPose>];reset:[];debug:[value:boolean];side:[side:LimbSide];play:[name:BehaviorName,options?:PlayOptions]}>();
const sides=['Left','Right'] as const;
</script>
<template>
  <section class="limb-studio">
    <h3 class="motion-group-heading expressions-heading">Limb studio</h3>
    <label class="ear-side-row" for="limb-side"><span>Single-limb side</span><select id="limb-side" :value="side" @change="emit('side',($event.target as HTMLSelectElement).value as LimbSide)"><option value="left">Left · screen left</option><option value="right">Right · screen right</option></select></label>
    <div class="expressions limb-motions"><button v-for="name in limbBehaviorNames" :key="name" :aria-pressed="status.animation===name" :disabled="status.paused||status.dragging" @click="emit('play',name,{side})">{{behaviors[name].label}}</button></div>
    <details class="head-controls limb-pose-controls"><summary>Limb pose controls</summary><div class="head-settings">
      <template v-for="name in sides" :key="name">
        <label class="speed-row" :for="`limb-${name}-rotation`"><span>{{name}} arm rotation</span><output>{{status[`armRotation${name}`].toFixed(0)}}°</output></label>
        <input :id="`limb-${name}-rotation`" :aria-label="`${name} arm rotation`" class="speed-slider" type="range" min="-65" max="65" step="1" :value="status[`armRotation${name}`]" @input="emit('arm',name==='Left'?'left':'right',{shoulderRotation:Number(($event.target as HTMLInputElement).value)})"/>
        <label class="speed-row" :for="`limb-${name}-reach`"><span>{{name}} arm reach</span><output>{{(status[`armReach${name}`]*100).toFixed(0)}}%</output></label>
        <input :id="`limb-${name}-reach`" :aria-label="`${name} arm reach`" class="speed-slider" type="range" min="0" max="100" step="1" :value="status[`armReach${name}`]*100" @input="emit('arm',name==='Left'?'left':'right',{reach:Number(($event.target as HTMLInputElement).value)/100})"/>
        <label class="speed-row" :for="`limb-${name}-lift`"><span>{{name}} foot lift</span><output>{{(status[`footLift${name}`]*100).toFixed(0)}}%</output></label>
        <input :id="`limb-${name}-lift`" :aria-label="`${name} foot lift`" class="speed-slider" type="range" min="0" max="100" step="1" :value="status[`footLift${name}`]*100" @input="emit('foot',name==='Left'?'left':'right',{lift:Number(($event.target as HTMLInputElement).value)/100})"/>
      </template>
      <label class="check-row"><span>Show limb pivots</span><input type="checkbox" :checked="debug" @change="emit('debug',($event.target as HTMLInputElement).checked)"/></label>
      <button class="head-reset" @click="emit('reset')">Reset limbs</button>
      <p class="head-help">Manual poses hold each limb. Reset resumes its live animation pose.</p>
    </div></details>
  </section>
</template>

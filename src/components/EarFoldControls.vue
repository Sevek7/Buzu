<script setup lang="ts">
import { ref, watch } from 'vue';
import type { AnimationStatus } from '../animation/AnimationController';
import type { EarFoldTarget, EarSide } from '../character/characterTypes';
const props=defineProps<{status:AnimationStatus;target:EarFoldTarget}>();
const emit=defineEmits<{fold:[side:EarSide,amount:number];reset:[];play:[target:EarFoldTarget];target:[target:EarFoldTarget]}>();
const left=ref(props.status.targetEarFoldLeft*100),right=ref(props.status.targetEarFoldRight*100);
watch(()=>props.status.targetEarFoldLeft,value=>left.value=value*100);
watch(()=>props.status.targetEarFoldRight,value=>right.value=value*100);
function change(side:EarSide,e:Event){const value=Number((e.target as HTMLInputElement).value);if(side==='left')left.value=value;else right.value=value;emit('fold',side,value/100);}
</script>
<template>
  <details class="head-controls ear-fold-controls">
    <summary>Forward ear fold</summary>
    <div class="head-settings">
      <label class="speed-row" for="ear-fold-left"><span>Left ear fold</span><output>{{left.toFixed(0)}}%</output></label>
      <input id="ear-fold-left" aria-label="Left ear fold" class="speed-slider" type="range" min="0" max="100" step="1" :value="left" @input="change('left',$event)"/>
      <label class="speed-row" for="ear-fold-right"><span>Right ear fold</span><output>{{right.toFixed(0)}}%</output></label>
      <input id="ear-fold-right" aria-label="Right ear fold" class="speed-slider" type="range" min="0" max="100" step="1" :value="right" @input="change('right',$event)"/>
      <label class="ear-side-row fold-target-row" for="ear-fold-target"><span>Curl target</span><select id="ear-fold-target" :value="target" @change="emit('target',($event.target as HTMLSelectElement).value as EarFoldTarget)"><option value="left">Left · screen left</option><option value="right">Right · screen right</option><option value="both">Both ears</option></select></label>
      <div class="fold-actions"><button :disabled="status.paused||status.dragging" :aria-pressed="status.animation==='softEarCurl'" @click="emit('play',target)">Play soft ear curl</button><button @click="emit('reset')">Reset ear fold</button></div>
      <p class="head-help">Sliders hold each ear until reset. Play curl releases manual folding for its target.</p>
    </div>
  </details>
</template>

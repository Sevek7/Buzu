<script setup lang="ts">
import {parameterSpecs,type SoundParameters} from '../audio/AudioTypes';
defineProps<{parameters:SoundParameters}>();
const emit=defineEmits<{edit:[key:keyof SoundParameters,value:number]}>();
const display=(value:number,unit:string)=>unit==='ms'?`${Math.round(value*1000)} ms`:unit==='%'?`${Math.round(value*100)}%`:`${Number(value.toFixed(1))} ${unit}`;
</script>
<template>
  <section class="sound-rack" aria-label="Sound editing controls">
    <h2>Shape the sound</h2><p class="rack-caption">Edits are heard on the next Play.</p>
    <div class="parameter-grid"><label v-for="spec in parameterSpecs" :key="spec.key" class="sound-parameter"><span>{{spec.label}}<output>{{display(parameters[spec.key],spec.unit)}}</output></span><input type="range" :aria-label="spec.label" :min="spec.min" :max="spec.max" :step="spec.step" :value="parameters[spec.key]" @input="emit('edit',spec.key,Number(($event.target as HTMLInputElement).value))"/></label></div>
  </section>
</template>

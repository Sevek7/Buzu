<script setup lang="ts">
import {onMounted,ref} from 'vue';
import {speechCall} from './speechClient';
interface ExplainState{config:{enabled:boolean;shortcut:string};shortcuts:string[];registered:boolean;error:string|null}
const state=ref<ExplainState>(),saving=ref(false),problem=ref('');
async function load(){try{state.value=await speechCall<ExplainState>('explain_shortcut_state');}catch(e){problem.value=String(e);}}
async function save(config:ExplainState['config']){saving.value=true;problem.value='';try{state.value=await speechCall<ExplainState>('explain_shortcut_configure',{config});}catch(e){problem.value=String(e);}finally{saving.value=false;}}
onMounted(load);
</script>

<template>
 <h3 class="speech-subtitle">Explain this</h3>
 <template v-if="state">
  <label class="speech-check"><input type="checkbox" :checked="state.config.enabled" :disabled="saving" @change="save({...state.config,enabled:($event.target as HTMLInputElement).checked})">Explain this shortcut</label>
  <div class="button-row">
   <select aria-label="Explain this shortcut" :value="state.config.shortcut" :disabled="saving||!state.config.enabled" @change="save({...state.config,shortcut:($event.target as HTMLSelectElement).value})">
    <option v-for="s in state.shortcuts" :key="s" :value="s">{{s.replaceAll('+',' + ')}}</option>
   </select>
   <span class="speech-detail">Press it anywhere, draw over the part of the screen you mean, and Buzu explains it in the island chat. You can also say “Buzu, explain this”. Saved at once.</span>
  </div>
  <p v-if="state.config.enabled&&!state.registered&&!state.error" class="speech-detail">The shortcut starts working once Buzu is running.</p>
 </template>
 <p v-if="problem||state?.error" class="speech-error" role="alert">{{problem||state?.error}}</p>
</template>

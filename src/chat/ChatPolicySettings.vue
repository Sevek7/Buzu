<script setup lang="ts">
import {onMounted,ref} from 'vue';
import {nativeChat} from './chatClient';
import SettingsGroup from '../desktop/SettingsGroup.vue';
import './chat.css';
const props=defineProps<{mode:'retention'|'runtime'}>();
const descriptions = {
  retention: 'Automatically delete conversations after this many days without a new message. Default: 30 days.',
  runtime: "The local model stays loaded between replies so Buzu answers at once. After this long without a chat, model check or download, Buzu's own local AI server stops and frees the memory. Stop always unloads the model.",
};
const days=ref(30),seconds=ref(900),error=ref(''),notice=ref(''),busy=ref(false),confirmation=ref<number|null>(null);
async function read(){try{const p=await nativeChat.call<{retentionDays:number;runtimeIdleSeconds:number;error?:string}>('chat_policy');days.value=p.retentionDays;seconds.value=p.runtimeIdleSeconds;error.value=p.error??'';}catch(e){error.value=String(e)}}
async function save(confirmed=false){busy.value=true;error.value='';notice.value='';try{
 if(props.mode==='retention'&&!confirmed){const count=await nativeChat.call<number>('chat_policy_preview',{retentionDays:days.value});if(count>0){confirmation.value=count;return;}}
 await nativeChat.call('chat_policy_set',{retentionDays:props.mode==='retention'?days.value:null,runtimeIdleSeconds:props.mode==='runtime'?seconds.value:null,confirmDeletion:confirmed});confirmation.value=null;notice.value='Saved on this device.';
}catch(e){error.value=String(e)}finally{busy.value=false;}}
onMounted(read);
</script>
<template>
 <SettingsGroup :title="mode==='retention'?'Chat history':'Local AI sleep'" :icon="mode==='retention'?'privacy':'performance'"
  :description="descriptions[mode]">
 <div class="chat-policy">
 <template v-if="mode==='retention'"><label class="policy-input">Keep conversations for <input v-model.number="days" :disabled="busy" type="number" min="1" max="3650" step="1" aria-label="Chat retention days" @input="confirmation=null"> days</label><small>Deleting a conversation is permanent. Chats are stored locally; existing manual copies are not removed.</small></template>
 <template v-else><label class="policy-input">Sleep after <select v-model.number="seconds" :disabled="busy" aria-label="Local AI idle sleep"><option :value="30">30 seconds</option><option :value="60">1 minute</option><option :value="120">2 minutes</option><option :value="300">5 minutes</option><option :value="600">10 minutes</option><option :value="900">15 minutes · default</option><option :value="1800">30 minutes</option><option :value="3600">1 hour</option></select></label><small>Wakes only when needed. This does not pause Buzu's character animation or change the selected FPS.</small></template>
 <div v-if="confirmation!==null" class="policy-confirm" role="alert"><p>{{confirmation}} existing {{confirmation===1?'conversation will':'conversations will'}} be deleted now. Apply this retention period?</p><button :disabled="busy" class="chat-primary" @click="save(true)">Apply & delete {{confirmation}}</button><button :disabled="busy" @click="confirmation=null">Cancel</button></div>
 <button v-else :disabled="busy||mode==='retention'&&(!Number.isInteger(days)||days<1||days>3650)" class="chat-primary" @click="save(false)">{{busy?'Saving…':'Save preference'}}</button>
 <p v-if="error" class="chat-error" role="alert">{{error}}</p><p v-if="notice" class="model-notice" role="status">{{notice}}</p>
 </div>
 </SettingsGroup>
</template>

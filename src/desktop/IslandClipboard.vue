<script setup lang="ts">
import {computed,nextTick,onBeforeUnmount,onMounted,ref} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import IslandIcon from './IslandIcon.vue';
import {appName,filterItems,itemLabel,timeAgo,type ClipboardItem,type ClipboardState} from './clipboard';

const emit=defineEmits<{settings:[]}>();
const state=ref<ClipboardState|null>(null),query=ref(''),message=ref(''),error=ref(''),busy=ref(false),confirmClear=ref(false),now=ref(Date.now());
const list=ref<HTMLElement>();
const items=computed(()=>filterItems(state.value?.items??[],query.value));
let stop:UnlistenFn|undefined,disposed=false,tick:ReturnType<typeof setInterval>|undefined,messageTimer:ReturnType<typeof setTimeout>|undefined;

async function load(){try{state.value=await invoke<ClipboardState>('clipboard_state');error.value='';}catch(cause){error.value=String(cause);}}
async function run(task:()=>Promise<ClipboardState>){
 if(busy.value)return;busy.value=true;error.value='';
 try{state.value=await task();}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
function say(text:string){message.value=text;clearTimeout(messageTimer);messageTimer=setTimeout(()=>{message.value='';},4000);}
async function use(item:ClipboardItem){
 if(busy.value)return;busy.value=true;error.value='';
 try{say(await invoke<string>('clipboard_use',{id:item.id}));}catch(cause){error.value=String(cause);}finally{busy.value=false;}
}
const remove=(item:ClipboardItem)=>run(()=>invoke<ClipboardState>('clipboard_delete',{id:item.id}));
const clear=()=>{confirmClear.value=false;return run(()=>invoke<ClipboardState>('clipboard_clear'));};
const pause=(paused:boolean)=>run(()=>invoke<ClipboardState>('clipboard_pause',{paused}));
function focusFirst(){list.value?.querySelector<HTMLButtonElement>('.clip-use')?.focus({preventScroll:true});}
function move(event:KeyboardEvent){
 if(event.key!=='ArrowDown'&&event.key!=='ArrowUp')return;
 const rows=[...(list.value?.querySelectorAll<HTMLButtonElement>('.clip-use')??[])];
 const at=rows.indexOf(document.activeElement as HTMLButtonElement);
 const next=rows[Math.min(rows.length-1,Math.max(0,at+(event.key==='ArrowDown'?1:-1)))];
 if(next){event.preventDefault();next.focus();}
}
onMounted(async()=>{
 await load();
 const unlisten=await listen('clipboard-changed',()=>{if(!disposed)void load();});
 if(disposed)unlisten();else stop=unlisten;
 tick=setInterval(()=>{now.value=Date.now();},30_000);
 await nextTick();
 focusFirst();
});
onBeforeUnmount(()=>{disposed=true;stop?.();clearInterval(tick);clearTimeout(messageTimer);});
</script>

<template>
 <section class="island-clipboard" aria-label="Clipboard history">
  <div class="island-section-heading"><h1>Clipboard</h1><small v-if="state?.config.enabled&&!state.private">{{state.pasteTarget?`Click to paste into ${state.pasteTarget}`:'Click to copy'}}</small></div>
  <p v-if="error" class="clip-alert" role="alert">{{error}}</p>
  <template v-if="state">
   <div v-if="state.private" class="clip-empty"><IslandIcon name="shield"/><span>Privacy Shield is on, so your clipboard history is hidden and nothing new is recorded.</span></div>
   <div v-else-if="!state.config.enabled" class="clip-empty"><span>Clipboard history is off.</span><button type="button" @click="emit('settings')">Turn it on in Settings</button></div>
   <template v-else>
    <div class="clip-tools">
     <label class="clip-search"><IslandIcon name="search"/><input v-model="query" type="search" placeholder="Search" aria-label="Search clipboard history" @keydown.down.prevent="focusFirst"></label>
     <button type="button" :aria-pressed="state.config.paused" :disabled="busy" :title="state.config.paused?'Resume recording':'Pause recording'" @click="pause(!state.config.paused)">{{state.config.paused?'Resume':'Pause'}}</button>
     <button v-if="!confirmClear" type="button" :disabled="busy||!state.items.length" @click="confirmClear=true">Clear</button>
     <span v-else class="clip-confirm" role="group" aria-label="Clear all clipboard history?"><button type="button" class="danger" @click="clear">Clear all</button><button type="button" @click="confirmClear=false">Keep</button></span>
    </div>
    <p v-if="state.config.paused" class="clip-note">Paused: new copies aren’t recorded.</p>
    <p v-if="message" class="clip-note" role="status">{{message}}</p>
    <ul v-if="items.length" ref="list" class="clip-list" @keydown="move">
     <li v-for="item in items" :key="item.id" :data-kind="item.kind">
      <button type="button" class="clip-use" :disabled="busy" :aria-label="`${state.pasteTarget?'Paste':'Copy'}: ${itemLabel(item)}`" @click="use(item)">
       <img v-if="item.kind==='image'&&item.thumb" :src="item.thumb" alt="" class="clip-thumb">
       <span class="clip-text" dir="auto">{{itemLabel(item)}}</span>
       <small>{{timeAgo(item.at,now)}}<template v-if="item.app"> · {{appName(item.app)}}</template></small>
      </button>
      <button type="button" class="clip-remove" :disabled="busy" :aria-label="`Remove from history: ${itemLabel(item)}`" title="Remove" @click="remove(item)"><IslandIcon name="close"/></button>
     </li>
    </ul>
    <div v-else class="clip-empty"><span>{{query?'Nothing matches.':'Copy some text, a picture or files and they show up here.'}}</span></div>
    <p class="clip-foot">Kept on this PC only, encrypted, for {{state.config.days}} {{state.config.days===1?'day':'days'}}. Never from password managers or apps on your “Never look at” list. <button type="button" class="link" @click="emit('settings')">Settings</button></p>
   </template>
  </template>
 </section>
</template>

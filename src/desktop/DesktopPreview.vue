<script setup lang="ts">
import {computed,nextTick,onBeforeUnmount,onMounted,ref,shallowRef} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import FlameCharacter from '../flame/FlameCharacter.vue';
import type {AnimationController,AnimationStatus} from '../animation/AnimationController';
import type {FlameExpression} from '../flame/flameDesign';
import {desktopDefaults,shouldPauseDesktop,type DesktopSnapshot} from './desktopState';

const snapshot=ref(desktopDefaults()),ready=ref(false),error=ref(''),fps=ref(0);
const character=ref<InstanceType<typeof FlameCharacter>>(),controller=shallowRef<AnimationController>();
const expression=ref<FlameExpression>('neutral'),request=ref(0),cleanups:UnlistenFn[]=[];
let disposed=false;
const settings=computed(()=>snapshot.value.settings);
function applyLifecycle(){const c=controller.value;if(c)shouldPauseDesktop(snapshot.value)?c.pause():c.resume();}
function setSnapshot(value:DesktopSnapshot){snapshot.value=value;applyLifecycle();}
function controllerReady(value:AnimationController){controller.value=value;applyLifecycle();}
function status(value:AnimationStatus){fps.value=value.fps;}
async function command(name:string){try{await invoke(name);}catch(cause){error.value=String(cause);}}
function releaseResources(){while(cleanups.length)cleanups.pop()?.();controller.value?.pause();}
onMounted(async()=>{
 if(!isTauri()){error.value='دي نافذة اختبار الديسكتوب. شغّل npm run desktop:dev لفتح بوزو على Windows.';return;}
 try{
  // Register first, then request the authoritative native snapshot. A delayed
  // registration cannot leak a listener if this component is already gone.
  const subscriptions:Promise<UnlistenFn>[]=[
   listen<DesktopSnapshot>('desktop-state',event=>{if(!disposed)setSnapshot(event.payload);}),
   listen<FlameExpression>('desktop-expression',event=>{if(!disposed){expression.value=event.payload;request.value++;void character.value?.unlockVoice();}}),
   listen<string>('desktop-error',event=>{if(!disposed)error.value=event.payload;})
  ];
  const results=await Promise.allSettled(subscriptions);
  for(const result of results)if(result.status==='fulfilled'){if(disposed)result.value();else cleanups.push(result.value);}
  const rejected=results.find(result=>result.status==='rejected');if(rejected?.status==='rejected')throw rejected.reason;
  if(disposed)return;
  setSnapshot(await invoke<DesktopSnapshot>('desktop_ready'));if(disposed)return;
  ready.value=true;await nextTick();if(!disposed)await command('desktop_show');
 }catch(cause){if(!disposed){error.value=String(cause);releaseResources();}}
});
onBeforeUnmount(()=>{disposed=true;releaseResources();});
</script>
<template>
 <main class="desktop-preview" :style="{'--character-width':`${settings.width}px`}" @contextmenu.prevent="command('desktop_menu')">
  <header class="host-controls">
   <button class="move" aria-label="تحريك نافذة بوزو" title="اسحب لتحريك النافذة" @pointerdown="event=>{if(event.button===0)void command('desktop_drag');}">⠿</button>
   <span class="host-label">BUZU <small>Phase 0 · {{fps}} FPS</small></span>
   <button aria-label="خيارات اختبار بوزو" title="خيارات الاختبار والشاشة والإخفاء" @click="command('desktop_menu')">⋯</button>
  </header>
  <div v-if="ready" class="desktop-character" :style="{height:`${settings.width*(settings.headOnly?1.27:1.6)}px`}">
   <FlameCharacter ref="character" :view="0" :outfit="settings.outfit" :body-visible="!settings.headOnly" :frame-rate="settings.fps" :voice-enabled="!settings.muted" :expression="expression" :expression-request="request" tracking-mode="head" :flame-strength="1" @ready="controllerReady" @status="status"/>
  </div>
  <div v-if="error" role="alert" class="host-error"><button aria-label="إغلاق رسالة الخطأ" @click="error=''">×</button>{{error}}</div>
 </main>
</template>
<style>
:root{font-family:'Segoe UI',sans-serif;color:#e9ddf6;background:transparent;color-scheme:dark;font-synthesis:none}*{box-sizing:border-box}html,body,#app{margin:0;width:100%;height:100%;overflow:hidden;background:transparent}button{font:inherit;cursor:pointer;color:inherit;border:0;background:transparent}button:focus-visible{outline:2px solid #e6b9ff;outline-offset:-2px;border-radius:5px}.desktop-preview{position:relative;width:100%;height:100%;padding:0 48px 24px;background:#100b18;border-radius:14px;overflow:hidden}.host-controls{height:32px;display:flex;align-items:center;justify-content:space-between;direction:ltr;gap:5px;user-select:none}.host-controls button{width:27px;height:26px;font-size:21px;line-height:1}.host-controls button:hover{background:#30213e;border-radius:6px}.host-controls .move{cursor:move;font-size:19px;color:#a28bae}.host-label{font-size:10px;letter-spacing:1px;display:flex;align-items:center;gap:9px;color:#d8c5e8}.host-label small{font-size:9px;letter-spacing:0;color:#9c85b1}.desktop-character{width:var(--character-width);margin:auto}.desktop-character .flame-artwork{display:block;width:100%;height:100%;overflow:visible}.host-error{position:absolute;inset:34px 10px 10px;margin:0;padding:12px;overflow:auto;background:#211322f5;border:1px solid #9b6577;border-radius:9px;font-size:11px;line-height:1.7;overflow-wrap:anywhere;color:#ffcba5}.host-error button{float:left;font-size:22px;line-height:1;padding:0 0 6px 6px}
</style>

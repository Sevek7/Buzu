<script setup lang="ts">
import {computed,defineAsyncComponent,nextTick,onMounted,ref,watch} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import type {FrameRateLimit} from '../animation/AnimationController';
import type {FlameOutfit} from '../flame/flameOutfit';
import type {AccessoryChoice} from '../flame/flameAccessories';
import type {CompanionPreferences} from './desktopState';
import type {WidgetLocation} from './widgets';
import PreferenceControl from './PreferenceControl.vue';
import {clampStep,isLastStep,tourSteps,type TourStepId} from './onboarding';
import {addLike,cleanName,copyProfile,daysInMonth,emptyProfile,profileMonths,withBirthdayMonth,MAX_LIKES,type Profile} from './profileForm';

// Nothing here downloads, records, fetches or changes the taskbar unless the
// user clicks that control inside the tour.
const props=defineProps<{
 prefs:CompanionPreferences;native:boolean;paused:boolean;fps:FrameRateLimit;
 outfit:FlameOutfit;accessory?:AccessoryChoice;islandShortcut:string;
 taskbar:{enabled:boolean;active:boolean|null;disabled:boolean;status:string;unavailable:string};
 startup:{enabled:boolean|null;disabled:boolean};
 /** Step to show first: 0 for a fresh tour, the paused step when resuming. */
 start?:number;
}>();
const emit=defineEmits<{edit:[path:string,value:unknown];navigate:[section:string,step:number];taskbar:[];startup:[enabled:boolean];finish:[]}>();
const StudioPreview=defineAsyncComponent(()=>import('./StudioPreview.vue'));
const index=ref(0),heading=ref<HTMLElement>(),request=ref(0);
const step=computed(()=>tourSteps[index.value]!),last=computed(()=>isLastStep(index.value));
const is=(id:TourStepId)=>step.value.id===id;

const profile=ref<Profile|null>(null),name=ref(''),nameStatus=ref(''),busy=ref(false),problem=ref('');
// "More about you" opens likes and birthday right here, so the tour stays put.
const more=ref(false),likes=ref<string[]>([]),like=ref(''),birthday=ref<Profile['birthday']>(null);
const month=computed({get:()=>birthday.value?.month??0,set:value=>{birthday.value=withBirthdayMonth(birthday.value,value);}});
const day=computed({get:()=>birthday.value?.day??1,set:value=>{if(birthday.value)birthday.value={...birthday.value,day:value};}});
const unchanged=computed(()=>{
 const base=profile.value??emptyProfile();
 return cleanName(name.value)===base.name&&JSON.stringify(likes.value)===JSON.stringify(base.likes)&&JSON.stringify(birthday.value)===JSON.stringify(base.birthday);
});
function pushLike(){likes.value=addLike(likes.value,like.value);like.value='';}
function adopt(next:Profile){profile.value=copyProfile(next);name.value=next.name;likes.value=[...next.likes];birthday.value=next.birthday&&{...next.birthday};}
const city=ref(''),cities=ref<WidgetLocation[]>([]),chosenCity=ref('');

async function go(next:number){
 index.value=clampStep(next);problem.value='';request.value++;
 await nextTick();heading.value?.focus({preventScroll:true});
}
async function run(task:()=>Promise<void>){
 if(busy.value)return;busy.value=true;problem.value='';
 try{await task();}catch(cause){problem.value=String(cause);}finally{busy.value=false;}
}
const saveName=()=>run(async()=>{
 if(like.value.trim())pushLike();
 const text=cleanName(name.value),base=profile.value??emptyProfile();
 const next:Profile={...base,name:text,likes:[...likes.value],birthday:birthday.value&&{...birthday.value}};
 adopt(props.native?await invoke<Profile>('profile_save',{profile:next}):next);
 nameStatus.value=text?`Nice to meet you, ${text}!`:more.value?'Saved on this device.':'Name cleared.';
});
const findCity=()=>run(async()=>{
 cities.value=props.native?await invoke<WidgetLocation[]>('widgets_geocode',{query:city.value}):[];
 if(!cities.value.length)problem.value='No city found with that name.';
});
const useCity=(location:WidgetLocation)=>run(async()=>{
 await invoke('widgets_set_location',{location});
 if(!props.prefs.widgetWeather)emit('edit','companion.widgetWeather',true);
 chosenCity.value=location.name;cities.value=[];city.value='';
});
function keydown(event:KeyboardEvent){
 if(event.key==='Escape'){event.preventDefault();event.stopPropagation();emit('finish');}
}
function open(section:string){emit('navigate',section,index.value);}
watch(()=>props.prefs.privacy,privacy=>{if(privacy){profile.value=null;likes.value=[];birthday.value=null;like.value='';more.value=false;cities.value=[];}});
onMounted(async()=>{
 await go(props.start??0);
 if(!props.native||props.prefs.privacy)return;
 try{const result=await invoke<{profile:Profile}>('profile_get');adopt(result.profile);}catch{/* The step still lets the user type a name. */}
});
</script>

<template>
 <div class="tour-backdrop">
  <section class="tour" role="dialog" aria-modal="true" aria-labelledby="tour-title" aria-describedby="tour-progress" @keydown="keydown">
   <div class="tour-art" aria-hidden="true">
    <StudioPreview v-if="!prefs.privacy" :outfit="outfit" :accessory="accessory" :color="prefs.colors[outfit]" :view="0" :head-only="false"
     :expression="step.expression" :request="request" :fps="fps" :paused="paused" :idle-motion="prefs.idleMotion" :reduced-motion="prefs.reducedMotion"/>
    <img v-else :src="`/wardrobe-thumbnails/${outfit}.png`" alt="" width="112" height="160">
   </div>
   <div class="tour-body">
    <p id="tour-progress" class="tour-count">Step {{index+1}} of {{tourSteps.length}}</p>
    <h1 id="tour-title" ref="heading" tabindex="-1">{{step.title}}</h1>

    <template v-if="is('hello')">
     <p>I live in a small Dynamic Island at the top of your screen. Hover it (or press <kbd>{{islandShortcut}}</kbd>) to open Home, chat and quick settings.</p>
     <ul>
      <li>Drag me out of the island to float anywhere on your desktop; drop me on the island to dock again.</li>
      <li>Click me and I react. Right-click me for outfits, sizes and more.</li>
      <li><strong>Peek</strong> tucks me into a tiny tab at the screen edge when you need the space.</li>
     </ul>
    </template>

    <template v-else-if="is('about')">
     <p>I only know what you type here. It stays in a file on this device, and you can change it or make me forget it any time in <strong>About You</strong> in Settings.</p>
     <p v-if="prefs.privacy" class="inline-note">Privacy Shield is on, so I won’t ask right now.</p>
     <form v-else class="context-form" @submit.prevent="saveName">
      <label>What should I call you? <small>(optional)</small><input v-model="name" dir="auto" maxlength="40" :disabled="busy" placeholder="Your name or nickname" autocomplete="off"></label>
      <template v-if="more">
       <label>Things you like <small>(optional)</small><input v-model="like" dir="auto" maxlength="32" :disabled="busy||likes.length>=MAX_LIKES"
        :placeholder="likes.length>=MAX_LIKES?'You can keep up to 12':'e.g. coffee, football — press Enter'" @keydown.enter.prevent="pushLike" @keydown="$event.key===','&&($event.preventDefault(),pushLike())"></label>
       <ul v-if="likes.length" class="tour-likes" aria-label="Things you like">
        <li v-for="(item,i) in likes" :key="item"><span dir="auto">{{item}}</span><button type="button" :aria-label="`Remove ${item}`" :disabled="busy" @click="likes.splice(i,1)">×</button></li>
       </ul>
       <div class="tour-birthday">
        <label>Birthday month <small>(optional)</small><select v-model.number="month" :disabled="busy"><option :value="0">Not set</option><option v-for="(label,i) in profileMonths" :key="label" :value="i+1">{{label}}</option></select></label>
        <label>Day<select v-model.number="day" :disabled="busy||!birthday"><option v-for="d in daysInMonth(month||1)" :key="d" :value="d">{{d}}</option></select></label>
       </div>
      </template>
      <div class="button-row"><button class="primary" :disabled="busy||(unchanged&&!like.trim())">{{more?'Save':'Save name'}}</button><button v-if="!more" type="button" @click="more=true">More about you…</button></div>
     </form>
     <p v-if="nameStatus" class="inline-note" role="status">{{nameStatus}}</p>
    </template>

    <template v-else-if="is('chat')">
     <p>Open the island’s Chat tab to talk with me. Replies come from a model you choose: a local one that runs on this PC, or a cloud provider you connect yourself.</p>
     <ul>
      <li><strong>AI Models</strong> sets up the local model (a one-time download you start) or a cloud key.</li>
      <li><strong>Voice &amp; Audio</strong> can turn on a voice shortcut such as <kbd>Ctrl + `</kbd>: speak, and I transcribe on this PC.</li>
      <li><strong>Voice Assistant</strong> lets you say “Buzu” and ask me to handle files, or press the <strong>Explain</strong> button (the scan icon in Chat, or Ctrl+Alt+X) and draw over anything on any screen for me to explain.</li>
     </ul>
     <p class="inline-note">Nothing downloads and the microphone stays off until you choose.</p>
     <div class="button-row"><button type="button" @click="open('models')">Open AI Models</button><button type="button" @click="open('voice')">Open Voice &amp; Audio</button></div>
    </template>

    <template v-else-if="is('taskbar')">
     <p>I can replace the Windows taskbar with my own: pinned apps, open windows, the tray and my star button. Right-click the star for the same menu as <kbd>Win + X</kbd>.</p>
     <p class="inline-note">Press <kbd>Ctrl + Alt + Shift + F11</kbd> any time to bring back the Windows taskbar.</p>
     <div class="tour-switch">
      <span><strong>Buzu taskbar</strong><small role="status">{{taskbar.unavailable||taskbar.status}}</small></span>
      <button class="switch" type="button" role="switch" aria-label="Buzu taskbar" :aria-checked="taskbar.enabled" :disabled="taskbar.disabled" @click="emit('taskbar')"><span/></button>
     </div>
    </template>

    <template v-else-if="is('widgets')">
     <p>The island’s Home can show the weather, CPU &amp; memory and a countdown. My mood follows the day too: sleepy late at night, bright in the morning, a little tired when the battery is low.</p>
     <p v-if="prefs.privacy" class="inline-note">Privacy Shield is on, so weather can’t be set up now.</p>
     <template v-else-if="native">
      <p v-if="chosenCity" class="inline-note" role="status">Weather is on for {{chosenCity}}.</p>
      <form class="context-form" @submit.prevent="findCity">
       <label>Your city for weather <small>(optional)</small><input v-model="city" dir="auto" maxlength="80" :disabled="busy" placeholder="e.g. Cairo" autocomplete="off"></label>
       <div class="button-row"><button class="primary" :disabled="busy||city.trim().length<2">Search</button></div>
      </form>
      <ul v-if="cities.length" class="context-list" aria-label="Matching cities">
       <li v-for="item in cities" :key="`${item.latitude},${item.longitude}`"><p dir="auto">{{item.name}}<small v-if="item.detail"> · {{item.detail}}</small></p><div class="button-row"><button type="button" :disabled="busy" @click="useCity(item)">Use this city</button></div></li>
      </ul>
      <p class="inline-note">Search sends only the name you type to Open-Meteo.com (CC BY 4.0).</p>
     </template>
     <PreferenceControl label="Mood follows time and battery" :value="prefs.mood" @change="emit('edit','companion.mood',$event)"/>
    </template>

    <template v-else-if="is('privacy')">
     <p><strong>Privacy Shield</strong> (the shield button at the top of Settings) hides personal context, silences me and stops chat, voice and computer actions at once.</p>
     <p>Local models keep conversations on this PC. Cloud providers receive what you send only after you connect them, and your About You details go to them only if you allow it.</p>
     <PreferenceControl label="Start Buzu with Windows" help="Open Buzu when you sign in." :value="startup.enabled" :disabled="startup.disabled" @change="emit('startup',$event===true)"/>
     <PreferenceControl label="Check for updates automatically" help="At most once a day from Buzu’s GitHub releases. Nothing installs until you choose Install." :value="prefs.autoUpdate" @change="emit('edit','companion.autoUpdate',$event)"/>
    </template>

    <template v-else>
     <p>That’s the tour. A few tips:</p>
     <ul>
      <li>Right-click me for outfits, Peek, Hide and Settings.</li>
      <li>Right-click the star on my taskbar for the <kbd>Win + X</kbd> menu.</li>
      <li>Change outfits and colors in <strong>Studio</strong>.</li>
      <li>See this tour again from <strong>Overview</strong>.</li>
     </ul>
    </template>

    <p v-if="problem" class="dashboard-alert" role="alert">{{problem}}</p>
    <div class="tour-dots" aria-hidden="true"><span v-for="(item,i) in tourSteps" :key="item.id" :class="{current:i===index,seen:i<index}"/></div>
    <div class="tour-actions">
     <button type="button" class="text-button" @click="emit('finish')">{{last?'Close':'Skip tour'}}</button>
     <span/>
     <button v-if="index>0" type="button" @click="go(index-1)">Back</button>
     <button v-if="!last" type="button" class="primary" @click="go(index+1)">Next</button>
     <button v-else type="button" class="primary" @click="emit('finish')">Start using Buzu</button>
    </div>
   </div>
  </section>
 </div>
</template>

<style scoped>
.tour-backdrop{position:fixed;inset:0;z-index:50;display:grid;place-items:center;padding:24px;background:color-mix(in srgb,#000 45%,transparent)}
.tour{display:grid;grid-template-columns:minmax(180px,240px) minmax(0,1fr);gap:24px;width:min(760px,100%);max-height:100%;overflow:auto;padding:24px;border-radius:22px;border:1px solid var(--line,transparent);background:linear-gradient(var(--surface,transparent),var(--surface,transparent)),var(--canvas,#1c1b22);color:var(--ink,inherit);box-shadow:0 24px 70px rgb(0 0 0 / .45)}
.tour-art{display:grid;place-items:center;min-height:260px;border-radius:18px;background:color-mix(in srgb,currentColor 6%,transparent);overflow:hidden}
.tour-art :deep(svg){width:100%;height:auto;max-height:320px}
.tour-body{display:flex;flex-direction:column;gap:10px;min-width:0}
.tour-body h1{margin:0;font-size:24px;outline:none}
.tour-body p,.tour-body ul{margin:0;line-height:1.5}
.tour-body ul{padding-inline-start:20px;display:grid;gap:4px}
.tour-count{opacity:.7;font-size:12px;text-transform:uppercase;letter-spacing:.06em}
.tour-switch{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:10px 12px;border-radius:12px;background:color-mix(in srgb,currentColor 6%,transparent)}
.tour-switch span{display:flex;flex-direction:column}
.tour-switch small{opacity:.72}
.tour-dots{display:flex;gap:6px;margin-top:auto;padding-top:8px}
.tour-dots span{width:7px;height:7px;border-radius:50%;background:currentColor;opacity:.25}
.tour-dots .seen{opacity:.5}
.tour-dots .current{opacity:1;width:18px;border-radius:4px}
.tour-actions{display:flex;align-items:center;gap:8px}
.tour-actions>span{flex:1}
.tour-likes{display:flex;flex-wrap:wrap;gap:6px;margin:0;padding:0!important;list-style:none}
.tour-likes li{display:inline-flex;align-items:center;gap:4px;padding:3px 4px 3px 10px;border-radius:999px;background:color-mix(in srgb,currentColor 10%,transparent)}
.tour-likes button{min-width:0;padding:0 6px;border:0;background:none;color:inherit;cursor:pointer;line-height:1.4}
.tour-birthday{display:grid;grid-template-columns:2fr 1fr;gap:10px}
@media (max-width:640px){.tour{grid-template-columns:1fr}.tour-art{min-height:180px}}
@media (prefers-reduced-motion:reduce){.tour-dots .current{transition:none}}
</style>

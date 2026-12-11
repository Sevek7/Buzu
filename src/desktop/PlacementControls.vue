<script setup lang="ts">
import {computed,reactive,ref,watch} from 'vue';
import type {DesktopSnapshot} from './desktopState';
import {validAppId,diagnosticReport,type AppProfile} from './desktopPolicy';
import PreferenceControl from './PreferenceControl.vue';
import SettingsGroup from './SettingsGroup.vue';
const props=defineProps<{snapshot:DesktopSnapshot;native:boolean;section:'layout'|'profiles'|'diagnostics'}>();
const emit=defineEmits<{edit:[key:string,value:unknown];command:[name:string,args?:Record<string,unknown>]}>();
const prefs=computed(()=>props.snapshot.settings.desktop),runtime=computed(()=>props.snapshot.desktop);
const gameMetricControls=[
 {key:'fps',label:'FPS'}, {key:'cpu',label:'CPU'}, {key:'gpu',label:'GPU'}, {key:'ram',label:'RAM'},
 {key:'cpuTemp',label:'CPU temperature',help:'Uses the CPU sensor published by Libre Hardware Monitor. An unavailable sensor shows a dash.'},
 {key:'gpuTemp',label:'GPU temperature',help:'Uses the high-performance graphics adapter’s temperature when the driver supplies it.'},
] as const;
const gameEntry=ref(''),gameMessage=ref('');
const gameApps=computed(()=>prefs.value.gameApps??[]);
function addGame(){gameMessage.value='';const app=gameEntry.value.trim().toLowerCase();if(!validAppId(app)){gameMessage.value='Enter the game’s program name, for example game.exe. Paths are not needed.';return;}if(gameApps.value.includes(app)){gameEntry.value='';return;}if(gameApps.value.length>=50){gameMessage.value='Up to 50 games.';return;}emit('edit','desktop.gameApps',[...gameApps.value,app]);gameEntry.value='';}
function addCurrentGame(){if(runtime.value.activeApp){gameEntry.value=runtime.value.activeApp;addGame();}}
const zone=reactive({x:0,y:0,width:25,height:15}),message=ref(''),report=ref<Record<string,unknown>|null>(null),busy=ref(false);
const draft=reactive<AppProfile>({app:'',mode:'island',placement:'free',width:220,headOnly:true,x:.5,y:0,gameMode:false});
watch(()=>props.snapshot.settings.companion.privacy,value=>{if(value){draft.app='';report.value=null;message.value='';}});
function current(){Object.assign(draft,{app:runtime.value.activeApp??'',mode:runtime.value.mode,placement:runtime.value.placement,width:runtime.value.width,headOnly:runtime.value.headOnly,x:runtime.value.x,y:runtime.value.y,gameMode:prefs.value.profiles.find(p=>p.app===runtime.value.activeApp)?.gameMode??false});}
function saveProfile(){message.value='';if(!validAppId(draft.app)){message.value='Enter an application filename, for example Code.exe. Paths are not needed.';return;}const app=draft.app.trim().toLowerCase(),list=prefs.value.profiles.filter(p=>p.app!==app);if(list.length>=16){message.value='Keep up to 16 app profiles.';return;}emit('edit','desktop.profiles',[...list,{...draft,app}]);message.value='Profile saved. It applies when this app becomes active and profiles are enabled.';}
function addZone(){if(prefs.value.zones.length>=8)return;if(!Object.values(zone).every(Number.isFinite)){message.value='Use numbers between 0 and 100 for each area.';return;}const x=Math.max(0,Math.min(95,zone.x))/100,y=Math.max(0,Math.min(95,zone.y))/100;emit('edit','desktop.zones',[...prefs.value.zones,{x,y,width:Math.max(.03,Math.min(1-x,zone.width/100)),height:Math.max(.03,Math.min(1-y,zone.height/100))}]);}
async function diagnose(){busy.value=true;try{const {invoke}=await import('@tauri-apps/api/core');report.value=props.native?diagnosticReport(await invoke<Record<string,unknown>>('desktop_diagnostics')):{format:'buzu-diagnostics',mode:runtime.value.mode,placement:runtime.value.placement,native:'Browser preview; Windows diagnostics unavailable'};}catch(e){message.value=String(e);}finally{busy.value=false;}}
function download(){if(!report.value)return;const url=URL.createObjectURL(new Blob([JSON.stringify(report.value,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='buzu-diagnostics.json';a.click();setTimeout(()=>URL.revokeObjectURL(url),0);}
</script>
<template>
 <template v-if="section==='layout'">
  <SettingsGroup title="Island or companion" icon="layout"><p class="group-intro">Pull Buzu out by dragging his head, then move him around your selected screen. Dock returns him to the island.</p>
   <PreferenceControl label="Companion mode" kind="select" :value="prefs.mode" :options="[{id:'island',label:'Dynamic Island'},{id:'floating',label:'Floating companion'}]" @change="emit('edit','desktop.mode',$event)"/>
   <PreferenceControl label="Floating size" help="Independent of the compact island. Also available in Quick settings and Buzu's right-click menu." kind="range" :value="prefs.floatingSize" :min="80" :max="280" @change="emit('edit','desktop.floatingSize',Number($event))"/>
   <div class="placement-status"><span class="local-dot"/><span>{{runtime.mode==='floating'?'Floating companion':'Dynamic Island'}} · {{runtime.reason}}</span></div>
   <div class="button-row"><button @click="emit('command','desktop_mode',{mode:runtime.mode==='floating'?'island':'floating'})">{{runtime.mode==='floating'?'Dock Buzu':'Detach Buzu'}}</button><button @click="emit('command','desktop_manual_global')">Use global for this app</button><button v-if="runtime.manualOverride" @click="emit('command','desktop_use_global')">Resume app rules</button></div>
   <PreferenceControl label="Placement" kind="select" :value="prefs.placement" :options="[{id:'free',label:'Free placement'},{id:'smart',label:'Smart placement'}]" @change="emit('edit','desktop.placement',$event)"/>
   <PreferenceControl label="Quick passes make room" help="In Smart placement, a fast pointer pass tucks Buzu to the edge. A slow hover opens the island. Your shortcut always brings him back." :value="prefs.quickPass" @change="emit('edit','desktop.quickPass',$event)"/>
   <PreferenceControl label="Step aside for full-screen apps" help="In Smart placement, use a small edge tab until you return. Directly opening Buzu overrides this for the current app." :value="prefs.fullscreenPeek" @change="emit('edit','desktop.fullscreenPeek',$event)"/>
   <PreferenceControl label="Game mode" help="When a game fills the screen, Buzu goes to the tray, hides his taskbar and stays silent: no sounds, voice, bubbles or listening for “Buzu”. Everything comes back when the game closes. Detects Steam games, games Windows recognizes and exclusive full-screen games, plus your list below." :disabled="!native" :value="prefs.autoGameMode" @change="emit('edit','desktop.autoGameMode',$event)"/>
   <div v-if="prefs.autoGameMode" class="game-list">
    <p class="inline-note">More games: add a game’s program name if Buzu doesn’t notice it by himself.</p>
    <div class="policy-list-row" v-for="app in gameApps" :key="app"><div><strong>{{app}}</strong></div><div class="button-row"><button :aria-label="`Remove ${app} from games`" @click="emit('edit','desktop.gameApps',gameApps.filter(x=>x!==app))">Remove</button></div></div>
    <div class="button-row"><input v-model="gameEntry" class="game-entry" type="text" maxlength="64" placeholder="game.exe" aria-label="Game program name" :disabled="!native" @keydown.enter.prevent="addGame"><button :disabled="!native||!gameEntry.trim()" @click="addGame">Add game</button><button v-if="runtime.activeApp&&!gameApps.includes(runtime.activeApp)" :disabled="!native" @click="addCurrentGame">Add {{runtime.activeApp}}</button></div>
    <p v-if="gameMessage" class="inline-note" role="status">{{gameMessage}}</p>
    <div v-if="runtime.gaming" class="placement-status"><span class="local-dot"/><span>Game mode is on now</span></div>
   </div>
   <PreferenceControl label="Game performance overlay" help="Show your selected metrics over the game. Pin the overlay to pass clicks through." :disabled="!native" :value="prefs.gamePerformance" @change="emit('edit','desktop.gamePerformance',$event)"/>
   <template v-if="prefs.gamePerformance">
    <PreferenceControl v-for="metric in gameMetricControls" :key="metric.key" :label="metric.label" :help="'help' in metric ? metric.help : undefined" :value="prefs.gameMetrics[metric.key]" @change="emit('edit',`desktop.gameMetrics.${metric.key}`,$event as boolean)"/>
    <div class="button-row"><button :disabled="!native||!Object.values(prefs.gameMetrics).some(Boolean)" @click="emit('command','desktop_move_game_overlay')">Move game overlay</button></div>
   </template>
   <PreferenceControl label="Reserve workspace above apps" help="Optional Windows AppBar. Maximized apps leave room for the island, including while Buzu floats. Released while hidden or at the edge; quick-pass yielding pauses while reserved." :disabled="!native" :value="prefs.reserveTop" @change="emit('edit','desktop.reserveTop',$event)"/>
   <p class="inline-note">Smart placement uses window bounds, not screen contents. It cannot identify every button in every app. App observation stops when hidden, suspended or protected by Privacy Shield.</p>
  </SettingsGroup>
  <SettingsGroup title="Keep these areas clear" icon="layout"><p class="group-intro">Up to eight rectangles, as percentages of the selected screen's work area. Smart placement chooses a safe location, or stays at the edge when none fits.</p>
   <svg class="zone-map" viewBox="0 0 400 200" role="img" aria-label="Forbidden areas on the selected screen"><rect x="1" y="1" width="398" height="198" rx="10" fill="var(--canvas)" stroke="var(--control-line)"/><rect v-for="(r,i) in prefs.zones" :key="i" :x="r.x*400" :y="r.y*200" :width="r.width*400" :height="r.height*200" rx="3" fill="var(--accent-line)" fill-opacity=".65" stroke="var(--accent)"/><text x="200" y="108" text-anchor="middle" fill="var(--ink)" font-size="13">Selected screen</text></svg>
   <div class="zone-inputs"><label v-for="key in (['x','y','width','height'] as const)" :key="key">{{{x:'Left %',y:'Top %',width:'Width %',height:'Height %'}[key]}}<input v-model.number="zone[key]" type="number" min="0" max="100" step="5"></label></div>
   <div class="button-row"><button :disabled="prefs.zones.length>=8" @click="addZone">Add area</button><button :disabled="!prefs.zones.length" @click="emit('edit','desktop.zones',[])">Clear areas</button></div>
   <div v-for="(r,i) in prefs.zones" :key="i" class="policy-list-row"><span>Area {{i+1}} · {{Math.round(r.x*100)}}%, {{Math.round(r.y*100)}}% · {{Math.round(r.width*100)}} × {{Math.round(r.height*100)}}%</span><button :aria-label="`Remove area ${i+1}`" @click="emit('edit','desktop.zones',prefs.zones.filter((_,n)=>n!==i))">Remove</button></div>
  </SettingsGroup>
 </template>
 <template v-else-if="section==='profiles'">
  <SettingsGroup title="One setup for each app" icon="profiles"><p class="group-intro">Match an application filename. Buzu waits for app switching to settle, then applies the saved mode, size and position. Your global setup stays intact.</p>
   <PreferenceControl label="Enable per-app profiles" help="Locally observes the active app's filename and window bounds. No window titles, content, screenshots or activity history. Privacy Shield pauses it." :disabled="snapshot.settings.companion.privacy" :value="prefs.profilesEnabled" @change="emit('edit','desktop.profilesEnabled',$event)"/>
   <template v-if="!snapshot.settings.companion.privacy">
   <p class="inline-note">{{runtime.activeApp?`Last external app: ${runtime.activeApp}`:'Enable profiles to identify apps, or switch to an app to refresh.'}}</p>
   <div class="button-row"><button :disabled="!runtime.activeApp" @click="current">Use current app and setup</button><button @click="emit('command','desktop_manual_global')">Use global for now</button><button v-if="runtime.manualOverride" @click="emit('command','desktop_use_global')">Resume app rules</button></div>
   <form class="profile-editor" @submit.prevent="saveProfile"><label>Application filename<input v-model="draft.app" placeholder="Code.exe" maxlength="96" required></label>
    <PreferenceControl label="Game mode" help="Send Buzu to the tray when this app is maximized or full-screen. Buzu returns after the game closes." :disabled="!native" :value="draft.gameMode??false" @change="draft.gameMode=$event as boolean"/>
    <PreferenceControl label="Mode" kind="select" :value="draft.mode" :options="[{id:'island',label:'Island'},{id:'floating',label:'Floating'}]" @change="draft.mode=$event as AppProfile['mode']"/>
    <PreferenceControl label="Placement" kind="select" :value="draft.placement" :options="[{id:'free',label:'Free'},{id:'smart',label:'Smart'}]" @change="draft.placement=$event as AppProfile['placement']"/>
    <PreferenceControl label="Buzu size" kind="select" :value="draft.width" :options="[80,110,140,160,180,220,280].map(id=>({id,label:`${id} px`}))" @change="draft.width=Number($event)"/>
    <PreferenceControl label="Head only" :value="draft.headOnly" @change="draft.headOnly=$event as boolean"/>
    <PreferenceControl label="Horizontal position" kind="range" :value="Math.round(draft.x*100)" :min="0" :max="100" @change="draft.x=Number($event)/100"/>
    <PreferenceControl label="Vertical position" kind="range" :value="Math.round(draft.y*100)" :min="0" :max="100" @change="draft.y=Number($event)/100"/>
    <button class="primary" type="submit">Save app profile</button></form>
   <div v-for="p in prefs.profiles" :key="p.app" class="policy-list-row"><div><strong>{{p.app}}</strong><small v-if="p.gameMode">Game mode · Hide to tray</small><small v-else>{{p.mode}} · {{p.placement}} · {{p.width}} px · {{p.headOnly?'Head only':'Full body'}}</small></div><div class="button-row"><button @click="Object.assign(draft,{...p,gameMode:p.gameMode??false})">Edit</button><button :aria-label="`Remove ${p.app} profile`" @click="emit('edit','desktop.profiles',prefs.profiles.filter(x=>x.app!==p.app))">Remove</button></div></div>
   </template><p v-else class="inline-note">App identities are hidden while Privacy Shield is on.</p>
  </SettingsGroup>
 </template>
 <template v-else><SettingsGroup title="A local health check" icon="diagnostics"><p class="group-intro">Generate a report when you need it. Nothing runs continuously or uploads. App names, screen IDs, positions and saved profiles are excluded from this report.</p><div class="button-row"><button class="primary" :disabled="busy" @click="diagnose">{{busy?'Checking…':'Run diagnostics'}}</button><button :disabled="!report" @click="download">Export redacted report</button></div><dl v-if="report" class="diagnostic-values"><template v-for="(value,key) in report" :key="key"><dt>{{key}}</dt><dd>{{typeof value==='object'?JSON.stringify(value):value}}</dd></template></dl></SettingsGroup></template>
 <p v-if="message" class="inline-note" role="status">{{message}}</p>
</template>
<style scoped>
.placement-status{display:flex;gap:10px;align-items:center;color:var(--muted);font-size:12px;margin:14px 0}.zone-map{display:block;width:min(400px,100%);margin:20px 0}.zone-inputs{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px;margin:15px 0}.zone-inputs label,.profile-editor>label{display:flex;flex-direction:column;gap:8px;font-size:12px;color:var(--muted)}.zone-inputs input,.profile-editor input{width:100%;background:var(--canvas);color:var(--ink);border:1px solid var(--control-line);border-radius:7px;padding:9px}.profile-editor{margin:25px 0;padding:20px;border:1px solid var(--line);border-radius:12px}.profile-editor>.primary{margin-top:15px}.policy-list-row{display:flex;align-items:center;justify-content:space-between;gap:12px;border-bottom:1px solid var(--line);padding:16px 0;font-size:12px}.policy-list-row small{display:block;color:var(--muted);margin-top:6px}.diagnostic-values{display:grid;grid-template-columns:minmax(110px,1fr) minmax(0,2fr);gap:0;margin-top:24px;font-size:12px}.diagnostic-values dt,.diagnostic-values dd{margin:0;border-bottom:1px solid var(--line);padding:12px 0;overflow-wrap:anywhere}.diagnostic-values dt{color:var(--muted)}@media(max-width:650px){.zone-inputs{grid-template-columns:repeat(2,minmax(0,1fr))}.policy-list-row{align-items:flex-start;flex-direction:column}}
</style>

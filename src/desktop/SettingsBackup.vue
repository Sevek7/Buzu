<script setup lang="ts">
import {computed,ref} from 'vue';
import {invoke} from '@tauri-apps/api/core';
import {appVersion} from 'virtual:buzu-release-notes';
import SettingsGroup from './SettingsGroup.vue';
import type {DesktopSettings} from './desktopState';
import type {SettingsPatch} from './settingsSession';
import {readDockPreferences,updateDockPreferences,type DockTheme} from './dockPreferences';
import {backupPreferenceLabels,buildSettingsPackage,changedSettings,describePreference,extrasSummary,newMacros,portableMacros,readSettingsPackage,type ExtrasSection,type SettingsExtras,type SettingsPackage} from './settingsBackup';

/** Settings → Privacy & Data: one .buzu-settings.json file through Windows' own Save/Open dialogs. */
const props=defineProps<{settings:DesktopSettings;pending:number;privacy:boolean;update:(patch:SettingsPatch)=>Promise<void>}>();
const includeAbout=ref(false),busy=ref(false),error=ref(''),notice=ref('');
const pkg=ref<SettingsPackage|null>(null),existingMacros=ref<string[]>([]),chosen=ref(new Set<ExtrasSection>());
const changes=computed(()=>pkg.value?changedSettings(props.settings,pkg.value.values):[]);
const sections=computed(()=>pkg.value?extrasSummary(pkg.value.extras,existingMacros.value):[]);
const nothing=computed(()=>!changes.value.length&&!sections.value.some(s=>chosen.value.has(s.section)));
const today=()=>{const d=new Date();return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')}`;};
async function optional<T>(name:string,args?:Record<string,unknown>):Promise<T|undefined>{try{return await invoke<T>(name,args);}catch{return undefined;}}

async function gather():Promise<{extras:SettingsExtras;skipped:string[]}>{
 const extras:SettingsExtras={},skipped:string[]=[];
 const dock=readDockPreferences();
 extras.taskbar={theme:dock.theme,contextControls:dock.contextControls,keepOpenAppsInModes:dock.keepOpenAppsInModes,magnifyIcons:dock.magnifyIcons,suggestions:dock.suggestions.enabled};
 const [pomodoro,reactions,wake,speech,chat,actions]=await Promise.all([
  optional<{settings:SettingsExtras['focusTimer']}>('pomodoro_state'),
  optional<{config:SettingsExtras['notificationReactions']}>('notify_state'),
  optional<{config:SettingsExtras['voiceAssistant']}>('wake_settings'),
  optional<{config:{language:string;shortcutEnabled:boolean;shortcutMode:'toggle'|'hold';dictationEnabled:boolean}}>('speech_settings'),
  optional<{retentionDays:number;runtimeIdleSeconds:number;error?:string|null}>('chat_policy'),
  optional<{recipes:{name:string;steps:{kind:string}[]}[]}>('actions_state'),
 ]);
 if(pomodoro)extras.focusTimer={...pomodoro.settings!};else skipped.push('focus timer');
 if(reactions?.config){const c=reactions.config;extras.notificationReactions={enabled:c.enabled,allApps:c.allApps,showText:c.showText,apps:c.apps.map(a=>({id:a.id,name:a.name}))};}else skipped.push('notification reactions');
 if(wake?.config){const c=wake.config;extras.voiceAssistant={wakeWord:c.wakeWord,sensitivity:c.sensitivity,cueSound:c.cueSound,denyList:[...c.denyList]};}else skipped.push('Voice Assistant');
 if(speech?.config){const c=speech.config;extras.speech={language:c.language,shortcutEnabled:c.shortcutEnabled,shortcutMode:c.shortcutMode,dictationEnabled:c.dictationEnabled};}else skipped.push('voice input');
 if(chat&&!chat.error)extras.chat={retentionDays:chat.retentionDays,runtimeIdleSeconds:chat.runtimeIdleSeconds};else skipped.push('chat history settings');
 if(actions){const {macros,skippedSteps}=portableMacros(actions.recipes);if(macros.length)extras.macros=macros;if(skippedSteps)skipped.push(`${skippedSteps} macro step${skippedSteps===1?'':'s'} that open apps or use integrations`);}else skipped.push('macros');
 if(includeAbout.value){
  const profile=await optional<{profile:SettingsExtras['aboutYou']}>('profile_get');
  if(profile?.profile){const p=profile.profile;extras.aboutYou={name:p.name,likes:[...p.likes],birthday:p.birthday&&{month:p.birthday.month,day:p.birthday.day},shareWithCloud:p.shareWithCloud};}else skipped.push('About You');
  const widgets=await optional<{location:SettingsExtras['weatherCity']|null}>('widgets_state');
  if(widgets?.location){const l=widgets.location;extras.weatherCity={name:l.name,detail:l.detail,latitude:l.latitude,longitude:l.longitude};}
 }
 return {extras,skipped};
}
async function backUp(){
 if(busy.value)return;busy.value=true;error.value='';notice.value='';
 try{
  const {extras,skipped}=await gather();
  const contents=buildSettingsPackage({settings:props.settings,extras,app:appVersion,created:new Date()});
  const saved=await invoke<string|null>('settings_backup_save',{contents,suggested:`Buzu settings ${today()}`});
  if(saved)notice.value=`Saved “${saved}”. API keys, chats, recordings, notification contents, screen positions, shortcuts and app paths are not included${includeAbout.value?'':', and neither is About You'}.${skipped.length?` Left out: ${skipped.join(', ')}.`:''}`;
 }catch(cause){error.value=String(cause);}
 finally{busy.value=false;}
}
async function choose(){
 if(busy.value)return;busy.value=true;error.value='';notice.value='';pkg.value=null;
 try{
  const text=await invoke<string|null>('settings_backup_open');
  if(text===null)return;
  const parsed=readSettingsPackage(text);
  const actions=parsed.extras.macros?await optional<{recipes:{name:string}[]}>('actions_state'):undefined;
  existingMacros.value=actions?.recipes.map(r=>r.name)??[];
  chosen.value=new Set(extrasSummary(parsed.extras,existingMacros.value).map(s=>s.section));
  pkg.value=parsed;
 }catch(cause){error.value=String(cause);}
 finally{busy.value=false;}
}
function toggle(section:ExtrasSection){const next=new Set(chosen.value);if(!next.delete(section))next.add(section);chosen.value=next;}

async function apply(){
 const p=pkg.value;if(!p||busy.value)return;busy.value=true;error.value='';notice.value='';
 const done:string[]=[],failed:string[]=[],notes:string[]=[];
 const step=async(label:string,run:()=>Promise<unknown>)=>{try{await run();done.push(label);}catch(cause){failed.push(`${label} (${String(cause).replace(/^Error:\s*/,'')})`);}};
 const on=(section:ExtrasSection)=>chosen.value.has(section)&&p.extras[section]!==undefined;
 const x=p.extras;
 if(changes.value.length)await step('preferences',()=>props.update(Object.fromEntries(changes.value)));
 if(on('taskbar'))await step('taskbar look',async()=>{const t=x.taskbar!;updateDockPreferences({theme:t.theme as DockTheme,contextControls:t.contextControls,keepOpenAppsInModes:t.keepOpenAppsInModes,magnifyIcons:t.magnifyIcons,suggestions:{...readDockPreferences().suggestions,enabled:t.suggestions}});});
 if(on('focusTimer'))await step('focus timer',()=>invoke('pomodoro_settings',{settings:x.focusTimer}));
 if(on('notificationReactions'))await step('notification reactions',()=>invoke('notify_configure',{config:x.notificationReactions}));
 if(on('voiceAssistant'))await step('Voice Assistant',async()=>{const latest=await invoke<{revision:number}>('wake_settings');await invoke('wake_configure',{config:x.voiceAssistant,revision:latest.revision});});
 if(on('speech'))await step('voice input',async()=>{const latest=await invoke<{config:Record<string,unknown>;revision:number}>('speech_settings');await invoke('speech_configure',{config:{...latest.config,...x.speech},revision:latest.revision});});
 if(on('chat'))await step('chat settings',async()=>{
  const c=x.chat!,doomed=await invoke<number>('chat_policy_preview',{retentionDays:c.retentionDays});
  if(doomed>0)notes.push(`Chat history kept at your current setting: ${c.retentionDays} days would delete ${doomed} conversation${doomed===1?'':'s'} now. Change it in Chat history below if you want that.`);
  await invoke('chat_policy_set',{retentionDays:doomed>0?null:c.retentionDays,runtimeIdleSeconds:c.runtimeIdleSeconds,confirmDeletion:false});
 });
 if(on('macros'))await step('macros',async()=>{
  const current=await invoke<{recipes:{name:string}[]}>('actions_state');
  for(const macro of newMacros(x.macros!,current.recipes.map(r=>r.name)))await invoke('actions_save',{recipe:{id:null,name:macro.name,steps:macro.steps}});
 });
 if(on('aboutYou'))await step('About You',()=>invoke('profile_save',{profile:x.aboutYou}));
 if(on('weatherCity'))await step('weather city',()=>invoke('widgets_set_location',{location:x.weatherCity}));
 busy.value=false;
 if(failed.length)error.value=`Couldn’t restore: ${failed.join('; ')}.`;
 notice.value=[done.length?`Restored ${done.join(', ')}.`:'',...notes].filter(Boolean).join(' ');
 if(!failed.length)pkg.value=null;
}
</script>

<template>
 <SettingsGroup title="Backup & restore" icon="privacy">
  <p class="group-intro">Save all your Buzu settings in one file and restore them here or on another PC: appearance, island and taskbar, widgets, focus timer, macros, notification reactions, Voice Assistant and voice input preferences. API keys, conversations, recordings, notification contents, screen positions, global shortcuts and app paths are never included.</p>
  <label class="backup-check"><input v-model="includeAbout" type="checkbox" :disabled="busy||privacy"> Include About You (your name, likes and birthday) and your weather city</label>
  <div class="button-row">
   <button class="primary" type="button" :disabled="busy||privacy" @click="backUp">{{busy&&!pkg?'Working…':'Back up settings…'}}</button>
   <button type="button" :disabled="busy||privacy" @click="choose">Restore from file…</button>
  </div>
  <p v-if="privacy" class="inline-note">Turn Privacy Shield off to back up or restore settings.</p>
  <p v-if="error" role="alert" class="inline-note warning">{{error}}</p>
  <p v-if="notice" role="status" class="inline-note">{{notice}}</p>
  <div v-if="pkg" class="import-preview">
   <h3>Review before restoring</h3>
   <p>{{pkg.app?`Made with Buzu ${pkg.app}`:'Made with an earlier Buzu'}}{{pkg.created?` on ${new Date(pkg.created).toLocaleDateString()}`:''}}. {{changes.length?`${changes.length} preference${changes.length===1?'':'s'} will change.`:'Your preferences already match.'}} Your screen, positions and shortcuts stay as they are.</p>
   <ul v-if="changes.length"><li v-for="[key,value] in changes" :key="key"><span>{{backupPreferenceLabels[key]??key}}</span><code>{{describePreference(value)}}</code></li></ul>
   <ul v-if="sections.length" class="backup-sections">
    <li v-for="item in sections" :key="item.section"><label><input type="checkbox" :checked="chosen.has(item.section)" :disabled="busy" @change="toggle(item.section)"> <span>{{item.label}}</span></label><code>{{item.detail}}</code></li>
   </ul>
   <div class="button-row"><button class="primary" type="button" :disabled="busy||pending>0||nothing" @click="apply">{{busy?'Restoring…':'Apply settings'}}</button><button type="button" :disabled="busy" @click="pkg=null">Cancel</button></div>
  </div>
 </SettingsGroup>
</template>

<style scoped>
.backup-check{display:flex;gap:8px;align-items:center;font-size:12.5px;margin:6px 0 10px}
.backup-sections label{display:flex;gap:8px;align-items:center}
</style>

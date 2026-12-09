import type {DesktopSettings} from './desktopState';
import {dockThemes} from './dockPreferences';
import {desktopOutfits} from './desktopCatalog';
import {accessoryOutfits} from '../flame/flameAccessories';
import type {SettingsPatch} from './settingsSession';
import {spectrumStyles} from './mediaClient';
import type {RecipeStep} from './actionClient';
const themeIds=dockThemes.map(theme=>theme.id);
const choices:Record<string,readonly unknown[]>={dashboardTheme:themeIds,width:[160,220,280],fps:[15,30,60,90,120,160,'unlimited'],outfit:desktopOutfits.map(x=>x.id),'island.shape':['capsule','rounded'],'island.theme':themeIds,'island.activation':['hover','click','shortcut'],'island.tracking':['off','eyes','head'],'companion.card':['quiet','clock','status','nectar','media'],'companion.personality':['quiet','balanced','playful'],'companion.peekEdge':['left','right'],'companion.weatherUnit':['c','f']};
const booleans=['headOnly','muted','companion.idleMotion','companion.eco','companion.ecoOnBattery','companion.privacy','companion.reducedMotion','companion.interfaceSounds','companion.mood','companion.greet','companion.widgetWeather','companion.widgetSystem','companion.widgetCountdown','companion.autoUpdate'];
choices['desktop.mode']=['island','floating'];choices['desktop.placement']=['free','smart'];
choices['taskbar.edge']=['bottom','left','right'];
booleans.push('desktop.autoGameMode','desktop.gamePerformance','desktop.quickPass','desktop.fullscreenPeek','desktop.reserveTop','taskbar.floatOverWindows','taskbar.genieMinimize','taskbar.smartHide');
const keys=[...Object.keys(choices),...booleans,'island.width','island.volume','companion.colors','companion.media','desktop.accessories','desktop.floatingSize','desktop.gameMetrics','taskbar.scale'];
export const backupPreferenceLabels:Record<string,string>={width:'Buzu size',fps:'Drawing limit',outfit:'Outfit',headOnly:'Head only',muted:'Mute Buzu',dashboardTheme:'Dashboard theme','island.width':'Island width','island.volume':'Voice volume','island.shape':'Island corners','island.theme':'Island theme','island.activation':'Open island with','island.tracking':'Mouse tracking','companion.card':'Compact card','companion.personality':'Personality','companion.peekEdge':'Peek edge','companion.idleMotion':'Natural standing motion','companion.eco':'Eco Mode','companion.ecoOnBattery':'Eco on battery','companion.privacy':'Privacy Shield','companion.reducedMotion':'Reduce motion','companion.colors':'Saved outfit colors','companion.interfaceSounds':'Peek sounds','companion.mood':'Mood follows time and battery','companion.greet':'Greet me when I sign in','companion.widgetWeather':'Weather widget','companion.widgetSystem':'CPU & memory widget','companion.widgetCountdown':'Countdown widget','companion.weatherUnit':'Temperature unit','companion.autoUpdate':'Check for updates automatically'};
Object.assign(backupPreferenceLabels,{'desktop.mode':'Companion mode','desktop.placement':'Placement','desktop.quickPass':'Quick-pass yielding','desktop.fullscreenPeek':'Full-screen app Peek','desktop.reserveTop':'Reserve top workspace','desktop.accessories':'Saved accessories','desktop.floatingSize':'Floating size','taskbar.scale':'Taskbar size','taskbar.edge':'Taskbar position','taskbar.floatOverWindows':'Float taskbar over windows','taskbar.genieMinimize':'Genie window animation'});
backupPreferenceLabels['taskbar.smartHide']='Intelligent taskbar hiding';
Object.assign(backupPreferenceLabels,{'companion.media':'Media & spectrum','desktop.autoGameMode':'Game mode in full-screen games','desktop.gamePerformance':'Game performance overlay','desktop.gameMetrics':'Game overlay readings'});
export function describePreference(value:unknown):string {if(typeof value==='boolean')return value?'On':'Off';if(value&&typeof value==='object')return Object.entries(value).map(([name,item])=>`${name}: ${typeof item==='boolean'?(item?'on':'off'):item}`).join(', ')||'Original colors';return String(value);}
function portableValues(settings:DesktopSettings){
 const values:SettingsPatch={};for(const key of keys){const [a,b]=key.split('.');values[key]=b?(settings[a as 'island'|'companion'|'desktop'|'taskbar'] as unknown as Record<string,unknown>)[b]:(settings as unknown as Record<string,unknown>)[a!];}
 return values;
}
/** Version 1 package: desktop preferences only (still readable by restore). */
export function exportSettings(settings:DesktopSettings){
 return JSON.stringify({format:'buzu-settings',version:1,values:portableValues(settings)},null,2);
}
/** Portable preferences only: no API keys, monitor IDs, paths, positions or
 * global shortcut that could silently steal a binding on another computer. */
export function importSettings(text:string):SettingsPatch {
 return readSettingsPackage(text).values;
}
function checkValues(input:unknown):SettingsPatch{
 if(!input||typeof input!=='object'||Array.isArray(input))throw Error('The settings package has no preferences.');
 const values=input as SettingsPatch;if(!Object.keys(values).length)throw Error('The settings package is empty.');
 for(const [key,value]of Object.entries(values)){
  if(!keys.includes(key))throw Error(`Unsupported preference: ${key}`);
  if(choices[key]&&!choices[key]!.includes(value))throw Error(`Invalid value for ${key}.`);
  if(booleans.includes(key)&&typeof value!=='boolean')throw Error(`Invalid switch: ${key}`);
  if(key==='desktop.floatingSize'&&!(typeof value==='number'&&Number.isInteger(value)&&value>=80&&value<=280))throw Error('Floating size must be 80–280 px.');
  if(key==='taskbar.scale'&&!(typeof value==='number'&&Number.isInteger(value)&&value>=60&&value<=120))throw Error('Taskbar size must be 60–120%.');
  if(key==='island.width'&&!(typeof value==='number'&&Number.isInteger(value)&&value>=224&&value<=360))throw Error('Island width must be 224–360.');
  if(key==='island.volume'&&!(typeof value==='number'&&Number.isInteger(value)&&value>=0&&value<=100))throw Error('Volume must be 0–100.');
  if(key==='companion.colors'){
   if(!value||typeof value!=='object'||Array.isArray(value))throw Error('Invalid outfit colors.');
   for(const [outfit,color]of Object.entries(value))if(!desktopOutfits.some(x=>x.id===outfit&&outfit!=='bare')||typeof color!=='string'||!/^#[0-9a-f]{6}$/i.test(color))throw Error('Invalid outfit color.');
  }
  if(key==='companion.media'&&!(isObject(value)&&exact(value,['enabled','spectrum','headphones','style'])&&['enabled','spectrum','headphones'].every(k=>typeof value[k]==='boolean')&&spectrumStyles.some(x=>x.id===value.style)))throw Error('Invalid media settings.');
  if(key==='desktop.gameMetrics'&&!(isObject(value)&&exact(value,gameMetricKeys)&&gameMetricKeys.every(k=>typeof value[k]==='boolean')))throw Error('Invalid game overlay readings.');
  if(key==='desktop.accessories'){
   if(!value||typeof value!=='object'||Array.isArray(value))throw Error('Invalid accessories.');
   for(const [outfit,choice]of Object.entries(value))if(!desktopOutfits.some(x=>x.id===outfit)||(!['default','none','headphones','glasses'].includes(String(choice))||choice!=='default'&&!accessoryOutfits.some(id=>id===outfit)))throw Error('Invalid accessory choice.');
  }
 }
 return values;
}
const gameMetricKeys=['fps','cpu','gpu','ram','cpuTemp','gpuTemp'];
const isObject=(value:unknown):value is Record<string,unknown>=>!!value&&typeof value==='object'&&!Array.isArray(value);
const exact=(value:Record<string,unknown>,allowed:readonly string[])=>Object.keys(value).every(k=>allowed.includes(k))&&allowed.every(k=>k in value);
const line=(value:unknown,max:number)=>typeof value==='string'&&[...value].length<=max&&!/[\u0000-\u001f\u007f]/.test(value);
const whole=(value:unknown,min:number,max:number)=>typeof value==='number'&&Number.isInteger(value)&&value>=min&&value<=max;

// ---------------------------------------------------------------------------
// Version 2: one file for every non-secret setting. Secrets (API keys), chat
// history, transcripts, monitor identity, positions, global shortcuts, app
// paths and integration tools are never written; About You and the weather
// city only when the user ticks "Include About You".
export const SETTINGS_PACKAGE_VERSION=2;
export const MAX_SETTINGS_FILE=512*1024;
export interface TaskbarExtras{theme:string;contextControls:boolean;keepOpenAppsInModes:boolean;magnifyIcons:boolean;suggestions:boolean}
export interface FocusTimerExtras{work:number;shortBreak:number;longBreak:number;longEvery:number;autoStartWork:boolean}
export interface ReactionExtras{enabled:boolean;allApps:boolean;showText:boolean;apps:{id:string;name:string}[]}
export interface VoiceAssistantExtras{wakeWord:boolean;sensitivity:'low'|'normal'|'high';cueSound:boolean;denyList:string[]}
export interface SpeechExtras{language:string;shortcutEnabled:boolean;shortcutMode:'toggle'|'hold';dictationEnabled:boolean}
export interface ChatExtras{retentionDays:number;runtimeIdleSeconds:number}
export interface MacroExtras{name:string;steps:RecipeStep[]}
export interface AboutYouExtras{name:string;likes:string[];birthday:{month:number;day:number}|null;shareWithCloud:boolean}
export interface WeatherCityExtras{name:string;detail:string;latitude:number;longitude:number}
export interface SettingsExtras{
 taskbar?:TaskbarExtras;focusTimer?:FocusTimerExtras;notificationReactions?:ReactionExtras;voiceAssistant?:VoiceAssistantExtras;
 speech?:SpeechExtras;chat?:ChatExtras;macros?:MacroExtras[];aboutYou?:AboutYouExtras;weatherCity?:WeatherCityExtras;
}
export interface SettingsPackage{version:number;app:string|null;created:string|null;values:SettingsPatch;extras:SettingsExtras}
/** Macro steps that make sense on another PC. Opening approved apps, integration
 * tools, resource checks and administrator commands depend on this computer. */
const portableSteps=['reminder','focus','taskbarMode','pomodoro','openWebsite','minimizeApps','closeApps','notificationReactions'];
export function portableMacros(recipes:readonly {name:string;steps:readonly {kind:string}[]}[]){
 let skippedSteps=0;const macros:MacroExtras[]=[];
 for(const recipe of recipes){
  const steps=recipe.steps.filter(step=>portableSteps.includes(step.kind)) as RecipeStep[];
  skippedSteps+=recipe.steps.length-steps.length;
  if(steps.length)macros.push({name:recipe.name,steps:steps.map(step=>JSON.parse(JSON.stringify(step)) as RecipeStep)});
 }
 return {macros:macros.slice(0,24),skippedSteps};
}
export function buildSettingsPackage(input:{settings:DesktopSettings;extras:SettingsExtras;app:string;created:Date}){
 const extras:SettingsExtras={};
 for(const [key,value]of Object.entries(input.extras))if(value!==undefined)(extras as Record<string,unknown>)[key]=value;
 const text=JSON.stringify({format:'buzu-settings',version:SETTINGS_PACKAGE_VERSION,app:input.app,created:input.created.toISOString(),values:portableValues(input.settings),...extras},null,2);
 // Round-trip so Buzu never writes a file it would refuse to restore.
 readSettingsPackage(text);
 return text;
}
function checkStep(step:unknown):RecipeStep{
 if(!isObject(step)||typeof step.kind!=='string'||!portableSteps.includes(step.kind))throw Error('A macro has a step Buzu can’t restore.');
 const ok=(allowed:string[])=>exact(step,['kind',...allowed]);
 switch(step.kind){
  case 'reminder':case 'focus':if(ok(['title','minutes'])&&line(step.title,120)&&whole(step.minutes,1,10080))return step as RecipeStep;break;
  case 'taskbarMode':if(ok(['mode'])&&line(step.mode,40))return step as RecipeStep;break;
  case 'pomodoro':if(ok(['action'])&&['start','pause','resume','skip','stop'].includes(String(step.action)))return step as RecipeStep;break;
  case 'openWebsite':if(ok(['url'])&&line(step.url,2048)&&/^https?:\/\//i.test(String(step.url)))return step as RecipeStep;break;
  case 'minimizeApps':case 'closeApps':if(ok(['apps'])&&Array.isArray(step.apps)&&step.apps.length<=12&&step.apps.every(app=>line(app,60)))return step as RecipeStep;break;
  case 'notificationReactions':if(ok(['on'])&&typeof step.on==='boolean')return step as RecipeStep;break;
 }
 throw Error('A macro step in this file isn’t valid.');
}
function checkExtras(pkg:Record<string,unknown>):SettingsExtras{
 const out:SettingsExtras={};
 const {taskbar,focusTimer,notificationReactions:reactions,voiceAssistant:voice,speech,chat,macros,aboutYou,weatherCity}=pkg;
 if(taskbar!==undefined){
  if(!(isObject(taskbar)&&exact(taskbar,['theme','contextControls','keepOpenAppsInModes','magnifyIcons','suggestions'])&&themeIds.includes(taskbar.theme as never)&&['contextControls','keepOpenAppsInModes','magnifyIcons','suggestions'].every(k=>typeof taskbar[k]==='boolean')))throw Error('Invalid taskbar settings.');
  out.taskbar=taskbar as unknown as TaskbarExtras;
 }
 if(focusTimer!==undefined){
  if(!(isObject(focusTimer)&&exact(focusTimer,['work','shortBreak','longBreak','longEvery','autoStartWork'])&&whole(focusTimer.work,1,180)&&whole(focusTimer.shortBreak,1,60)&&whole(focusTimer.longBreak,1,120)&&whole(focusTimer.longEvery,2,12)&&typeof focusTimer.autoStartWork==='boolean'))throw Error('Invalid focus timer settings.');
  out.focusTimer=focusTimer as unknown as FocusTimerExtras;
 }
 if(reactions!==undefined){
  if(!(isObject(reactions)&&exact(reactions,['enabled','allApps','showText','apps'])&&['enabled','allApps','showText'].every(k=>typeof reactions[k]==='boolean')&&Array.isArray(reactions.apps)&&reactions.apps.length<=60
   &&reactions.apps.every(app=>isObject(app)&&exact(app,['id','name'])&&line(app.id,300)&&String(app.id).trim()!==''&&line(app.name,80))))throw Error('Invalid notification reaction settings.');
  out.notificationReactions=reactions as unknown as ReactionExtras;
 }
 if(voice!==undefined){
  if(!(isObject(voice)&&exact(voice,['wakeWord','sensitivity','cueSound','denyList'])&&typeof voice.wakeWord==='boolean'&&typeof voice.cueSound==='boolean'&&['low','normal','high'].includes(String(voice.sensitivity))
   &&Array.isArray(voice.denyList)&&voice.denyList.length<=40&&voice.denyList.every(entry=>line(entry,64))))throw Error('Invalid voice assistant settings.');
  out.voiceAssistant=voice as unknown as VoiceAssistantExtras;
 }
 if(speech!==undefined){
  if(!(isObject(speech)&&exact(speech,['language','shortcutEnabled','shortcutMode','dictationEnabled'])&&line(speech.language,16)&&/^(auto|[a-z]{2,3}(-[A-Za-z0-9]{2,8})?)$/.test(String(speech.language))
   &&typeof speech.shortcutEnabled==='boolean'&&typeof speech.dictationEnabled==='boolean'&&['toggle','hold'].includes(String(speech.shortcutMode))))throw Error('Invalid voice input settings.');
  out.speech=speech as unknown as SpeechExtras;
 }
 if(chat!==undefined){
  if(!(isObject(chat)&&exact(chat,['retentionDays','runtimeIdleSeconds'])&&whole(chat.retentionDays,1,3650)&&whole(chat.runtimeIdleSeconds,30,3600)))throw Error('Invalid chat settings.');
  out.chat=chat as unknown as ChatExtras;
 }
 if(macros!==undefined){
  if(!Array.isArray(macros)||macros.length>24)throw Error('Invalid macros.');
  out.macros=macros.map(macro=>{
   if(!(isObject(macro)&&exact(macro,['name','steps'])&&line(macro.name,80)&&String(macro.name).trim()&&Array.isArray(macro.steps)&&macro.steps.length>=1&&macro.steps.length<=8))throw Error('Invalid macro.');
   return {name:String(macro.name),steps:macro.steps.map(checkStep)};
  });
 }
 if(aboutYou!==undefined){
  const birthday=isObject(aboutYou)?aboutYou.birthday:undefined;
  if(!(isObject(aboutYou)&&exact(aboutYou,['name','likes','birthday','shareWithCloud'])&&line(aboutYou.name,40)&&typeof aboutYou.shareWithCloud==='boolean'
   &&Array.isArray(aboutYou.likes)&&aboutYou.likes.length<=12&&aboutYou.likes.every(like=>line(like,32))
   &&(birthday===null||isObject(birthday)&&exact(birthday,['month','day'])&&whole(birthday.month,1,12)&&whole(birthday.day,1,31))))throw Error('Invalid About You details.');
  out.aboutYou=aboutYou as unknown as AboutYouExtras;
 }
 if(weatherCity!==undefined){
  if(!(isObject(weatherCity)&&exact(weatherCity,['name','detail','latitude','longitude'])&&line(weatherCity.name,80)&&String(weatherCity.name).trim()&&line(weatherCity.detail,120)
   &&typeof weatherCity.latitude==='number'&&Math.abs(weatherCity.latitude)<=90&&typeof weatherCity.longitude==='number'&&Math.abs(weatherCity.longitude)<=180))throw Error('Invalid weather city.');
  out.weatherCity=weatherCity as unknown as WeatherCityExtras;
 }
 return out;
}
const packageKeys=['format','version','app','created','values','taskbar','focusTimer','notificationReactions','voiceAssistant','speech','chat','macros','aboutYou','weatherCity'];
/** Validates a whole package before anything changes; v1 files restore preferences only. */
export function readSettingsPackage(text:string):SettingsPackage{
 if(text.length>MAX_SETTINGS_FILE)throw Error('This settings file is larger than 512 KB.');
 let parsed:unknown;try{parsed=JSON.parse(text);}catch{throw Error('This file is not valid JSON.');}
 if(!isObject(parsed)||parsed.format!=='buzu-settings')throw Error('This file is not a Buzu settings backup.');
 const version=parsed.version;
 if(typeof version!=='number'||!Number.isInteger(version)||version<1)throw Error('Unsupported settings format or version.');
 if(version>SETTINGS_PACKAGE_VERSION)throw Error(`This backup was made by a newer Buzu${typeof parsed.app==='string'&&line(parsed.app,32)?` (${parsed.app})`:''}. Update Buzu, then restore it.`);
 if(version===1){
  if(Object.keys(parsed).some(k=>!['format','version','values'].includes(k)))throw Error('Unsupported settings format or version.');
  return {version,app:null,created:null,values:checkValues(parsed.values),extras:{}};
 }
 if(Object.keys(parsed).some(k=>!packageKeys.includes(k)))throw Error('This settings file has parts Buzu doesn’t recognize.');
 const app=parsed.app===undefined?null:parsed.app,created=parsed.created===undefined?null:parsed.created;
 if(app!==null&&!(line(app,32)&&/^\d+\.\d+\.\d+/.test(String(app))))throw Error('Invalid app version in this file.');
 if(created!==null&&!(line(created,40)&&!Number.isNaN(Date.parse(String(created)))))throw Error('Invalid backup date.');
 return {version,app:app as string|null,created:created as string|null,values:checkValues(parsed.values),extras:checkExtras(parsed)};
}
export function changedSettings(settings:DesktopSettings,updates:SettingsPatch){return Object.entries(updates).filter(([key,value])=>{const [a,b]=key.split('.');const before=b?(settings[a as 'island'|'companion'|'desktop'|'taskbar'] as unknown as Record<string,unknown>)[b]:(settings as unknown as Record<string,unknown>)[a!];return JSON.stringify(before)!==JSON.stringify(value);});}

export type ExtrasSection=keyof SettingsExtras;
export const extrasLabels:Record<ExtrasSection,string>={taskbar:'Taskbar look',focusTimer:'Focus timer',notificationReactions:'Notification reactions',voiceAssistant:'Voice Assistant',speech:'Voice input',chat:'Chat history & local AI',macros:'Macros',aboutYou:'About You',weatherCity:'Weather city'};
const onOff=(value:boolean)=>value?'on':'off';
const minutes=(seconds:number)=>seconds%60?`${seconds} seconds`:`${seconds/60} minute${seconds===60?'':'s'}`;
/** One plain line per section a restore would change, in a stable order. */
export function extrasSummary(extras:SettingsExtras,existingMacros:readonly string[]=[]):{section:ExtrasSection;label:string;detail:string}[]{
 const out:{section:ExtrasSection;label:string;detail:string}[]=[];
 const add=(section:ExtrasSection,detail:string)=>out.push({section,label:extrasLabels[section],detail});
 const {taskbar,focusTimer:f,notificationReactions:r,voiceAssistant:v,speech:sp,chat,macros,aboutYou:a,weatherCity:w}=extras;
 if(taskbar)add('taskbar',`${taskbar.theme} theme · suggestions ${onOff(taskbar.suggestions)} · focus & playback controls ${onOff(taskbar.contextControls)} · open apps in all modes ${onOff(taskbar.keepOpenAppsInModes)}`);
 if(f)add('focusTimer',`${f.work} min focus, ${f.shortBreak} min break, ${f.longBreak} min long break every ${f.longEvery} sessions${f.autoStartWork?', starts by itself':''}`);
 if(r)add('notificationReactions',r.enabled?`On · ${r.allApps?'every app':`${r.apps.length} app${r.apps.length===1?'':'s'}`} · ${r.showText?'shows the first line':'app name only'}`:'Off');
 if(v)add('voiceAssistant',`Listen for “Buzu” ${onOff(v.wakeWord)} · ${v.sensitivity} sensitivity · cue sound ${onOff(v.cueSound)} · ${v.denyList.length} blocked app${v.denyList.length===1?'':'s'} or words`);
 if(sp)add('speech',`Language ${sp.language==='auto'?'automatic':sp.language} · voice shortcut ${onOff(sp.shortcutEnabled)} (${sp.shortcutMode==='hold'?'hold':'press again'} to send) · dictation ${onOff(sp.dictationEnabled)}`);
 if(chat)add('chat',`Keep chats ${chat.retentionDays} days · local AI sleeps after ${minutes(chat.runtimeIdleSeconds)}`);
 if(macros?.length){
  const known=new Set(existingMacros.map(name=>name.trim().toLowerCase()));
  const fresh=macros.filter(m=>!known.has(m.name.trim().toLowerCase()));
  add('macros',fresh.length?`Adds ${fresh.map(m=>m.name).join(', ')}${fresh.length<macros.length?` · keeps your existing ${macros.length-fresh.length}`:''}`:'You already have these macros');
 }
 if(a)add('aboutYou',[a.name?'name':'',a.likes.length?`${a.likes.length} like${a.likes.length===1?'':'s'}`:'',a.birthday?'birthday':''].filter(Boolean).join(', ')||'Empty');
 if(w)add('weatherCity',w.name);
 return out;
}
/** Macros from the file that don't share a name with one you already have. */
export const newMacros=(macros:readonly MacroExtras[],existing:readonly string[])=>{const known=new Set(existing.map(n=>n.trim().toLowerCase()));return macros.filter(m=>!known.has(m.name.trim().toLowerCase()));};

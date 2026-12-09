/** "Report a problem": the feature switches a report carries and its preview lines. Pure. */
import type {DesktopSnapshot} from './desktopState';

export interface ServiceSwitches{wakeWord?:boolean;notificationReactions?:boolean;voiceShortcut?:boolean;dictation?:boolean}
/** On/off switches and short modes only: never names, titles, paths or text. */
export function reportFeatures(state:DesktopSnapshot,services:ServiceSwitches){
 const {settings}=state,c=settings.companion,d=settings.desktop,t=settings.taskbar;
 const features:Record<string,boolean|number|string>={
  mode:d.mode,placement:d.placement,fps:settings.fps,eco:c.eco,ecoOnBattery:c.ecoOnBattery,onBattery:state.onBattery,
  privacyShield:c.privacy,reducedMotion:c.reducedMotion,muted:settings.muted,mood:c.mood,greet:c.greet,
  widgetWeather:c.widgetWeather,widgetSystem:c.widgetSystem,widgetCountdown:c.widgetCountdown,autoUpdate:c.autoUpdate,
  media:c.media.enabled,spectrum:c.media.spectrum,quickPass:d.quickPass,fullscreenPeek:d.fullscreenPeek,
  autoGameMode:d.autoGameMode,gamePerformance:d.gamePerformance,appProfiles:d.profilesEnabled,reserveTop:d.reserveTop,
  'taskbar.enabled':t.enabled,'taskbar.edge':t.edge,'taskbar.smartHide':t.smartHide,'taskbar.scale':t.scale,
  visible:state.visible,paused:state.paused,peeked:state.peeked,
 };
 for(const [key,value]of Object.entries(services))if(typeof value==='boolean')features[key]=value;
 return features;
}
/** One line per part of the report for the preview list. */
export function reportSummary(text:string):{label:string;detail:string}[]{
 let r:Record<string,unknown>;try{r=JSON.parse(text) as Record<string,unknown>;}catch{return [];}
 const app=r.app as {version?:string;build?:string}|undefined,win=r.windows as {product?:string;version?:string|null;build?:string}|undefined;
 const displays=Array.isArray(r.displays)?r.displays as {width:number;height:number;dpi:number}[]:[];
 const features=r.features&&typeof r.features==='object'?Object.keys(r.features):[];
 const log=Array.isArray(r.recentLog)?r.recentLog.length:0,crashes=Array.isArray(r.recentCrashes)?r.recentCrashes.length:0;
 return [
  {label:'Buzu version',detail:`${app?.version??'?'} (${app?.build??'?'})`},
  {label:'Windows',detail:[win?.product,win?.version,win?.build&&`build ${win.build}`].filter(Boolean).join(' · ')||'Unknown'},
  {label:'Displays',detail:displays.length?displays.map(x=>`${x.width}×${x.height} at ${x.dpi} DPI`).join(', '):'None reported'},
  {label:'Features on or off',detail:`${features.length} switches (no names or text)`},
  {label:'Recent warnings and errors',detail:log?`${log} line${log===1?'':'s'}, paths and names removed`:'None recorded'},
  {label:'Recent crashes',detail:crashes?`${crashes}`:'None recorded'},
  {label:'Health check',detail:'The redacted diagnostics report'},
 ];
}

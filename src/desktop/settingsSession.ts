import {ref} from 'vue';
import {invoke,isTauri} from '@tauri-apps/api/core';
import {listen,type UnlistenFn} from '@tauri-apps/api/event';
import {desktopDefaults,taskbarDefaults,type DesktopSnapshot} from './desktopState';
import {desktopPolicyDefaults,desktopRuntimeDefaults,type DesktopPreferences,type GameMetrics} from './desktopPolicy';

export type SettingsPatch=Record<string,unknown>;
export interface SettingsTransport {read:()=>Promise<DesktopSnapshot>;patch:(updates:SettingsPatch,revision:number)=>Promise<DesktopSnapshot>;}
/** One queue per surface; revision conflicts rebase only explicit field edits.
 * A full stale settings object is never retried over another window's edits. */
export class SettingsQueue {
 private tail=Promise.resolve();private disposed=false;
 constructor(private transport:SettingsTransport,private read:()=>DesktopSnapshot,private accept:(s:DesktopSnapshot)=>void){}
 update(updates:SettingsPatch):Promise<void>{
  const run=async()=>{if(this.disposed)return;for(let attempt=0;attempt<3;attempt++){
   try{const next=await this.transport.patch(updates,this.read().settingsRevision);if(!this.disposed)this.accept(next);return;}
   catch(e){if(!String(e).includes('SETTINGS_CONFLICT')||attempt===2)throw e;const current=await this.transport.read();if(this.disposed)return;this.accept(current);}
  }};
  const result=this.tail.then(run);this.tail=result.catch(()=>{});return result;
 }
 dispose(){this.disposed=true;}
}
const previewKey='buzu-desktop-preview-v15';
function withDesktopDefaults(saved:DesktopPreferences):DesktopPreferences{
 const defaults=desktopPolicyDefaults();
 return {...defaults,...saved,gameMetrics:{...defaults.gameMetrics,...saved?.gameMetrics}};
}
export function useDesktopSession(){
 const snapshot=ref(desktopDefaults()),ready=ref(false),error=ref(''),pending=ref(0),native=isTauri();
 let disposed=false;const cleanups:UnlistenFn[]=[];
 function accept(s:DesktopSnapshot){if(!disposed&&s.settingsRevision>=snapshot.value.settingsRevision&&(s.runtimeRevision??0)>=snapshot.value.runtimeRevision){s.runtimeRevision??=0;s.settings.island.theme??='glass';s.settings.dashboardTheme??='glass';s.settings.desktop=withDesktopDefaults(s.settings.desktop);s.settings.taskbar={...taskbarDefaults(),...s.settings.taskbar};s.desktop={...desktopRuntimeDefaults(),...s.desktop};if(!native)s.desktop={...s.desktop,mode:s.settings.desktop.mode,placement:s.settings.desktop.placement,width:s.settings.desktop.mode==='floating'?s.settings.desktop.floatingSize:s.settings.width,headOnly:s.settings.headOnly};snapshot.value=s;}}
 const transport:SettingsTransport=native?{
   read:async()=>{for(let attempt=0;;attempt++){try{return await invoke<DesktopSnapshot>('desktop_ready');}catch(e){if(!String(e).includes('BUZU_STARTING')||attempt>=74)throw e;await new Promise(resolve=>setTimeout(resolve,100));}}},
  patch:(updates,revision)=>invoke<DesktopSnapshot>('desktop_patch',{updates,revision})
 }:{read:async()=>{try{const s=localStorage.getItem(previewKey);if(!s)return snapshot.value;const value=JSON.parse(s) as DesktopSnapshot;value.settings.desktop=withDesktopDefaults(value.settings.desktop);value.settings.taskbar={...taskbarDefaults(),...value.settings.taskbar};value.desktop={...desktopRuntimeDefaults(),...value.desktop};value.runtimeRevision??=0;return value;}catch{return snapshot.value;}},patch:async(updates,revision)=>{
  const s=await transport.read();if(s.settingsRevision!==revision)throw Error('SETTINGS_CONFLICT');
  const next=structuredClone(JSON.parse(JSON.stringify(s))) as DesktopSnapshot;
  for(const [path,value]of Object.entries(updates)){
   const parts=path.split('.');
   if(parts.length===1)(next.settings as unknown as Record<string,unknown>)[path]=value;
   else if(parts.length===3&&parts[0]==='companion'&&parts[1]==='media'){
    const key=parts[2];
    if(typeof value==='boolean'&&(key==='enabled'||key==='spectrum'))next.settings.companion.media[key]=value;
   }
   else if(parts.length===3&&parts[0]==='desktop'&&parts[1]==='gameMetrics'){
    const key=parts[2] as keyof GameMetrics;
    if(typeof value==='boolean'&&Object.hasOwn(next.settings.desktop.gameMetrics,key))next.settings.desktop.gameMetrics[key]=value;
   }else if(parts.length===2)(next.settings[parts[0] as 'island'|'companion'|'desktop'|'taskbar'] as unknown as Record<string,unknown>)[parts[1]!]=value;
  }
  next.settingsRevision++;localStorage.setItem(previewKey,JSON.stringify(next));return next;
 }};
 const queue=new SettingsQueue(transport,()=>snapshot.value,accept);
 async function update(updates:SettingsPatch){pending.value++;error.value='';try{await queue.update(updates);}catch(e){if(!disposed)error.value=String(e);throw e;}finally{pending.value--;}}
 // UI event handlers use this variant: errors remain visible without unhandled promises.
 function edit(path:string,value:unknown){void update({[path]:value}).catch(()=>{});}
 async function start(){
  if(native){try{
   const unlisten=await listen<DesktopSnapshot>('desktop-state',e=>accept(e.payload));if(disposed){unlisten();return;}cleanups.push(unlisten);
   accept(await transport.read());
  }catch(e){if(!disposed)error.value=String(e);return;}}
  else {accept(await transport.read());const storage=(e:StorageEvent)=>{if(e.key===previewKey&&e.newValue)try{accept(JSON.parse(e.newValue));}catch{/* Leave the current preview intact. */}};window.addEventListener('storage',storage);cleanups.push(()=>window.removeEventListener('storage',storage));}
  if(!disposed)ready.value=true;
 }
 function stop(){disposed=true;queue.dispose();while(cleanups.length)cleanups.pop()?.();}
 return{snapshot,ready,error,pending,native,start,stop,accept,update,edit};
}

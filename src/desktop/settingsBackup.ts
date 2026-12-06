import type {DesktopSettings} from './desktopState';
import {dockThemes} from './dockPreferences';
import {desktopOutfits} from './desktopCatalog';
import {accessoryOutfits} from '../flame/flameAccessories';
import type {SettingsPatch} from './settingsSession';
const themeIds=dockThemes.map(theme=>theme.id);
const choices:Record<string,readonly unknown[]>={dashboardTheme:themeIds,width:[160,220,280],fps:[15,30,60,90,120,160,'unlimited'],outfit:desktopOutfits.map(x=>x.id),'island.shape':['capsule','rounded'],'island.theme':themeIds,'island.activation':['hover','click','shortcut'],'island.tracking':['off','eyes','head'],'companion.card':['quiet','clock','status','nectar','media'],'companion.personality':['quiet','balanced','playful'],'companion.peekEdge':['left','right']};
const booleans=['headOnly','muted','companion.idleMotion','companion.eco','companion.ecoOnBattery','companion.privacy','companion.reducedMotion','companion.interfaceSounds'];
choices['desktop.mode']=['island','floating'];choices['desktop.placement']=['free','smart'];
choices['taskbar.edge']=['bottom','left','right'];
booleans.push('desktop.quickPass','desktop.fullscreenPeek','desktop.reserveTop','taskbar.floatOverWindows','taskbar.genieMinimize','taskbar.smartHide');
const keys=[...Object.keys(choices),...booleans,'island.width','island.volume','companion.colors','desktop.accessories','desktop.floatingSize','taskbar.scale'];
export const backupPreferenceLabels:Record<string,string>={width:'Buzu size',fps:'Drawing limit',outfit:'Outfit',headOnly:'Head only',muted:'Mute Buzu',dashboardTheme:'Dashboard theme','island.width':'Island width','island.volume':'Voice volume','island.shape':'Island corners','island.theme':'Island theme','island.activation':'Open island with','island.tracking':'Mouse tracking','companion.card':'Compact card','companion.personality':'Personality','companion.peekEdge':'Peek edge','companion.idleMotion':'Natural standing motion','companion.eco':'Eco Mode','companion.ecoOnBattery':'Eco on battery','companion.privacy':'Privacy Shield','companion.reducedMotion':'Reduce motion','companion.colors':'Saved outfit colors','companion.interfaceSounds':'Peek sounds'};
Object.assign(backupPreferenceLabels,{'desktop.mode':'Companion mode','desktop.placement':'Placement','desktop.quickPass':'Quick-pass yielding','desktop.fullscreenPeek':'Full-screen app Peek','desktop.reserveTop':'Reserve top workspace','desktop.accessories':'Saved accessories','desktop.floatingSize':'Floating size','taskbar.scale':'Taskbar size','taskbar.edge':'Taskbar position','taskbar.floatOverWindows':'Float taskbar over windows','taskbar.genieMinimize':'Genie window animation'});
backupPreferenceLabels['taskbar.smartHide']='Intelligent taskbar hiding';
export function describePreference(value:unknown):string {if(typeof value==='boolean')return value?'On':'Off';if(value&&typeof value==='object')return Object.entries(value).map(([name,color])=>`${name}: ${color}`).join(', ')||'Original colors';return String(value);}
export function exportSettings(settings:DesktopSettings){
 const values:SettingsPatch={};for(const key of keys){const [a,b]=key.split('.');values[key]=b?(settings[a as 'island'|'companion'|'desktop'|'taskbar'] as unknown as Record<string,unknown>)[b]:(settings as unknown as Record<string,unknown>)[a!];}
 return JSON.stringify({format:'buzu-settings',version:1,values},null,2);
}
/** Portable preferences only: no API keys, monitor IDs, paths, positions or
 * global shortcut that could silently steal a binding on another computer. */
export function importSettings(text:string):SettingsPatch {
 if(text.length>65536)throw Error('Settings file exceeds 64 KB.');
 let parsed:unknown;try{parsed=JSON.parse(text);}catch{throw Error('This file is not valid JSON.');}
 if(!parsed||typeof parsed!=='object'||Array.isArray(parsed))throw Error('Invalid settings package.');
 const pkg=parsed as Record<string,unknown>;
 if(Object.keys(pkg).some(k=>!['format','version','values'].includes(k))||pkg.format!=='buzu-settings'||pkg.version!==1)throw Error('Unsupported settings format or version.');
 if(!pkg.values||typeof pkg.values!=='object'||Array.isArray(pkg.values))throw Error('The settings package has no preferences.');
 const values=pkg.values as SettingsPatch;if(!Object.keys(values).length)throw Error('The settings package is empty.');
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
  if(key==='desktop.accessories'){
   if(!value||typeof value!=='object'||Array.isArray(value))throw Error('Invalid accessories.');
   for(const [outfit,choice]of Object.entries(value))if(!desktopOutfits.some(x=>x.id===outfit)||(!['default','none','headphones','glasses'].includes(String(choice))||choice!=='default'&&!accessoryOutfits.some(id=>id===outfit)))throw Error('Invalid accessory choice.');
  }
 }
 return values;
}
export function changedSettings(settings:DesktopSettings,updates:SettingsPatch){return Object.entries(updates).filter(([key,value])=>{const [a,b]=key.split('.');const before=b?(settings[a as 'island'|'companion'|'desktop'|'taskbar'] as unknown as Record<string,unknown>)[b]:(settings as unknown as Record<string,unknown>)[a!];return JSON.stringify(before)!==JSON.stringify(value);});}

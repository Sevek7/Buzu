/** "Hey Buzu" settings as native stores them (assistant.json). */
export type WakeSensitivity='low'|'normal'|'high';
export interface WakeConfig{wakeWord:boolean;sensitivity:WakeSensitivity;cueSound:boolean;denyList:string[]}
export interface WakeStatus{enabled:boolean;listening:boolean;reason:string;error:string;testing:boolean}
export interface WakeSettings{
 config:WakeConfig;revision:number;error:string|null;status:WakeStatus;
 model:{name:string;license:string;source:string;downloadSize:number;installedSize:number;installed:boolean};
 fallback:{name:string;license:string;source:string;downloadSize:number;installedSize:number;installed:boolean};
 downloading:boolean;downloadReceived:number;prepareError:string|null;defaultDenyList:string[];attribution:string;
}
export const sensitivityOptions:{value:WakeSensitivity;label:string;help:string}[]=[
 {value:'low',label:'Low',help:'Fewer accidental wake-ups; say “Buzu” clearly.'},
 {value:'normal',label:'Normal',help:'Recommended.'},
 {value:'high',label:'High',help:'Hears “Buzu” more easily, but may wake up by mistake.'},
];
/** One short line for the current listener state. */
export function wakeSummary(status:WakeStatus|undefined,installed:boolean):string{
 if(!status)return '';
 if(status.testing&&status.listening)return 'Test: say “Buzu” now…';
 if(status.listening)return 'Listening for “Buzu” · the microphone is in use';
 if(status.error)return status.error;
 if(!status.enabled)return installed?'Off':'Off · getting the wake word model ready';
 return status.reason?`Paused · ${status.reason}`:'Starting…';
}
/** Adds a blocked app or word: trimmed, lowercase, unique, at most 40 of 64 characters. */
export function addDenied(list:readonly string[],entry:string):string[]{
 const item=entry.trim().toLowerCase().slice(0,64);
 if(!item||list.includes(item)||list.length>=40)return [...list];
 return [...list,item];
}
/** Splits the block list for display: program file names, then title words. */
export function splitDenied(list:readonly string[]):{apps:string[];words:string[]}{
 const apps=list.filter(item=>item.endsWith(".exe"));
 return {apps,words:list.filter(item=>!item.endsWith(".exe"))};
}

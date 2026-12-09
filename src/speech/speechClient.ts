import {invoke,isTauri} from '@tauri-apps/api/core';
export type SpeechShortcutMode = 'toggle' | 'hold';
export interface SpeechConfig {model:string;quant:string;language:string;device:string|null;shortcut:string;shortcutEnabled:boolean;shortcutMode:SpeechShortcutMode;dictationEnabled:boolean;dictationShortcut:string}
export interface SpeechBenchmark {quant:string;errors:Record<string,number>;cpuSpeed:number|null}
export interface SpeechProgress {id:string;quant:string;targetId:string;targetQuant:string;received:number;total:number}
export interface SpeechModel {id:string;name:string;description:string;family:string;languages:string[];license:string;repository:string;curated:boolean;quant:string;benchmarks?:SpeechBenchmark|null;capabilities?:{streaming:boolean;translate:boolean;languageDetection:boolean};files:Record<string,{size:number;installed:boolean}>}
export interface SpeechSettings {config:SpeechConfig;revision:number;error:string|null;busy:boolean;downloading:boolean;shortcutAvailable:boolean;engine:string;attribution:string;vadReady:boolean;vadBytes?:number;downloadProgress?:SpeechProgress|null;benchmarkSource?:{project:string;revision:string;engine:string;dataset:string;split:string;quant:string;machine:string;backend:string};models:SpeechModel[]}
export interface SpeechStatus {id:number;phase:'idle'|'starting'|'recording'|'processing'|'ready'|'error';seconds:number;text:string;error:string;hotkeyMode:SpeechShortcutMode|null;sendRequested:boolean;wake?:boolean;dictation?:boolean}
export const emptySpeech=():SpeechStatus=>({id:0,phase:'idle',seconds:0,text:'',error:'',hotkeyMode:null,sendRequested:false});
export const speechBusy=(s:SpeechStatus)=>['starting','recording','processing'].includes(s.phase);
export const bytes=(n:number)=>n>=1024**3?`${(n/1024**3).toFixed(2)} GiB`:`${Math.ceil(n/1024**2)} MiB`;
export const supportsLanguage=(model:SpeechModel,language:string)=>language==='auto'||model.languages.some(l=>l===language||l.split('-')[0]===language);
export const languageOptions=(model:SpeechModel)=>[...new Set(model.languages.map(l=>l.split('-')[0]!))].sort();
export async function speechCall<T>(name:string,args?:Record<string,unknown>):Promise<T>{if(!isTauri())throw Error('Open Buzu desktop to use voice input.');return invoke<T>(name,args);}

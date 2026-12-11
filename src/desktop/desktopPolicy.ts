import type {FlameOutfit} from '../flame/flameOutfit';
import type {AccessoryChoice} from '../flame/flameAccessories';
export interface ForbiddenZone {x:number;y:number;width:number;height:number}
export interface AppProfile {app:string;mode:'island'|'floating';placement:'free'|'smart';width:number;headOnly:boolean;x:number;y:number;gameMode?:boolean}
export interface GameMetrics {fps:boolean;cpu:boolean;gpu:boolean;ram:boolean;cpuTemp:boolean;gpuTemp:boolean}
export interface DesktopPreferences {mode:'island'|'floating';placement:'free'|'smart';x:number;y:number;floatingSize:number;quickPass:boolean;fullscreenPeek:boolean;autoGameMode:boolean;gameApps:string[];gamePerformance:boolean;gameMetrics:GameMetrics;profilesEnabled:boolean;profiles:AppProfile[];zones:ForbiddenZone[];reserveTop:boolean;accessories:Partial<Record<FlameOutfit,AccessoryChoice>>}
export interface DesktopRuntime {mode:'island'|'floating';placement:'free'|'smart';width:number;headOnly:boolean;x:number;y:number;profile:string|null;activeApp:string|null;manualOverride:boolean;autoPeek:boolean;reason:string;observing:boolean;gameMode:boolean;gaming?:boolean}
export const desktopPolicyDefaults=():DesktopPreferences=>({mode:'island',placement:'free',x:.8,y:.5,floatingSize:110,quickPass:true,fullscreenPeek:true,autoGameMode:true,gameApps:[],gamePerformance:false,gameMetrics:{fps:true,cpu:true,gpu:true,ram:true,cpuTemp:true,gpuTemp:true},profilesEnabled:false,profiles:[],zones:[],reserveTop:false,accessories:{}});
export const desktopRuntimeDefaults=():DesktopRuntime=>({mode:'island',placement:'free',width:220,headOnly:true,x:.8,y:.5,profile:null,activeApp:null,manualOverride:false,autoPeek:false,reason:'Your saved placement',observing:false,gameMode:false,gaming:false});
export function validAppId(id:string){return id.trim().length>4&&id.trim().length<=96&&/\.exe$/i.test(id.trim())&&!/[\\/:*?"<>|\x00-\x1f]/.test(id);}
/** Portable diagnostics never contain foreground app names, paths, profiles,
 * coordinates, screen IDs, recorded speech or task/context text. */
export function diagnosticReport(raw:Record<string,unknown>){
 const state=raw.state as {settings?:{fps?:unknown;headOnly?:boolean;companion?:{eco?:boolean}};desktop?:DesktopRuntime}|undefined;
 return {format:'buzu-diagnostics',version:1,generatedAt:new Date().toISOString(),platform:'Windows',viewport:raw.size,dpi:raw.scaleFactor,topmost:raw.topmost,visible:raw.visible,mode:state?.desktop?.mode,placement:state?.desktop?.placement,selectedFPS:state?.settings?.fps,headOnly:state?.desktop?.mode==='island'?true:state?.desktop?.headOnly??state?.settings?.headOnly,eco:state?.settings?.companion?.eco,foregroundObserver:raw.foregroundObserverRegistered??state?.desktop?.observing??false,reservedWorkspace:raw.workspaceReserved??false,profileApplied:!!state?.desktop?.profile,voice:'Existing local synchronized recordings',ai:'Not connected (Phase 3)',nectar:'Not connected (Phase 4)',cpuGPU:'Not sampled; use an explicit local performance capture'};
}

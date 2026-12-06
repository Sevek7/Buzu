import catalog from './recordedVoiceCatalog.json';
import startupCatalog from './startupVoiceCatalog.json';
import type {ActionBeatTiming} from '../animation/actionTiming';
import {actionBeatDelay} from '../animation/actionTiming';

const library={...catalog,...startupCatalog};
export type RecordedVoiceName=keyof typeof library;
export interface RecordedVoiceCue {
 id:string;name:RecordedVoiceName;file:string;duration:number;onset:number;
 timing:ActionBeatTiming|null;step:number;envelopeFile:string;source:string;sha256:string;
}
export const voiceCatalog=library as Record<RecordedVoiceName,RecordedVoiceCue[]>;
export const recordedVoiceCount=Object.values(voiceCatalog).reduce((sum,tracks)=>sum+tracks.length,0);
export function voiceGroup(name:string):RecordedVoiceCue[]{
 const key=name.replace(/[A-Z]/g,letter=>'_'+letter.toLowerCase());
 if(!Object.hasOwn(voiceCatalog,key))return [];
 // Strong anger is an alternative, never a second layered voice.
 return key==='grumpy'?[...voiceCatalog.grumpy,...voiceCatalog.grumpy_strong]:voiceCatalog[key as RecordedVoiceName];
}
export function recordedPerformanceEnd(cue:RecordedVoiceCue){
 const duration=cue.name==='sneeze'?4:cue.name==='kiss'||cue.name==='blow_kiss'?4.2:0;
 return Math.max(cue.onset+cue.duration+.2,duration?duration+actionBeatDelay(duration,cue.timing):0);
}
export function voiceEnvelope(cue:RecordedVoiceCue,envelope:readonly number[],position:number){
 if(position<0||position>=cue.duration)return 0;
 const at=position/cue.step,i=Math.floor(at),a=envelope[i]??0,b=envelope[i+1]??0;
 // Exclude the low recording noise floor, with a continuous onset above it.
 return Math.min(1,Math.max(0,(a+(b-a)*(at-i)-.035)/.965)**.65);
}

/** Per-meaning history uses file hashes. Commit only when a source starts, not
 * on a click cancelled before onset. Smaller pools degrade gracefully. */
export class VoiceVariationPicker {
 private recent=new Map<string,string[]>();
 constructor(private random:()=>number=Math.random){}
 choose(name:string):RecordedVoiceCue|null{
  const unique=[...new Map(voiceGroup(name).map(cue=>[cue.sha256,cue])).values()];
  if(!unique.length)return null;
  const history=this.recent.get(name)??[],count=Math.min(2,unique.length-1),avoid=count?history.slice(-count):[];
  const eligible=unique.filter(cue=>!avoid.includes(cue.sha256));
  const value=this.random(),unit=Number.isFinite(value)?Math.max(0,Math.min(.999999999,value)):0;
  return eligible[Math.floor(unit*eligible.length)]!;
 }
 commit(name:string,cue:RecordedVoiceCue){this.recent.set(name,[...(this.recent.get(name)??[]),cue.sha256].slice(-2));}
}

import {clamp,soundIds,type SoundId,type SoundPatch,type VoiceId,validatePatch} from './AudioTypes';
import {createSoundPatch} from './SoundVariations';
import {renderSound,protectAudio,type AudioStats} from './SoundSynthesizer';
export type PlaybackState='idle'|'preparing'|'playing'|'error';
export interface PlayOptions {voice?:VoiceId;variation?:number|'random';seed?:number}
interface Voice {source:AudioBufferSourceNode;gain:GainNode;done:Promise<void>;finish:()=>void;stopping:boolean;start:number;duration:number}
export interface EngineOptions {contextFactory?:()=>AudioContext;renderer?:(patch:SoundPatch)=>Promise<AudioBuffer>}
/** Optional audio service. It never imports the character or animation controller. */
export class SoundEngine {
  private context:AudioContext|null=null;private master:GainNode|null=null;private voice:Voice|null=null;
  private request=0;private disposed=false;private volume=.35;private muted=false;private looping=false;private counter=0;
  private rendering:Promise<AudioBuffer>|null=null;private cache=new Map<string,AudioBuffer>();private lastPatch:SoundPatch|null=null;
  state:PlaybackState='idle';lastBuffer:AudioBuffer|null=null;lastStats:AudioStats|null=null;
  onState?: (state:PlaybackState,error?:string)=>void;onBuffer?:(buffer:AudioBuffer,stats:AudioStats)=>void;
  constructor(private options:EngineOptions={}){}
  private status(state:PlaybackState,error?:string){this.state=state;this.onState?.(state,error);}
  private assertAlive(){if(this.disposed)throw Error('This sound session has closed. Reopen Sound Lab.');}
  async unlock():Promise<AudioContext>{
    this.assertAlive();
    if(!this.context){this.context=(this.options.contextFactory??(()=>new AudioContext({latencyHint:'interactive'})))();this.master=this.context.createGain();this.master.gain.value=this.muted?0:this.volume;this.master.connect(this.context.destination);}
    if(this.context.state==='suspended')await this.context.resume();
    this.assertAlive();if(this.context.state!=='running')throw Error('Audio is paused by the browser. Click Play again to enable it.');return this.context;
  }
  private async prepare(patch:SoundPatch,ticket?:number):Promise<AudioBuffer|null>{
    this.assertAlive();const valid=validatePatch(patch),key=JSON.stringify({...valid,name:''});
    while(this.rendering){try{await this.rendering;}catch{}this.assertAlive();if(ticket!==undefined&&ticket!==this.request)return null;}
    if(ticket!==undefined&&ticket!==this.request)return null;
    const cached=this.cache.get(key);if(cached){this.cache.delete(key);this.cache.set(key,cached);return cached;}
    const job=(this.options.renderer??renderSound)(valid);this.rendering=job;
    try{const buffer=await job;this.assertAlive();if(ticket!==undefined&&ticket!==this.request)return null;protectAudio(buffer);if(this.cache.size>=12)this.cache.delete(this.cache.keys().next().value!);this.cache.set(key,buffer);return buffer;}
    finally{if(this.rendering===job)this.rendering=null;}
  }
  async render(patch:SoundPatch):Promise<AudioBuffer>{return (await this.prepare(patch))!;}
  async play(sound:SoundId|SoundPatch,options:PlayOptions={}):Promise<boolean>{
    if(this.disposed)return false;
    const ticket=++this.request;this.status('preparing');const faded=this.fadeOut();
    try{
      const patch=typeof sound==='string'?(soundIds.includes(sound)?createSoundPatch(sound,options.voice,options.seed,options.variation==='random'?(++this.counter)%3:options.variation):(()=>{throw Error('Unknown Buzu sound.');})()):validatePatch(sound);
      this.lastPatch=patch;
      // Unlock synchronously from the user's Play/Audition action, before offline work.
      const context=await this.unlock();if(ticket!==this.request||this.disposed)return false;
      const buffer=await this.prepare(patch,ticket);await faded;
      if(!buffer||ticket!==this.request||this.disposed)return false;
      const source=context.createBufferSource(),gain=context.createGain();source.buffer=buffer;source.loop=this.looping;
      gain.gain.setValueAtTime(0,context.currentTime);gain.gain.linearRampToValueAtTime(1,context.currentTime+.015);source.connect(gain);gain.connect(this.master!);
      let resolveDone!:()=>void;const done=new Promise<void>(resolve=>resolveDone=resolve);
      const voice:Voice={source,gain,done,stopping:false,start:context.currentTime,duration:buffer.duration,finish:()=>{}};
      let cleaned=false;
      voice.finish=()=>{if(cleaned)return;cleaned=true;source.disconnect();gain.disconnect();if(this.voice===voice){this.voice=null;if(!this.disposed&&this.state!=='preparing')this.status('idle');}resolveDone();};
      source.onended=voice.finish;this.voice=voice;
      this.lastBuffer=buffer;this.lastStats=protectAudio(buffer);this.onBuffer?.(buffer,this.lastStats);
      source.start();this.status('playing');return true;
    }catch(error){if(ticket===this.request&&!this.disposed)this.status('error',error instanceof Error?error.message:'Could not play this sound.');return false;}
  }
  replay():Promise<boolean>{return this.lastPatch?this.play(this.lastPatch):Promise.resolve(false);}
  private fadeOut():Promise<void>{
    const voice=this.voice,ctx=this.context;if(!voice||!ctx)return Promise.resolve();if(voice.stopping)return voice.done;
    voice.stopping=true;voice.source.loop=false;const now=ctx.currentTime;
    if(typeof voice.gain.gain.cancelAndHoldAtTime==='function')voice.gain.gain.cancelAndHoldAtTime(now);else{voice.gain.gain.cancelScheduledValues(now);voice.gain.gain.setValueAtTime(voice.gain.gain.value,now);}
    voice.gain.gain.linearRampToValueAtTime(0,now+.025);voice.source.stop(now+.03);
    // Suspended contexts may not dispatch onended until resumed. Bounded cleanup is still needed.
    const timeout=setTimeout(voice.finish,70);void voice.done.then(()=>clearTimeout(timeout));return voice.done;
  }
  stopAll():void{++this.request;void this.fadeOut();this.status('idle');}
  setLoop(enabled:boolean):void{this.looping=!!enabled;if(this.voice&&!this.voice.stopping)this.voice.source.loop=this.looping;}
  setVolume(value:number):void{this.volume=Number.isFinite(value)?clamp(value,0,1):0;this.updateMaster();}
  getVolume():number{return this.volume;}
  mute():void{this.muted=true;this.updateMaster();}unmute():void{this.muted=false;this.updateMaster();}
  isMuted():boolean{return this.muted;}
  private updateMaster(){if(!this.master||!this.context)return;const p=this.master.gain,t=this.context.currentTime;if(typeof p.cancelAndHoldAtTime==='function')p.cancelAndHoldAtTime(t);else p.cancelScheduledValues(t);p.linearRampToValueAtTime(this.muted?0:this.volume,t+.025);}
  getProgress():number{if(!this.voice||this.voice.stopping||!this.context)return 0;const elapsed=Math.max(0,this.context.currentTime-this.voice.start);return this.voice.source.loop?(elapsed%this.voice.duration)/this.voice.duration:Math.min(1,elapsed/this.voice.duration);}
  getCacheSize():number{return this.cache.size;}
  async destroy():Promise<void>{if(this.disposed)return;this.disposed=true;++this.request;this.looping=false;await this.fadeOut();this.cache.clear();this.lastBuffer=null;this.lastStats=null;this.master?.disconnect();if(this.context&&this.context.state!=='closed')await this.context.close();this.onBuffer=undefined;this.onState=undefined;}
}

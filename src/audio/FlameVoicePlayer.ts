import {VoiceVariationPicker,recordedVoiceCount,voiceEnvelope,type RecordedVoiceCue} from './recordedVoices';

export type VoiceStatus={ready:number;total:number;playing:string|null;variant:string|null;loading:boolean;error:string};
type Source={node:AudioBufferSourceNode;gain:GainNode;clock:number;offset:number};
type LoadedVoice={buffer:AudioBuffer;envelope:readonly number[]};
/** Local library on the existing character clock. Decode only requested tracks
 * and keep a bounded PCM cache; no extra animation RAF or timer. */
export class FlameVoicePlayer{
 private context:AudioContext|null=null;private buffers=new Map<string,LoadedVoice>();
 private pending=new Map<string,Promise<void>>();private picker:VoiceVariationPicker;
 private active:{name:string;cue:RecordedVoiceCue;start:number;committed:boolean;failed:boolean}|null=null;
 private source:Source|null=null;private enabled=true;private disposed=false;
 private output:GainNode|null=null;private volume=1;
 private lastStatus='';private error='';private gesture=false;
 onStatus?: (status:VoiceStatus)=>void;
 constructor(private options:{contextFactory?:()=>AudioContext;load?:(url:string,context:AudioContext)=>Promise<AudioBuffer>;envelope?:(url:string)=>Promise<readonly number[]>;random?:()=>number}={}){this.picker=new VoiceVariationPicker(options.random);}
 private ctx(){const context=this.context??=this.options.contextFactory?.()??new AudioContext();if(this.volume!==1)this.outputGain();return context;}
 /** Output-only volume. Never changes cue selection, clocks or mouth envelope. */
 private outputGain(){if(!this.output&&this.context){this.output=this.context.createGain();this.output.gain.setValueAtTime(this.volume,this.context.currentTime);this.output.connect(this.context.destination);if(this.source){this.source.gain.disconnect();this.source.gain.connect(this.output);}}return this.output;}
 setVolume(value:number){this.volume=Number.isFinite(value)?Math.max(0,Math.min(1,value)):1;const output=this.output??(this.volume!==1?this.outputGain():null);if(output&&this.context){output.gain.cancelScheduledValues(this.context.currentTime);output.gain.setValueAtTime(output.gain.value,this.context.currentTime);output.gain.linearRampToValueAtTime(this.volume,this.context.currentTime+.025);}}
 private status(){const state:VoiceStatus={ready:this.buffers.size,total:recordedVoiceCount,playing:this.source?this.active?.name??null:null,variant:this.active?.cue.id??null,loading:!!this.active&&!this.active.failed&&!this.buffers.has(this.active.cue.id),error:this.error},key=JSON.stringify(state);if(key!==this.lastStatus){this.lastStatus=key;this.onStatus?.(state);}}
 prepare(){this.status();return Promise.resolve();}
 private load(cue:RecordedVoiceCue){
  if(this.buffers.has(cue.id))return Promise.resolve();
  const pending=this.pending.get(cue.id);if(pending)return pending;
  const task=(async()=>{
   try{
    const context=this.ctx();
    const [buffer,envelope]=await Promise.all([
     this.options.load?this.options.load(cue.file,context):fetch(cue.file).then(r=>{if(!r.ok)throw Error('Voice file unavailable');return r.arrayBuffer();}).then(bytes=>context.decodeAudioData(bytes)),
     this.options.envelope?this.options.envelope(cue.envelopeFile):fetch(cue.envelopeFile).then(r=>{if(!r.ok)throw Error('Voice envelope unavailable');return r.json() as Promise<number[]>;})
    ]);
    if(this.disposed)return;
    if(!Array.isArray(envelope)||!envelope.length||envelope.some(v=>!Number.isFinite(v)||v<0||v>1))throw Error('Invalid voice envelope');
    this.buffers.set(cue.id,{buffer,envelope});
    while(this.buffers.size>12){const victim=[...this.buffers.keys()].find(key=>key!==this.active?.cue.id);if(!victim)break;this.buffers.delete(victim);}
   }catch{if(!this.disposed&&this.active?.cue.id===cue.id){this.active.failed=true;this.error='تعذّر تحميل الصوت المختار. اضغط التعبير للمحاولة مرة أخرى.';}}
   finally{this.pending.delete(cue.id);if(!this.disposed)this.status();}
  })();
  this.pending.set(cue.id,task);return task;
 }
 async unlock(){
  if(this.disposed)return;
  this.gesture=true;try{await this.ctx().resume();if(!this.disposed){this.error='';this.status();}}catch{this.error='اضغط على التعبير مرة أخرى لتفعيل الصوت.';this.status();}
 }
 setEnabled(enabled:boolean){this.enabled=enabled;if(!enabled)this.stop();}
 select(name:string){return this.enabled&&!this.disposed?this.picker.choose(name):null;}
 play(name:string,clock:number,cue=this.select(name)){
  this.stopSource();this.error='';
  this.active=this.enabled&&!this.disposed&&cue?{name,cue,start:clock,committed:false,failed:false}:null;
  if(this.active){const cached=this.buffers.get(cue!.id);if(cached){this.buffers.delete(cue!.id);this.buffers.set(cue!.id,cached);}else void this.load(cue!);}
  this.status();return this.active?.cue??null;
 }
 get currentCue(){return this.active?.cue??null;}
 private stopSource(){const source=this.source;this.source=null;if(source&&this.context){const now=this.context.currentTime;source.gain.gain.cancelScheduledValues(now);source.gain.gain.setValueAtTime(source.gain.gain.value,now);source.gain.gain.linearRampToValueAtTime(0,now+.035);try{source.node.stop(now+.04);}catch{}}}
 stop(){this.active=null;this.stopSource();this.status();}
 update(clock:number,paused=false):{active:boolean;level:number}{
  const active=this.active,context=this.context;
  if(!active||!this.enabled||this.disposed)return{active:false,level:0};
  const cue=active.cue,position=clock-active.start-cue.onset,loaded=this.buffers.get(cue.id);
  if(paused){this.stopSource();this.status();return{active:!!loaded&&position>=0&&position<cue.duration,level:loaded?voiceEnvelope(cue,loaded.envelope,position):0};}
  if(position>=cue.duration){this.stop();return{active:false,level:0};}
  if(position<0||!context||!this.gesture||context.state!=='running'||!loaded||active.failed)return{active:false,level:0};
  if(this.source&&Math.abs((this.source.offset+context.currentTime-this.source.clock)-position)>.22)this.stopSource();
  if(!this.source){try{const node=context.createBufferSource(),gain=context.createGain();node.buffer=loaded.buffer;node.connect(gain);gain.connect(this.output??context.destination);const now=context.currentTime;gain.gain.setValueAtTime(0,now);gain.gain.linearRampToValueAtTime(.72,now+.025);node.start(now,Math.max(0,position));this.source={node,gain,clock:now,offset:position};node.onended=()=>{node.disconnect();gain.disconnect();if(this.source?.node===node){this.source=null;this.active=null;this.status();}};if(!active.committed){this.picker.commit(active.name,cue);active.committed=true;}this.status();}catch{this.error='تعذّر تشغيل الصوت. اضغط على التعبير لإعادة المحاولة.';active.failed=true;this.stopSource();this.status();}}
  // One small visual lead compensates the drawing frame and mouth attack;
  // scheduling, gesture beats and recorded audio stay on their original clock.
  return{active:!!this.source,level:voiceEnvelope(cue,loaded.envelope,position+.025)};
 }
 destroy(){this.disposed=true;this.stop();this.onStatus=undefined;this.output?.disconnect();this.output=null;void this.context?.close();this.context=null;this.buffers.clear();this.pending.clear();}
}

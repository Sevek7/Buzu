type AudioChannel=Pick<HTMLAudioElement,'src'|'volume'|'currentTime'|'ended'|'onended'|'play'|'pause'|'load'|'removeAttribute'>;
export type InterfaceCue='open'|'close'|'ready';
const source=(kind:InterfaceCue)=>kind==='ready'?'/audio/interface/buzu_ui_wake_ready.wav':`/audio/interface/buzu_ui_peek_${kind}.wav`;
export class InterfaceSounds {
 private audio:AudioChannel|null=null;private serial=0;private disposed=false;
 // The wake chime keeps its own loaded player so it starts without a reload.
 private ready:AudioChannel|null=null;
 constructor(private create:()=>AudioChannel=()=>new Audio()){}
 play(kind:InterfaceCue,enabled:boolean,volume:number){
  if(this.disposed)return;
  if(!enabled||!Number.isFinite(volume)||volume<=0){this.stop();return;}
  if(kind==='ready'){this.playReady(volume);return;}
  const id=++this.serial,audio=this.audio??(this.audio=this.create());
  audio.pause();audio.src=source(kind);audio.currentTime=0;audio.volume=Math.min(1,volume)*.3;
  audio.onended=()=>{if(audio.ended)this.stop();};
  try{void Promise.resolve(audio.play()).catch(()=>{if(id===this.serial)this.stop();});}catch{if(id===this.serial)this.stop();}
 }
 /** Loads the wake chime ahead of time (no sound). */
 prepareReady(){if(this.disposed||this.ready)return;const audio=this.create();audio.src=source('ready');audio.load();this.ready=audio;}
 private playReady(volume:number){
  this.prepareReady();const audio=this.ready!;
  audio.pause();audio.currentTime=0;audio.volume=Math.min(1,volume)*.45;
  try{void Promise.resolve(audio.play()).catch(()=>{});}catch{/* autoplay refused: stay silent */}
 }
 stop(){this.serial++;if(this.audio){this.audio.pause();this.audio.removeAttribute('src');this.audio.load();}}
 destroy(){this.stop();if(this.audio)this.audio.onended=null;this.audio=null;if(this.ready){this.ready.pause();this.ready.removeAttribute('src');this.ready.load();this.ready=null;}this.disposed=true;}
}

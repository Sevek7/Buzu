type AudioChannel=Pick<HTMLAudioElement,'src'|'volume'|'currentTime'|'ended'|'onended'|'play'|'pause'|'load'|'removeAttribute'>;
export class InterfaceSounds {
 private audio:AudioChannel|null=null;private serial=0;private disposed=false;
 constructor(private create:()=>AudioChannel=()=>new Audio()){}
 play(kind:'open'|'close',enabled:boolean,volume:number){
  if(this.disposed)return;
  if(!enabled||!Number.isFinite(volume)||volume<=0){this.stop();return;}
  const id=++this.serial,audio=this.audio??(this.audio=this.create());
  audio.pause();audio.src=`/audio/interface/buzu_ui_peek_${kind}.wav`;audio.currentTime=0;audio.volume=Math.min(1,volume)*.3;
  audio.onended=()=>{if(audio.ended)this.stop();};
  try{void Promise.resolve(audio.play()).catch(()=>{if(id===this.serial)this.stop();});}catch{if(id===this.serial)this.stop();}
 }
 stop(){this.serial++;if(this.audio){this.audio.pause();this.audio.removeAttribute('src');this.audio.load();}}
 destroy(){this.stop();if(this.audio)this.audio.onended=null;this.audio=null;this.disposed=true;}
}

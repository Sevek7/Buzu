export type ChatPhase='waiting'|'responding'|'complete'|'error'|'cancelled';
export interface ChatActivity {id:string;phase:ChatPhase}
export interface ConversationCue {phase:ChatPhase;voice:boolean}
export function isChatActivity(value:unknown):value is ChatActivity {if(!value||typeof value!=='object')return false;const v=value as Record<string,unknown>;return typeof v.id==='string'&&v.id.length>0&&v.id.length<80&&['waiting','responding','complete','error','cancelled'].includes(String(v.phase));}
/** Request transitions only. The existing character status callback supplies update(); no timer/RAF or model-output parsing. */
export class ConversationActing {
 private current:{id:string;phase:ChatPhase;start:number;posed:boolean;suppressed:boolean}|null=null;
 private seen:string[]=[];private lastVoice=-Infinity;
 constructor(private options:{apply:(cue:ConversationCue)=>boolean;clear:()=>void;now:()=>number;canAct:()=>boolean;canSound:()=>boolean;personality:()=>'quiet'|'balanced'|'playful';random?:()=>number}){}
 accept(event:ChatActivity){
  if(!isChatActivity(event))return;
  if(event.phase==='waiting'){
   if(this.seen.includes(event.id))return;this.seen.push(event.id);if(this.seen.length>12)this.seen.shift();this.current=null;this.options.clear();
   this.current={id:event.id,phase:event.phase,start:this.options.now(),posed:false,suppressed:!this.options.canAct()};return;
  }
  const c=this.current;if(!c||c.id!==event.id||['complete','error','cancelled'].includes(c.phase))return;
  if(event.phase==='responding'&&c.phase!=='waiting')return;c.phase=event.phase;
  if(!this.options.canAct()){this.reset();return;}if(c.suppressed)return;
  if(event.phase==='cancelled'){this.options.clear();return;}
  if(event.phase==='responding'){if(c.posed&&!this.options.apply({phase:'responding',voice:false}))c.suppressed=true;return;}
  const mode=this.options.personality(),chance=mode==='quiet'?0:mode==='playful'?1:.5;
  const voice=event.phase==='complete'&&this.options.canSound()&&this.options.now()-c.start>=1.5&&this.options.now()-this.lastVoice>=45&&(this.options.random??Math.random)()<chance;
  if(this.options.apply({phase:event.phase,voice})){if(voice)this.lastVoice=this.options.now();}else c.suppressed=true;
 }
 update(){const c=this.current;if(!c||c.suppressed||c.phase!=='waiting'||c.posed||this.options.now()-c.start<.6)return;if(!this.options.canAct()){this.reset();return;}c.posed=true;if(!this.options.apply({phase:'waiting',voice:false})){c.posed=false;c.suppressed=true;}}
 interrupt(){if(this.current)this.current.suppressed=true;}
 reset(){this.current=null;this.options.clear();}
}

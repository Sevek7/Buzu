import type {FlameExpression} from '../flame/flameDesign';

export type InteractionStage='happy'|'confused'|'grumpy'|'exasperated'|'dizzy'|'approach';
export interface InteractionReaction {name:FlameExpression;stage:InteractionStage;strength:number;voiceKey:string;speak:boolean;interrupt?:boolean}
interface Point{x:number;y:number}
interface Pointer {
 id:number;start:Point;last:Point;sampleTime:number;pressTime:number;
 dragging:boolean;dizzy:boolean;speed:number;fastFor:number;startedAt:number;
 liftSent:boolean;
}
export const interactionRules={dragThreshold:7,fastSpeed:1050,fastDuration:.12,clickWindow:8,voiceGap:4.5,approachGap:18} as const;
const validPoint=(p:Point)=>Number.isFinite(p.x)&&Number.isFinite(p.y);

/** User-input policy only. No timers, RAF, idle decisions, DOM or audio work.
 * Cooldowns use the controller clock; velocity uses pointer sample timestamps
 * so multiple samples in one drawing frame still measure correctly. */
export class BuzuInteractionEngine {
 private pointer:Pointer|null=null;private disposed=false;
 private clicks=0;private lastTap=-Infinity;private lastReaction=-Infinity;
 private lastVoice=-Infinity;private lastApproach=-Infinity;private approachArmed=false;
 private previous=new Map<InteractionStage,FlameExpression>();
 constructor(private random:()=>number=Math.random){}
 get pointerId(){return this.pointer?.id??null;}
 get dragging(){return this.pointer?.dragging??false;}
 get dizzy(){return this.pointer?.dizzy??false;}
 private unit(){const value=this.random();return Number.isFinite(value)?Math.max(0,Math.min(.99999999,value)):0;}
 private pick(stage:InteractionStage,pool:readonly FlameExpression[]){const candidates=pool.length>1?pool.filter(name=>name!==this.previous.get(stage)):pool;const name=candidates[Math.floor(this.unit()*candidates.length)]!;this.previous.set(stage,name);return name;}
 private speech(now:number,busy:boolean){if(busy||now-this.lastVoice<interactionRules.voiceGap)return false;this.lastVoice=now;return true;}
 private reaction(stage:InteractionStage,now:number,busy:boolean,interrupt=false):InteractionReaction{
  const pool:Record<InteractionStage,readonly FlameExpression[]>={happy:['happy','excited'],confused:['curious','thinking'],grumpy:['grumpy'],exasperated:['bored'],dizzy:['dizzy'],approach:['curious','bashful','happy']};
  const name=this.pick(stage,pool[stage]);this.lastReaction=now;
  const speak=interrupt||this.speech(now,busy);if(interrupt)this.lastVoice=now;
  return{name,stage,strength:stage==='grumpy'?.42+this.unit()*.12:1,voiceKey:stage==='confused'?'confused':name,speak,interrupt};
 }
 press(id:number,p:Point,sampleTime:number){
  if(this.disposed||this.pointer||!validPoint(p)||!Number.isFinite(sampleTime))return false;
  this.pointer={id,start:{...p},last:{...p},sampleTime,pressTime:sampleTime,dragging:false,dizzy:false,speed:0,fastFor:0,startedAt:0,liftSent:false};
  this.approachArmed=false;return true;
 }
 move(id:number,p:Point,sampleTime:number,now:number,voiceBusy=false){
  const pointer=this.pointer;
  if(this.disposed||!pointer||id!==pointer.id||!validPoint(p)||!Number.isFinite(sampleTime)||!Number.isFinite(now))return{started:false,dragging:false,reaction:null};
  const distance=Math.hypot(p.x-pointer.start.x,p.y-pointer.start.y),travel=Math.hypot(p.x-pointer.last.x,p.y-pointer.last.y),dt=sampleTime-pointer.sampleTime;
  let started=false,reaction:InteractionReaction|null=null;
  if(!pointer.dragging&&distance>=interactionRules.dragThreshold){pointer.dragging=true;pointer.startedAt=now;started=true;}
  if(dt>0&&dt<=.25){
   const speed=Math.min(6000,travel/Math.max(.004,dt));
   pointer.speed+=(speed-pointer.speed)*(1-Math.exp(-dt/.08));
   pointer.fastFor=pointer.speed>=interactionRules.fastSpeed?pointer.fastFor+dt:Math.max(0,pointer.fastFor-dt*.8);
   const flick=distance>=180&&speed>=2200&&sampleTime-pointer.pressTime>=.06;
   if(pointer.dragging&&!pointer.dizzy&&(pointer.fastFor>=interactionRules.fastDuration||flick)){
    // The new hanging recording owns speech throughout a pickup. Dizziness
    // can change the face without replacing it with a second voice.
    pointer.dizzy=true;reaction=this.reaction('dizzy',now,true);
   }
  }else if(dt>.25){pointer.speed=0;pointer.fastFor=0;}
  // Duplicate/out-of-order samples must not corrupt the velocity time origin.
  if(dt>0){pointer.last={...p};pointer.sampleTime=sampleTime;}
  return{started,dragging:pointer.dragging,reaction};
 }
 release(id:number,now:number,cancelled=false,voiceBusy=false){
  const pointer=this.pointer;if(this.disposed||!pointer||pointer.id!==id)return null;
  this.pointer=null;
  if(pointer.dragging)return{kind:'drag' as const,dizzy:pointer.dizzy,cancelled,reaction:null};
  if(cancelled)return null;
  return{kind:'tap' as const,dizzy:false,cancelled:false,reaction:this.tap(now,voiceBusy)};
 }
 tap(now:number,voiceBusy=false):InteractionReaction|null{
  if(this.disposed||!Number.isFinite(now))return null;
  if(now-this.lastTap>interactionRules.clickWindow)this.clicks=0;
  this.lastTap=now;this.clicks=Math.min(7,this.clicks+1);
  // Explicit taps replace the current response immediately. Ambient/drag
  // speech still uses the normal cooldown; clicks have no deferred backlog.
  const stage=this.clicks<=2?'happy':this.clicks<=4?'confused':this.clicks<=6?'grumpy':'exasperated';
  // Continued poking ends in a weary sigh, not a sudden celebration. Keep
  // this saturated until a quiet click window allows a fresh friendly start.
  return this.reaction(stage,now,voiceBusy,true);
 }
 /** The adapter calls this from the existing render loop only during a drag. */
 dragVoice(now:number,_voiceBusy:boolean):string|null{
  const pointer=this.pointer;if(this.disposed||!pointer?.dragging)return null;
  // An intentional pickup replaces previous speech once, after a short grace.
  // Never loop a recording or enqueue a late voice after release.
  if(!pointer.liftSent&&now-pointer.startedAt>=.2){pointer.liftSent=true;this.lastVoice=now;return 'drag_suspended';}
  return null;
 }
 landingVoice(now:number,voiceBusy:boolean){return !this.disposed&&this.speech(now,voiceBusy)?'drag_land':null;}
 approach(distance:number,now:number,available:boolean,voiceBusy=false,profile:'quiet'|'balanced'|'playful'='balanced'):InteractionReaction|null{
  if(this.disposed||this.pointer||!Number.isFinite(distance)||!Number.isFinite(now))return null;
  if(distance>1.3){this.approachArmed=true;return null;}
  if(distance>1||!this.approachArmed)return null;
  this.approachArmed=false;
  if(!available||now-this.lastReaction<6||now-this.lastApproach<interactionRules.approachGap)return null;
  this.lastApproach=now;if(profile==='quiet'||this.unit()>(profile==='playful'?.65:.4))return null;
  return this.reaction('approach',now,voiceBusy);
 }
 interrupt(){this.pointer=null;this.clicks=0;this.lastTap=-Infinity;this.approachArmed=false;}
 reset(){this.interrupt();this.lastReaction=this.lastVoice=this.lastApproach=-Infinity;this.previous.clear();}
 destroy(){this.interrupt();this.disposed=true;}
}

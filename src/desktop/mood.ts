import type {Mood} from '../character/characterTypes';
import type {FlameExpression} from '../flame/flameDesign';

/** Future weather context feeds the same decision; nothing fetches it yet. */
export type MoodWeather='clear'|'rain'|'cloudy'|'snow'|'hot'|'cold';
export type MoodName='neutral'|'bright'|'calm'|'sleepy'|'tired';
export type MoodPersonality='quiet'|'balanced'|'playful';
export interface MoodInput {enabled:boolean;hour:number;onBattery:boolean;batteryPercent:number|null;weather?:MoodWeather|null}
export interface MoodAmbient {expression:FlameExpression;strength:number;interval:number}
export interface MoodDecision {mood:MoodName;idle:Mood;ambient:MoodAmbient|null}
export interface BatteryReading {onBattery:boolean;batteryPercent:number|null}

export const lowBatteryPercent=20;
/** Local hours where the time-of-day mood changes. */
export const moodBoundaries=[5,6,11,18,23] as const;

const decisions:Record<MoodName,MoodDecision>={
 neutral:{mood:'neutral',idle:'neutral',ambient:null},
 calm:{mood:'calm',idle:'neutral',ambient:null},
 // Existing assets only: drooping lids plus an occasional silent yawn.
 sleepy:{mood:'sleepy',idle:'sleepy',ambient:{expression:'sleepy',strength:.85,interval:240}},
 // Morning reuses the happy idle mood and an occasional soft grin.
 bright:{mood:'bright',idle:'happy',ambient:{expression:'grin',strength:.6,interval:180}},
 // Low battery: heavy lids with an occasional mild worried look.
 tired:{mood:'tired',idle:'sleepy',ambient:{expression:'worried',strength:.45,interval:300}},
};

export const batteryLow=(b:BatteryReading)=>b.onBattery&&b.batteryPercent!==null&&b.batteryPercent<=lowBatteryPercent;

export function timeMood(hour:number):MoodName{
 const h=((Math.floor(hour)%24)+24)%24;
 if(h>=23||h<5)return 'sleepy';
 if(h>=6&&h<11)return 'bright';
 if(h>=18)return 'calm';
 return 'neutral';
}

function weatherMood(weather:MoodWeather):MoodName{
 return weather==='clear'?'bright':weather==='hot'?'tired':'calm';
}

/** Priority: disabled → neutral, low battery → tired, night → sleepy,
 * weather (when supplied) → its mood, otherwise the time of day. */
export function decideMood(input:MoodInput):MoodDecision{
 if(!input.enabled)return decisions.neutral;
 if(batteryLow(input))return decisions.tired;
 const time=timeMood(input.hour);
 if(time==='sleepy'||!input.weather)return decisions[time];
 return decisions[weatherMood(input.weather)];
}

/** The next local time at which timeMood can change: one one-shot timer. */
export function nextMoodBoundary(now:Date):Date{
 for(let day=0;day<2;day++)for(const hour of moodBoundaries){
  const next=new Date(now.getFullYear(),now.getMonth(),now.getDate()+day,hour,0,0,0);
  if(next.getTime()>now.getTime())return next;
 }
 return new Date(now.getTime()+3600_000);
}

export const ambientInterval=(base:number,personality:MoodPersonality)=>base*(personality==='quiet'?2:personality==='playful'?.6:1);

export interface MoodActingOptions {
 setIdle:(idle:Mood)=>void;
 /** Starts a one-shot expression through the existing playback; false when the character is busy. */
 apply:(expression:FlameExpression,strength:number,voice:boolean)=>boolean;
 now:()=>number;canAct:()=>boolean;canSound:()=>boolean;reducedMotion:()=>boolean;
 personality:()=>MoodPersonality;random?:()=>number;
}

/** Mood transitions only. The caller's existing character status callback
 * supplies update(); no timer, frame loop or polling lives here. */
export class MoodActing{
 private decision:MoodDecision=decisions.neutral;private nextAmbient=Infinity;
 private wasLow=false;private charged:number|null=null;
 constructor(private options:MoodActingOptions){}
 get current(){return this.decision;}
 set(decision:MoodDecision){
  const changed=decision!==this.decision;this.decision=decision;
  this.options.setIdle(this.options.canAct()?decision.idle:'neutral');
  if(changed)this.schedule(.5);
 }
 /** Feed every battery reading; a low-on-battery reading followed by AC power yields one happy reaction. */
 battery(reading:BatteryReading,enabled:boolean){
  if(!enabled){this.wasLow=false;this.charged=null;return;}
  if(batteryLow(reading))this.wasLow=true;
  else if(!reading.onBattery&&this.wasLow){this.wasLow=false;this.charged=this.options.now();}
 }
 update(){
  const now=this.options.now();
  if(!this.options.canAct()){this.options.setIdle('neutral');if(this.charged!==null&&now-this.charged>30)this.charged=null;return;}
  this.options.setIdle(this.decision.idle);
  if(this.charged!==null){
   if(now-this.charged>30){this.charged=null;}
   else{
    const voice=this.options.personality()!=='quiet'&&this.options.canSound();
    if(this.options.apply('happy',1,voice)){this.charged=null;this.schedule(1);}
    return;
   }
  }
  const ambient=this.decision.ambient;
  if(!ambient||this.options.reducedMotion()||now<this.nextAmbient)return;
  // Busy (click, drag, conversation, voice): try again a little later.
  if(this.options.apply(ambient.expression,ambient.strength,false))this.schedule(1);else this.nextAmbient=now+20;
 }
 /** Inactivity drops any pending reaction and restarts the ambient cadence. */
 suspend(){this.charged=null;this.schedule(.5);this.options.setIdle('neutral');}
 private schedule(fraction:number){
  const ambient=this.decision.ambient;
  if(!ambient){this.nextAmbient=Infinity;return;}
  const base=ambientInterval(ambient.interval,this.options.personality());
  this.nextAmbient=this.options.now()+base*fraction*(.75+.5*(this.options.random??Math.random)());
 }
}

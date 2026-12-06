export interface ActionBeatTiming{beat:number;at:number}
export function actionBeatDelay(duration:number,timing:ActionBeatTiming|null){
 return timing&&Number.isFinite(timing.beat)&&Number.isFinite(timing.at)&&timing.beat>.1&&timing.beat<.9?Math.max(0,Math.min(8,timing.at-duration*timing.beat)):0;
}
/** Move one authored beat later on the existing clock, with continuous speed.
 * Before/after the beat the rest of the action retains its original duration. */
export function retimeActionAge(age:number,duration:number,timing:ActionBeatTiming|null){
 const delay=actionBeatDelay(duration,timing);if(!delay||!timing)return age;
 const target=duration*timing.beat,at=target+delay;
 if(age>=at)return age-delay;
 const u=Math.max(0,age/at),ratio=target/at;
 // Positive rational easing reaches the authored beat with unit exit speed.
 return target*ratio*u/(1+(ratio-1)*u);
}

export type EntrancePhase='pending'|'playing'|'done';
export const entranceDuration=6400;

/** One finite shell entrance, never an animation clock or a persisted setting. */
export class IslandEntrance {
 private phase:EntrancePhase='pending';
 private fallback:ReturnType<typeof setTimeout>|undefined;
 private disposed=false;
 constructor(private changed:(phase:EntrancePhase)=>void){}
 start(allowed:boolean){
  if(this.disposed||this.phase!=='pending')return false;
  if(!allowed){this.finish();return false;}
  this.phase='playing';this.changed(this.phase);
  // animationend is primary; a bounded fallback also handles interrupted CSS.
  this.fallback=setTimeout(()=>this.finish(),entranceDuration+150);
  return true;
 }
 finish(){
  clearTimeout(this.fallback);this.fallback=undefined;
  if(this.disposed||this.phase==='done')return;
  this.phase='done';this.changed(this.phase);
 }
 destroy(){clearTimeout(this.fallback);this.fallback=undefined;this.disposed=true;}
}

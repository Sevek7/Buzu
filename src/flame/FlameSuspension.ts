import type {CharacterState} from '../character/characterTypes';
import {clamp} from '../animation/easing';
import {advanceSpring,spring} from '../animation/spring';

/** Flame-only drawing offsets on the controller clock. Never mutates the
 * controller state, schedules work, or changes authored/manual joint poses. */
export class FlameSuspension{
 private clock:number|null=null;private start=0;private wasHeld=false;
 private weight=0;private x=0;private velocity=0;private swing=spring();
 reset(){this.clock=null;this.start=0;this.wasHeld=false;this.weight=0;this.velocity=0;this.swing=spring();}
 sample(state:CharacterState,clock:number,held:boolean,maxDelta=.05,bodyVisible=true):CharacterState{
  if(!Number.isFinite(clock))return state;
  if(this.clock!==null&&clock<this.clock)this.reset();
  const dt=this.clock===null?0:clamp(clock-this.clock,0,maxDelta);this.clock=clock;
  if(held&&!this.wasHeld){this.start=clock;this.x=state.rootX;}
  this.wasHeld=held;
  if(state.reducedMotion||!held&&this.weight<.0001){this.weight=0;this.velocity=0;this.swing.value=0;this.swing.velocity=0;this.x=state.rootX;return state;}
  this.weight+=((held?1:0)-this.weight)*(1-Math.exp(-dt*(held?7:5)));
  const speed=held&&dt>0?clamp((state.rootX-this.x)/dt,-450,450):0;this.x=state.rootX;
  this.velocity+=(speed-this.velocity)*(1-Math.exp(-dt*9));
  const age=Math.max(0,clock-this.start),wave=Math.sin(age*4.8),kick=Math.sin(age*8.2);
  // Sample the traveling target inside the spring substeps as well; holding
  // a frame-end target for an entire 30 Hz frame would shift the swing phase.
  const steps=Math.max(1,Math.ceil(dt/(1/120))),step=dt/steps;
  for(let i=0;i<steps;i++){
   const phase=age-dt+(i+.5)*step,target=held?clamp(Math.sin(phase*4.8)*5.5-this.velocity*.025,-8,8):0;
   advanceSpring(this.swing,target,step,48,9);
  }
  const angle=this.swing.value;
  if(this.weight<.0001&&!held)return state;
  const w=this.weight,s={...state},tilt=angle*w,rad=tilt*Math.PI/180;
  s.rootRotation*=1-.65*w;
  s.headAngle-=tilt*.22;
  if(!bodyVisible)return s;
  s.bodyAngle+=tilt;
  // The body rig rotates around the hips. Compensate to hang from the neck
  // instead, keeping shoulders attached beneath the stationary grabbed head.
  s.bodyX-=335*Math.sin(rad)/2;s.bodyY+=335*(Math.cos(rad)-1)/2;
  s.footLeftY-=w*(8+Math.max(0,kick)*17);s.footRightY-=w*(8+Math.max(0,-kick)*17);
  s.footLeftAngle+=w*(8+kick*17);s.footRightAngle-=w*(8-kick*17);
  s.footLeftX-=w*(3+wave*3);s.footRightX+=w*(3-wave*3);
  s.armLeftAngle+=w*(-8+Math.sin(age*7)*9);s.armRightAngle+=w*(8+Math.sin(age*7+1.2)*9);
  s.armBendLeft-=w*(.06+.04*Math.sin(age*7));s.armBendRight-=w*(.06+.04*Math.sin(age*7+1.2));
  s.armHandLeft+=w*Math.sin(age*6)*9;s.armHandRight-=w*Math.sin(age*6+1.2)*9;
  s.pawOpenLeft=Math.max(s.pawOpenLeft,w*.8);s.pawOpenRight=Math.max(s.pawOpenRight,w*.8);
  return s;
 }
}

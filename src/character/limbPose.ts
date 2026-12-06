import { config } from './BuzuConfig';
import type { CharacterState } from './characterTypes';
import { clamp } from '../animation/easing';
export const finiteLimb=(value:number,min:number,max:number)=>Number.isFinite(value)?clamp(value,min,max):0;
export interface ResolvedArm { shoulderX:number;shoulderY:number;handX:number;handY:number;handAngle:number;bend:number }
export function resolveArm(out:ResolvedArm,s:CharacterState,side:'Left'|'Right'):ResolvedArm {
  const c=config.limbs,p=config.pivots[`arm${side}`],anchor=config.pivots[`shoulder${side}`],sign=side==='Left'?1:-1;
  const lift=s.armLift*(1-clamp(s[`armOverride${side}`]));
  const x=sign*lift*.16+finiteLimb(s[`arm${side}X`],-24,24),y=-lift*.68+(s.bodyScaleY-1)*-65+finiteLimb(s[`arm${side}Y`],-32,16);
  const legacy=finiteLimb(sign*lift*.45+s[`arm${side}Angle`],-100,100),a=legacy*Math.PI/180;
  const center=side==='Left'?306:394;
  let hx=p[0]+(center-p[0])*Math.cos(a)-6*Math.sin(a)+x;
  let hy=p[1]+(center-p[0])*Math.sin(a)+6*Math.cos(a)+y;
  out.shoulderX=350+(anchor[0]-350)*s.bodyScaleX;out.shoulderY=600+(anchor[1]-600)*s.bodyScaleY;
  hy-=finiteLimb(s[`armReach${side}`],0,1)*c.reachDistance;
  const r=finiteLimb(s[`armShoulder${side}`],-c.shoulderLimit,c.shoulderLimit)*Math.PI/180,dx=hx-out.shoulderX,dy=hy-out.shoulderY;
  hx=out.shoulderX+dx*Math.cos(r)-dy*Math.sin(r);hy=out.shoulderY+dx*Math.sin(r)+dy*Math.cos(r);
  hx=clamp(hx,side==='Left'?230:372,side==='Left'?328:470);hy=clamp(hy,382,520);
  const distance=Math.hypot(hx-out.shoulderX,hy-out.shoulderY),ratio=Math.min(1,c.maxArmLength/Math.max(.001,distance));
  out.handX=out.shoulderX+(hx-out.shoulderX)*ratio;out.handY=out.shoulderY+(hy-out.shoulderY)*ratio;
  out.handAngle=Math.atan2(out.handY-out.shoulderY,out.handX-out.shoulderX)*180/Math.PI+90+sign*18+legacy*.15+finiteLimb(s[`armHand${side}`],-c.handLimit,c.handLimit);
  out.bend=finiteLimb(s[`armBend${side}`],-1,1);return out;
}

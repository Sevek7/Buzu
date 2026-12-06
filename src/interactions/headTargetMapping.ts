import { config } from '../character/BuzuConfig';
import type { CharacterState } from '../character/characterTypes';
import { clamp } from '../animation/easing';
export interface HeadTarget { x:number; y:number }
/** Invert the current root, body and head roll frames before mapping the pointer. */
export function mapPointerToHead(out:HeadTarget,x:number,y:number,s:CharacterState): HeadTarget {
  if (!Number.isFinite(x)||!Number.isFinite(y)) {out.x=out.y=0;return out;}
  let px=x-s.rootX,py=y-s.rootY;
  const inverseRotate=(angle:number,cx:number,cy:number) => {
    const r=-angle*Math.PI/180,cos=Math.cos(r),sin=Math.sin(r),dx=px-cx,dy=py-cy;
    px=cx+dx*cos-dy*sin;py=cy+dx*sin+dy*cos;
  };
  inverseRotate(s.rootRotation,350,605);
  px-=s.bodyX;py-=s.bodyY;inverseRotate(clamp(s.bodyAngle+s.bodyFollow,-config.limits.body,config.limits.body),350,560);
  px-=s.headX;py-=s.headY+clamp(s.restPose)*config.artwork.restingHeadDrop;inverseRotate(clamp(s.headAngle+s.headRoll,-config.limits.head,config.limits.head),350,427);
  const c=config.headTracking;
  out.x=clamp((px-c.centerX)/c.pointerRangeX,-1,1);
  out.y=clamp((py-c.centerY)/c.pointerRangeY,-1,1);
  return out;
}

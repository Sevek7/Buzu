import { config } from './BuzuConfig';
import { clamp, smoothstep } from '../animation/easing';
import type { Point } from './headPerspective';

export const clampFold = (amount:number):number => Number.isFinite(amount) ? clamp(amount) : 0;

/** Compatible B/C key poses derived from each approved A control point, in master space. */
export function deriveEarFoldPoint(out:Point,x:number,y:number,pose:.5|1,inner=false):Point {
  const c=config.earFold, heightWeight=smoothstep((265-y)/170);
  // Carry the recognizable spiral as a rounded lobe instead of flattening its opening.
  const curlCarrier=smoothstep((210-x)/65)*smoothstep((265-y)/95);
  const w=heightWeight+(1-heightWeight)*curlCarrier;
  const dx=pose===.5?c.softShiftX:c.deepShiftX, dy=pose===.5?c.softShiftY:c.deepShiftY;
  // A fixed attachment, progressive downward/inward arc, and a small forward-volume bulge.
  out.x=x+dx*w+(x-198)*c.upperWidthGain*w*pose;
  out.y=y+dy*w;
  // Reduce the interior along the height field, avoiding a pinch at the curl-carrier boundary.
  if(inner) {out.x+=(226-x)*c.innerNarrowing*heightWeight*pose;out.y+=c.innerDrop*heightWeight*pose;}
  return out;
}

/** One continuous A→B→C interpolation; delayed tip influence stays spatially smooth. */
export function mixEarFoldPoint(out:Point,x:number,y:number,bx:number,by:number,cx:number,cy:number,fold:number,tip:number):Point {
  fold=clampFold(fold);tip=clamp(clampFold(tip),Math.max(0,fold-config.earFold.maxTipLag),Math.min(1,fold+config.earFold.maxTipLag));
  const tipWeight=smoothstep((215-y)/105)*smoothstep((240-x)/100);
  const local=clampFold(fold+(tip-fold)*tipWeight);
  const low=local<=.5, t=smoothstep(low?local*2:(local-.5)*2);
  out.x=low?x+(bx-x)*t:bx+(cx-bx)*t;
  out.y=low?y+(by-y)*t:by+(cy-by)*t;
  return out;
}

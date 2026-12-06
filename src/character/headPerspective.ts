import { config } from './BuzuConfig';
import { clamp } from '../animation/easing';
export interface Point { x: number; y: number }
export interface FeaturePose extends Point { scaleX: number; scaleY: number }
export interface HeadPerspective {
  yaw: number; pitch: number; neutral: boolean;
  eyeLeft: FeaturePose; eyeRight: FeaturePose; earLeft: FeaturePose; earRight: FeaturePose;
  nose: FeaturePose; mouth: FeaturePose; cheekLeft: FeaturePose; cheekRight: FeaturePose;
  muzzle: FeaturePose; forelock: FeaturePose;
}
export const finiteAngle = (n: number, limit: number) => Number.isFinite(n) ? clamp(n,-limit,limit) : 0;
const feature = (): FeaturePose => ({ x:0,y:0,scaleX:1,scaleY:1 });
export const createHeadPerspective = (): HeadPerspective => ({
  yaw:0,pitch:0,neutral:true,eyeLeft:feature(),eyeRight:feature(),earLeft:feature(),earRight:feature(),
  nose:feature(),mouth:feature(),cheekLeft:feature(),cheekRight:feature(),muzzle:feature(),forelock:feature(),
});

/** Tuned shallow ellipsoid projection. Positive yaw looks right; positive pitch looks up. */
export function updateHeadPerspective(out: HeadPerspective, yaw: number, pitch: number): HeadPerspective {
  const c=config.headTracking;
  out.yaw=finiteAngle(yaw,c.yawLimit); out.pitch=finiteAngle(pitch,c.pitchLimit);
  out.neutral=out.yaw===0 && out.pitch===0;
  const yn=out.yaw/c.yawLimit, pn=out.pitch/c.pitchLimit, ay=Math.abs(yn), ap=Math.abs(pn);
  const yr=out.yaw*Math.PI/180, pr=out.pitch*Math.PI/180;
  const cy=Math.cos(yr), sy=Math.sin(yr), cp=Math.cos(pr), sp=Math.sin(pr);
  const project=(f:FeaturePose,x:number,y:number,depth:number,sx=1,scaleY=1) => {
    const dx=x-350,dy=y-335,z=depth*cy-dx*sy;
    f.x=350+dx*cy+depth*sy; f.y=335+dy*cp-z*sp; f.scaleX=sx; f.scaleY=scaleY;
  };
  const eyeY=1-ap*.025+pn*.012-ay*.01;
  project(out.eyeLeft,278,348,55,1-.06*yn*yn+.08*yn,eyeY);
  project(out.eyeRight,422,348,55,1-.06*yn*yn-.08*yn,eyeY);
  project(out.earLeft,249,275,-18,1-.065*ay+.085*yn,1+.015*pn+.01*yn);
  project(out.earRight,451,275,-18,1-.065*ay-.085*yn,1+.015*pn-.01*yn);
  // Shared depth and centerline keep nose and every mouth expression aligned.
  project(out.nose,350,388,72,1-.025*ay,1-.02*ap);
  project(out.mouth,350,405,72,1-.025*ay,1-.02*ap);
  project(out.cheekLeft,232,407,36,1-.06*ay+.07*yn,1-.025*ap);
  project(out.cheekRight,471,407,36,1-.06*ay-.07*yn,1-.025*ap);
  project(out.muzzle,350,408,62,1-.055*ay,1-.03*ap);
  project(out.forelock,350,246,28,1-.045*ay,1-.015*ap);
  return out;
}

/** Smooth contour field, applied to the original outline's existing Bézier controls. */
export function deformHeadContour(out: Point,x:number,y:number,yaw:number,pitch:number): Point {
  const yn=finiteAngle(yaw,config.headTracking.yawLimit)/config.headTracking.yawLimit;
  const pn=finiteAngle(pitch,config.headTracking.pitchLimit)/config.headTracking.pitchLimit;
  const dx=x-350,dy=y-335,u=clamp(dx/176,-1.2,1.2),v=clamp(dy/140,-1.2,1.2);
  out.x=350+dx*(1-.03*Math.abs(yn))+yn*6*(1-u*u)*(1-.2*v*v);
  out.y=335+dy*(1-.018*Math.abs(pn))+pn*2*(1-v*v)+yn*pn*u*1.5;
  return out;
}

/** Parse once; reuse output slots. Neutral returns the exact approved path string. */
export class HeadContourPath {
  private tokens: string[]; private output: string[]; private point={x:0,y:0};
  constructor(readonly original: string) {
    this.tokens=original.match(/[MCQLZ]|[-+]?(?:\d*\.\d+|\d+)(?:e[-+]?\d+)?/gi) ?? [];
    this.output=this.tokens.slice();
  }
  at(yaw:number,pitch:number): string {
    if (yaw===0 && pitch===0) return this.original;
    for(let i=0;i<this.tokens.length;i++) {
      if (/^[MCQLZ]$/i.test(this.tokens[i])) continue;
      deformHeadContour(this.point,Number(this.tokens[i]),Number(this.tokens[i+1]),yaw,pitch);
      this.output[i]=this.point.x.toFixed(3); this.output[i+1]=this.point.y.toFixed(3); i++;
    }
    return this.output.join(' ');
  }
}

/** A local affine transform, leaving artwork and its nested clip paths together. */
export function featureTransform(f:FeaturePose,originX:number,originY:number): string {
  return `translate(${f.x} ${f.y}) scale(${f.scaleX} ${f.scaleY}) translate(${-originX} ${-originY})`;
}

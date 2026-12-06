import {clamp} from './AudioTypes';
export const SAMPLE_RATE=48000,LEAD=.025,TAIL=.22;
export const soundDuration=(duration:number)=>LEAD+duration+TAIL;
export function amplitudeCurve(length:number,attack:number,release:number,softness:number):Float32Array{
  const a=Math.min(attack*(1+softness*.6),length*.32),r=Math.min(release*(.65+softness*.5),length*.52),curve=new Float32Array(128);
  for(let i=0;i<curve.length;i++){const t=i/(curve.length-1)*length;const rise=.5-.5*Math.cos(Math.PI*clamp(t/a,0,1)),fall=.5-.5*Math.cos(Math.PI*clamp((length-t)/r,0,1));curve[i]=rise*fall;}
  curve[0]=curve[curve.length-1]=0;return curve;
}
export function interpolatePitch(points:readonly number[],p:number):number{const x=clamp(p,0,1)*(points.length-1),i=Math.min(points.length-2,Math.floor(x)),w=(1-Math.cos(Math.PI*(x-i)))/2;return points[i]+(points[i+1]-points[i])*w;}

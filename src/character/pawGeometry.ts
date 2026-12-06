import type { CharacterState } from './characterTypes';
import { clamp,smootherstep } from '../animation/easing';

export const pawPoseNames=['neutral','open','clap','peekaboo','reach'] as const;
export type PawPoseName=typeof pawPoseNames[number];
export interface PawAppearance {radiusX:number;radiusY:number;lobes:number;padOpacity:number;padScale:number;turn:number;pose:PawPoseName}
/** Shared proportions keep every pose recognizably the same small feline paw. */
export const pawPoses:Record<PawPoseName,Readonly<PawAppearance>>={
  neutral:{radiusX:28,radiusY:28,lobes:.07,padOpacity:.62,padScale:.9,turn:0,pose:'neutral'},
  open:{radiusX:30,radiusY:29,lobes:.08,padOpacity:1,padScale:1,turn:0,pose:'open'},
  clap:{radiusX:27.2,radiusY:29.5,lobes:.055,padOpacity:.20,padScale:.86,turn:0,pose:'clap'},
  peekaboo:{radiusX:29,radiusY:28,lobes:.065,padOpacity:0,padScale:.94,turn:1,pose:'peekaboo'},
  reach:{radiusX:26.5,radiusY:30,lobes:.06,padOpacity:.7,padScale:.9,turn:0,pose:'reach'},
};
const channels=[['Open','open'],['Clap','clap'],['Peek','peekaboo'],['Reach','reach']] as const;
const safeWeight=(value:number)=>Number.isFinite(value)?clamp(value):0;
export function resolvePaw(out:PawAppearance,s:CharacterState,side:'Left'|'Right'):PawAppearance{
  let sum=0,largest=0;out.pose='neutral';out.turn=0;
  for(const [channel] of channels)sum+=safeWeight(s[`paw${channel}${side}`]);
  const neutral=1-Math.min(1,sum),denominator=Math.max(1,sum);largest=neutral;
  out.radiusX=pawPoses.neutral.radiusX*neutral;out.radiusY=pawPoses.neutral.radiusY*neutral;
  out.lobes=pawPoses.neutral.lobes*neutral;out.padOpacity=pawPoses.neutral.padOpacity*neutral;out.padScale=pawPoses.neutral.padScale*neutral;
  for(const [channel,name] of channels){
    const weight=safeWeight(s[`paw${channel}${side}`])/denominator,p=pawPoses[name];
    out.radiusX+=p.radiusX*weight;out.radiusY+=p.radiusY*weight;out.lobes+=p.lobes*weight;
    out.padOpacity+=p.padOpacity*weight;out.padScale+=p.padScale*weight;
    out.turn+=p.turn*weight;
    if(weight>largest){largest=weight;out.pose=name;}
  }
  // A shallow foreshortening cues the turn. Pink pads vanish before the back faces us.
  out.radiusX*=1-.10*Math.sin(Math.PI*out.turn)**2;
  out.padOpacity*=1-smootherstep((out.turn-.1)/.55);
  return out;
}

export interface PawPoint {x:number;y:number;dx:number;dy:number}
/** Three shallow toe cushions, with no separated digits, thumb, claws or joints. */
export function pawPoint(out:PawPoint,p:PawAppearance,t:number):PawPoint{
  const u=Math.atan2(Math.sin(t+Math.PI/2),Math.cos(t+Math.PI/2)),window=Math.exp(-((u/.95)**6));
  const ripple=p.lobes*Math.cos(8*u)*window;
  const derivative=p.lobes*window*(-8*Math.sin(8*u)-Math.cos(8*u)*6*u**5/.95**6);
  const radius=1+ripple,c=Math.cos(t),s=Math.sin(t);
  out.x=p.radiusX*c*radius;out.y=p.radiusY*s*radius;
  out.dx=p.radiusX*(-s*radius+c*derivative);out.dy=p.radiusY*(c*radius+s*derivative);
  return out;
}

/** Cubic Hermite segments preserve the toe cushions during every pose blend. */
export function pawArc(p:PawAppearance,from:number,to:number,hx:number,hy:number,angle:number):string{
  const r=angle*Math.PI/180,c=Math.cos(r),s=Math.sin(r),count=Math.ceil((to-from)/(Math.PI/12)),step=(to-from)/count;
  const a={x:0,y:0,dx:0,dy:0},b={...a};let path='';
  const point=(x:number,y:number)=>`${(hx+x*c-y*s).toFixed(3)} ${(hy+x*s+y*c).toFixed(3)}`;
  pawPoint(a,p,from);
  for(let i=1;i<=count;i++){
    pawPoint(b,p,from+i*step);
    path+=` C${point(a.x+a.dx*step/3,a.y+a.dy*step/3)} ${point(b.x-b.dx*step/3,b.y-b.dy*step/3)} ${point(b.x,b.y)}`;
    Object.assign(a,b);
  }
  return path;
}
/** One compound fill: three toe pads and a soft, three-lobed central bean. */
export const pawPadArtwork='M-8 -12 A5 6 0 1 1 -18 -12 A5 6 0 1 1 -8 -12Z M5 -18 A5 6 0 1 1 -5 -18 A5 6 0 1 1 5 -18Z M18 -12 A5 6 0 1 1 8 -12 A5 6 0 1 1 18 -12Z M0 1 C-5 1 -6 7 -10 9 C-15 14 -10 21 -4 19 Q0 17 4 19 C10 21 15 14 10 9 C6 7 5 1 0 1Z';

// Broad toe cushions with a very shallow center valley: more feline than a
// circle, while keeping matching tangents and avoiding pointed finger tips.
const plushCurves=[
  [28,-10,26,-13,22,-16],[18,-19,17.5,-28,11,-28],
  [4.5,-28,4,-26.8,0,-26.8],[-4,-26.8,-4.5,-28,-11,-28],
  [-17.5,-28,-18,-19,-22,-16],[-26,-13,-28,-10,-28,0],
  [-28,10,-27,15,-20,21],[-13,27,-10,28,0,28],
  [10,28,13,27,20,21],[27,15,28,10,28,0],
] as const;
export function plushPawContour(out:{fill:string;outline:string;highlight:string},p:PawAppearance,hx:number,hy:number,angle:number){
  const r=angle*Math.PI/180,c=Math.cos(r),s=Math.sin(r);
  const point=(x:number,y:number)=>{x*=p.radiusX/28;y*=p.radiusY/28;return `${(hx+x*c-y*s).toFixed(3)} ${(hy+x*s+y*c).toFixed(3)}`;};
  out.fill=`M${point(28,0)}${plushCurves.map(v=>` C${point(v[0],v[1])} ${point(v[2],v[3])} ${point(v[4],v[5])}`).join('')}Z`;
  out.outline=out.fill;
  out.highlight=`M${point(-23,-5)} C${point(-25,3)} ${point(-20,15)} ${point(-13,18)}`;
  return out;
}
/** Four oval toe beans in an arch above one generous, softly notched palm pad. */
export const plushPawPadArtwork='M-15 -7 C-17 -16 -26 -13 -25 -6 C-24 1 -14 1 -15 -7Z M-3 -19 C-3 -29 -15 -29 -15 -19 C-15 -9 -3 -9 -3 -19Z M3 -19 C3 -29 15 -29 15 -19 C15 -9 3 -9 3 -19Z M15 -7 C17 -16 26 -13 25 -6 C24 1 14 1 15 -7Z M0 -2 C-9 -2 -18 7 -18 14 C-18 25 -7 19 0 19 C7 19 18 25 18 14 C18 7 9 -2 0 -2Z';
export const plushPawBackArtwork='M-19 -9 Q-17 -7 -17 -5.5 M0 -21 Q0 -19 0 -17.5 M19 -9 Q17 -7 17 -5.5';

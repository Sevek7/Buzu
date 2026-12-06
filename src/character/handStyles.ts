import type {CharacterState} from './characterTypes';
import {resolveArm,type ResolvedArm} from './limbPose';
import {softArmContour,type ArmContour} from './limbGeometry';
import {plushPawContour,type PawAppearance} from './pawGeometry';
import {gloveContour} from './gloveGeometry';

export const handStyleNames=['short-arms','paws-only','toon-gloves'] as const;
export type HandStyle=typeof handStyleNames[number];
export const handStyles=[
  {id:'short-arms',label:'١ · أذرع قصيرة',description:'كفوف قطة متصلة بالجسم'},
  {id:'paws-only',label:'٢ · كفوف قطة فقط',description:'بدون أذرع تمامًا'},
  {id:'toon-gloves',label:'٣ · قفازات كرتونية',description:'قفازات بيضاء بدون أذرع'},
] as const;
export const parseHandStyle=(value:string|null):HandStyle=>(handStyleNames as readonly string[]).includes(value??'')?value as HandStyle:'paws-only';
export const shortArmLimit=58;

export function resolveStyleArm(out:ResolvedArm,s:CharacterState,side:'Left'|'Right',style:HandStyle):ResolvedArm{
  resolveArm(out,s,side);
  if(style==='short-arms'){
    // Upper outer torso attachments, rather than a long vertical link from below the paws.
    out.shoulderX=350+((side==='Left'?312:388)-350)*s.bodyScaleX;
    out.shoulderY=600+(476-600)*s.bodyScaleY;
    const dx=out.handX-out.shoulderX,dy=out.handY-out.shoulderY,d=Math.hypot(dx,dy),ratio=Math.min(1,shortArmLimit/Math.max(.001,d));
    out.handX=out.shoulderX+dx*ratio;out.handY=out.shoulderY+dy*ratio;
    out.bend=Math.max(-1,Math.min(1,out.bend+(side==='Left'?.7:-.7)));
  }else{
    // These versions have no shoulder or arm surface; only the moving hand is drawn.
    if(style==='toon-gloves'){
      const clap=s[side==='Left'?'pawClapLeft':'pawClapRight'];
      out.handX+=(side==='Left'?1:-1)*6.2*(Number.isFinite(clap)?Math.max(0,Math.min(1,clap)):0);
    }
    out.shoulderX=out.handX;out.shoulderY=out.handY;
  }
  out.handAngle=Math.max(-70,Math.min(70,out.handAngle));
  return out;
}

export function handContour(out:ArmContour,pose:ResolvedArm,paw:PawAppearance,s:CharacterState,side:'Left'|'Right',style:HandStyle):ArmContour{
  if(style==='toon-gloves')return gloveContour(out,pose,s,side);
  if(style==='short-arms')return softArmContour(out,pose.shoulderX,pose.shoulderY,pose.handX,pose.handY,pose.handAngle,pose.bend,paw,14);
  return plushPawContour(out,paw,pose.handX,pose.handY,pose.handAngle);
}

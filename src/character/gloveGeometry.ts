import type {CharacterState} from './characterTypes';
import type {ResolvedArm} from './limbPose';
import type {ArmContour} from './limbGeometry';

// Three rounded fingers and an outside thumb, with identical topology in every pose.
function drawing(spread:number,index:number,middle:number,outer:number,thumb:number):number[]{
  return [-16,17,
    -24,13,-27,5,-28,-2,
    -thumb-5,-7,-thumb-6,-16,-thumb,-18,
    -thumb+5,-20,-23,-16,-20,-11,
    -22-spread,-19,-24-spread,index+2,-18-spread,index,
    -11-spread,index-2,-10,-23,-9,-17,
    -8,-27,-8,middle+1,-4,middle,
    3,middle-1,3,-26,4,-19,
    4,-27,6+spread,outer-2,12+spread,outer,
    19+spread,outer+2,17,-19,17,-13,
    27,-4,25,9,16,17,
    7,24,-8,25,-16,17];
}
const neutral=drawing(0,-23,-29,-25,30),open=drawing(3,-30,-36,-31,34),point=drawing(0,-43,-19,-18,26);
const squash=(data:number[],x:number,y:number)=>data.map((n,i)=>n*(i%2?y:x));
const profiles=[neutral,open,squash(neutral,.91,1.02),squash(open,1.03,.94),point];
const poseChannels=['Open','Clap','Peek','Reach'] as const;

/** Morph the glove artwork through the same already-blended action channels as the paws. */
export function gloveContour(out:ArmContour,pose:ResolvedArm,s:CharacterState,side:'Left'|'Right'):ArmContour{
  const weights=[0,0,0,0,0];let sum=0;
  for(let i=0;i<4;i++){const v=s[`paw${poseChannels[i]}${side}`];weights[i+1]=Number.isFinite(v)?Math.max(0,Math.min(1,v)):0;sum+=weights[i+1];}
  weights[0]=1-Math.min(1,sum);if(sum>1)for(let i=1;i<5;i++)weights[i]/=sum;
  const angle=pose.handAngle*Math.PI/180,c=Math.cos(angle),sin=Math.sin(angle),mirror=side==='Left'?1:-1;
  const pointAt=(i:number)=>{
    let x=0,y=0;for(let p=0;p<5;p++){x+=profiles[p][i]*weights[p];y+=profiles[p][i+1]*weights[p];}
    x*=mirror;
    return `${(pose.handX+x*c-y*sin).toFixed(3)} ${(pose.handY+x*sin+y*c).toFixed(3)}`;
  };
  let path=`M${pointAt(0)}`;for(let i=2;i<neutral.length;i+=6)path+=` C${pointAt(i)} ${pointAt(i+2)} ${pointAt(i+4)}`;
  out.fill=out.outline=path+'Z';out.highlight='';return out;
}
export const gloveCuffArtwork='M-16 16 Q0 23 16 16 L14 22 Q0 29 -14 22Z';
export const gloveCreasesArtwork='M-8 -3 Q-10 1 -8 5 M0 -5 Q-2 0 0 5 M8 -3 Q6 1 8 5';

import {flameArmJoints,flameArmFromJoints,blendFlameArmJoints,flameArmPoses,type FlameArmPose} from './flameArms';
import {flamePerformances} from './flamePerformances';
import {clamp} from './flameDesign';

const ease=(value:number)=>{const t=clamp(value,0,1);return t*t*t*(t*(t*6-15)+10);};
const gather=()=>flameArmJoints(flamePerformances.kiss.arms[0]);
const send=()=>flameArmJoints({x:248,y:-30,elbowX:110,elbowY:100,wrist:18,bendSide:1});
/** A single held/contact, release and recovery gesture, sampled on the shared
 * kiss epoch. Offsetting the blended base retains continuity on interruption. */
export function flameKissArm(base:FlameArmPose,age:number,weight:number,reduced=false){
  const outward=reduced?.75:ease((age-1.45)/.9),lower=reduced?0:ease((age-2.95)/1.25);
  const origin=gather(),target=blendFlameArmJoints(blendFlameArmJoints(origin,send(),outward),flameArmJoints(flameArmPoses.neutral[0]),lower);
  const delta=blendFlameArmJoints(origin,target,1),current=flameArmJoints(base),w=clamp(weight,0,1);
  const pose=flameArmFromJoints({shoulder:current.shoulder+(delta.shoulder-origin.shoulder)*w,elbow:current.elbow+(delta.elbow-origin.elbow)*w,wrist:current.wrist+(delta.wrist-origin.wrist)*w});
  return {pose,open:.12+(.88*outward)*(1-lower)};
}

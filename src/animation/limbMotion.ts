import type { ArmPose,FootPose,LimbSide,CharacterState } from '../character/characterTypes';
import { config } from '../character/BuzuConfig';
import { finiteLimb } from '../character/limbPose';
import { spring,advanceSpring } from './spring';
const sides=['Left','Right'] as const;
export class LimbMotion {
  private arms:{left:ArmPose|null;right:ArmPose|null}={left:null,right:null};
  private feet:{left:FootPose|null;right:FootPose|null}={left:null,right:null};
  private follow={Left:spring(),Right:spring()};
  setArm(side:LimbSide,pose:Partial<ArmPose>):void {
    if(side!=='left'&&side!=='right')return;
    const p=this.arms[side]??{shoulderRotation:0,bend:0,reach:0,handRotation:0},c=config.limbs;
    if(pose.shoulderRotation!==undefined)p.shoulderRotation=finiteLimb(pose.shoulderRotation,-c.shoulderLimit,c.shoulderLimit);
    if(pose.bend!==undefined)p.bend=finiteLimb(pose.bend,-1,1);
    if(pose.reach!==undefined)p.reach=finiteLimb(pose.reach,0,1);
    if(pose.handRotation!==undefined)p.handRotation=finiteLimb(pose.handRotation,-c.handLimit,c.handLimit);
    this.arms[side]=p;
  }
  setFoot(side:LimbSide,pose:Partial<FootPose>):void {
    if(side!=='left'&&side!=='right')return;
    const p=this.feet[side]??{lift:0,tilt:0,offset:0,squash:0},c=config.limbs;
    if(pose.lift!==undefined)p.lift=finiteLimb(pose.lift,0,1);
    if(pose.tilt!==undefined)p.tilt=finiteLimb(pose.tilt,-c.footTilt,c.footTilt);
    if(pose.offset!==undefined)p.offset=finiteLimb(pose.offset,-c.footOffset,c.footOffset);
    if(pose.squash!==undefined)p.squash=finiteLimb(pose.squash,0,1);
    this.feet[side]=p;
  }
  release():void {this.arms.left=this.arms.right=null;this.feet.left=this.feet.right=null;}
  reset():void {this.release();for(const side of sides){this.follow[side].value=0;this.follow[side].velocity=0;}}
  apply(s:CharacterState,dt:number,bodyVisible=true):void {
    if(!bodyVisible){
      // Manual limb balance also tilts the visible head; retain just that term.
      if(!s.reducedMotion){const reach=(this.arms.right?.reach??0)-(this.arms.left?.reach??0),weight=(this.feet.left?.lift??0)-(this.feet.right?.lift??0);s.headAngle-=reach*.35+weight*.5;}
      return;
    }
    for(const side of sides){
      const key=side==='Left'?'left':'right',arm=this.arms[key],foot=this.feet[key];
      if(arm){s[`arm${side}X`]=s[`arm${side}Y`]=s[`arm${side}Angle`]=0;s[`armOverride${side}`]=1;s[`armShoulder${side}`]=arm.shoulderRotation;s[`armBend${side}`]=arm.bend;s[`armReach${side}`]=arm.reach;s[`armHand${side}`]=arm.handRotation;s[`pawOpen${side}`]=s[`pawClap${side}`]=s[`pawPeek${side}`]=0;s[`pawReach${side}`]=arm.reach;}
      const target=s[`armShoulder${side}`]+s[`arm${side}Angle`]*.25;
      const follow=advanceSpring(this.follow[side],target,dt,config.limbs.handStiffness,config.limbs.handDamping);
      if(!s.reducedMotion)s[`armHand${side}`]+=(follow-target)*.12;
      if(foot){s[`foot${side}Y`]=-foot.lift*config.limbs.footLift;s[`foot${side}X`]=foot.offset;s[`foot${side}Angle`]=foot.tilt;s[`foot${side}ScaleY`]=1-foot.squash*.12;}
    }
    if(!s.reducedMotion){
      const reach=(this.arms.right?.reach??0)-(this.arms.left?.reach??0),weight=(this.feet.left?.lift??0)-(this.feet.right?.lift??0);
      s.bodyX+=reach*1.6+weight*3;s.bodyAngle+=reach*.7+weight*1.2;s.headAngle-=reach*.35+weight*.5;
    }
  }
  status(s:CharacterState){return{armRotationLeft:this.arms.left?.shoulderRotation??s.armShoulderLeft,armRotationRight:this.arms.right?.shoulderRotation??s.armShoulderRight,armReachLeft:this.arms.left?.reach??s.armReachLeft,armReachRight:this.arms.right?.reach??s.armReachRight,footLiftLeft:this.feet.left?.lift??Math.max(0,-s.footLeftY)/config.limbs.footLift,footLiftRight:this.feet.right?.lift??Math.max(0,-s.footRightY)/config.limbs.footLift};}
}

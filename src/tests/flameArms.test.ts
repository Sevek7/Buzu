import {describe,it,expect} from 'vitest';
import {flameArmPoses,flameArmLengths,flameArmJoints,flameArmFromJoints,blendFlameArmJoints,flameArmTransitionDuration,flameArmGeometry,clampFlameArmJoints} from '../flame/flameArms';

const shoulder={x:-12,y:4};
function checkLengths(p:{x:number;y:number;elbowX:number;elbowY:number}){
  expect(Math.hypot(p.elbowX-shoulder.x,p.elbowY-shoulder.y)).toBeCloseTo(flameArmLengths.upper,6);
  expect(Math.hypot(p.x-p.elbowX,p.y-p.elbowY)).toBeCloseTo(flameArmLengths.forearm,6);
}
describe('flame two-link shoulder, elbow and wrist',()=>{
  it('keeps authored reachable hand positions while solving two fixed-length bones',()=>{
    for(const arms of Object.values(flameArmPoses))for(const pose of arms){
      const solved=flameArmFromJoints(flameArmJoints(pose));checkLengths(solved);expect(solved.x).toBeCloseTo(pose.x,6);expect(solved.y).toBeCloseTo(pose.y,6);
      const drawing=flameArmGeometry(pose);expect(drawing.hand.x).toBeCloseTo(solved.x,6);expect(drawing.hand.y).toBeCloseTo(solved.y,6);expect(drawing.outline).not.toMatch(/NaN|Infinity/);
    }
  });
  it('preserves both bone lengths through joint motion, and wrist rotation never moves the hand anchor',()=>{
    for(const rotation of [-160,-90,0,90,160])for(const bend of [-165,-90,0,90,165]){
      const joints={shoulder:rotation,elbow:bend,wrist:0},pose=flameArmFromJoints(joints);checkLengths(pose);
      const wrist=flameArmFromJoints({...joints,wrist:90});expect(wrist.x).toBe(pose.x);expect(wrist.y).toBe(pose.y);
      expect(flameArmGeometry(pose).outline).not.toMatch(/NaN|Infinity/);
    }
  });
  it('interpolates all expression pairs through joint space without a disappearing or stretching forearm',()=>{
    const poses=Object.values(flameArmPoses).map(p=>p[1]);
    for(const from of poses)for(const to of poses){
      const a=flameArmJoints(from),b=flameArmJoints(to),frames=Math.ceil(flameArmTransitionDuration(a,b,1)*60);let previous=flameArmFromJoints(a);
      for(let i=1;i<=frames;i++){
        const t=i/frames,ease=t*t*t*(t*(t*6-15)+10),next=flameArmFromJoints(blendFlameArmJoints(a,b,ease));checkLengths(next);
        expect(Math.hypot(next.x-previous.x,next.y-previous.y)).toBeLessThan(32);previous=next;
      }
    }
  });
  it('bounds unreachable or degenerate targets and invalid manual values',()=>{
    for(const target of [{x:1000,y:1000},{x:-12,y:4}]){
      const drawing=flameArmGeometry({...flameArmPoses.neutral[0],...target});
      expect(drawing.outline).not.toMatch(/NaN|Infinity/);expect(Math.hypot(drawing.hand.x-shoulder.x,drawing.hand.y-shoulder.y)).toBeLessThanOrEqual(270);
      checkLengths({x:drawing.hand.x,y:drawing.hand.y,elbowX:drawing.elbow.x,elbowY:drawing.elbow.y});
    }
    expect(clampFlameArmJoints({shoulder:999,elbow:-999,wrist:NaN})).toEqual({shoulder:160,elbow:-165,wrist:0});
  });
});

import {describe,it,expect} from 'vitest';
import {flameKissArm} from '../flame/flameKissArm';
import {flamePerformances} from '../flame/flamePerformances';
import {flameArmLengths,flameArmPoses} from '../flame/flameArms';
const base=flamePerformances.kiss.arms[0];
describe('flying kiss contact, release and recovery',()=>{
 it('holds by the lips, extends an open paw, then lowers to rest',()=>{
  const contact=flameKissArm(base,1.2,1),release=flameKissArm(base,2.6,1),rest=flameKissArm(base,4.3,1);
  expect(contact.pose.x).toBeCloseTo(145);expect(contact.pose.y).toBeCloseTo(-65);
  expect(release.pose.x).toBeCloseTo(248);expect(release.pose.y).toBeCloseTo(-30);expect(release.open).toBe(1);
  expect(contact.open).toBeLessThan(.2);expect(rest.open).toBeLessThan(.2);
  expect(rest.pose.x).toBeCloseTo(flameArmPoses.neutral[0].x);expect(rest.pose.y).toBeCloseTo(flameArmPoses.neutral[0].y);
 });
 it('retains fixed bone lengths and continuous wrist motion at every phase boundary',()=>{
  let previous=flameKissArm(base,0,1).pose;
  for(let frame=1;frame<=300;frame++){
   const next=flameKissArm(base,frame/60,1).pose;
   expect(Math.hypot(next.elbowX+12,next.elbowY-4)).toBeCloseTo(flameArmLengths.upper,5);
   expect(Math.hypot(next.x-next.elbowX,next.y-next.elbowY)).toBeCloseTo(flameArmLengths.forearm,5);
   expect(Math.hypot(next.x-previous.x,next.y-previous.y)).toBeLessThan(16);
   expect(Math.abs(next.wrist-previous.wrist)).toBeLessThan(2);previous=next;
  }
 });
 it('preserves the base pose at zero weight and stays static with reduced motion',()=>{
  for(const age of [0,1.5,2.5,4.5]){
   const p=flameKissArm(flameArmPoses.neutral[0],age,0).pose;expect(p.x).toBeCloseTo(-94);expect(p.y).toBeCloseTo(250);
  }
  expect(flameKissArm(base,0,1,true)).toEqual(flameKissArm(base,10,1,true));
 });
});

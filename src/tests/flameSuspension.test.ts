import {describe,it,expect} from 'vitest';
import {FlameSuspension} from '../flame/FlameSuspension';
import {makeRestState} from '../character/BuzuConfig';

const simulate=(hz:number)=>{
 const motion=new FlameSuspension(),state=makeRestState();motion.sample(state,0,true);
 let visible=state;for(let i=1;i<=hz;i++)visible=motion.sample(state,i/hz,true);
 return{motion,state,visible};
};
describe('Flame suspended body drawing',()=>{
 it('keeps acting while the pointer is still, with distinct feet and a neck-anchored body sway',()=>{
  const {motion,state,visible}=simulate(60),before={...state};
  const later=motion.sample(state,1.05,true);
  expect(visible.bodyAngle).not.toBeCloseTo(later.bodyAngle,3);
  expect(visible.footLeftY).not.toBeCloseTo(visible.footRightY,1);
  expect(visible.armLeftAngle).not.toBeCloseTo(visible.armRightAngle,1);
  const rad=visible.bodyAngle*Math.PI/180;
  expect(visible.bodyX*2+335*Math.sin(rad)).toBeCloseTo(0,5);
  expect(visible.bodyY*2-335*(Math.cos(rad)-1)).toBeCloseTo(0,5);
  expect(state).toEqual(before);expect(visible.bodyScaleX).toBe(1);expect(visible.bodyScaleY).toBe(1);
 });
 it.each([30,120])('matches 60 Hz motion at %i Hz',hz=>{
  const base=simulate(60).visible,sample=simulate(hz).visible;
  // Below a tenth of a drawing unit/degree, well below a preview pixel.
  for(const key of ['bodyAngle','bodyX','footLeftY','armLeftAngle'] as const)expect(Math.abs(sample[key]-base[key])).toBeLessThan(.1);
 });
 it('responds to lateral movement without an unbounded swing or changing the pointer position',()=>{
  const motion=new FlameSuspension(),state=makeRestState();motion.sample(state,0,true);
  for(let i=1;i<180;i++){
   state.rootX=80*Math.sin(i/15);const s=motion.sample(state,i/60,true);
   expect(Math.abs(s.bodyAngle)).toBeLessThan(10);expect(s.rootX).toBe(state.rootX);expect(s.rootY).toBe(state.rootY);
  }
 });
 it('settles smoothly after release, then leaves no drawing offsets',()=>{
  const {motion,state,visible}=simulate(60),released=motion.sample(state,1+1/60,false);
  expect(Math.abs(released.footLeftY-visible.footLeftY)).toBeLessThan(5);
  let settled=released;for(let i=2;i<=240;i++)settled=motion.sample(state,1+i/60,false);
  expect(settled).toBe(state);
 });
 it('freezes on the shared paused clock, resets on manual override, and respects reduced motion',()=>{
  const {motion,state,visible}=simulate(60);expect(motion.sample(state,1,true)).toEqual(visible);
  state.reducedMotion=true;expect(motion.sample(state,1.1,true)).toBe(state);
  state.reducedMotion=false;motion.reset();expect(motion.sample(state,1.2,false)).toBe(state);
  expect(motion.sample(state,0,false)).toBe(state);expect(motion.sample(state,NaN,true)).toBe(state);
 });
});

import { describe, expect, it } from 'vitest';
import { AnimationController } from '../animation/AnimationController';
import { applyBodyMotion } from '../animation/bodyAnimations';
import { behaviors } from '../animation/AnimationStateMachine';
import { makeRestState } from '../character/BuzuConfig';
import { bodyBehaviorNames, type CharacterState } from '../character/characterTypes';

const run = (c: AnimationController, seconds: number, hz = 60) => { for (let i=0;i<seconds*hz;i++) c.step(1/hz); };
const bodyChannels = ['bodyX','bodyY','bodyAngle','armLeftX','armLeftY','armLeftAngle','armRightX','armRightY','armRightAngle','footLeftX','footLeftY','footLeftAngle','footRightX','footRightY','footRightAngle'] as const;

describe('body and walking behavior', () => {
  it('alternates lifted feet with opposite paw swings and a grounded stance foot', () => {
    const a = makeRestState(), b = makeRestState();
    applyBodyMotion(a,'walk',.25,false); applyBodyMotion(b,'walk',.25+1/14,false);
    expect(a.footLeftY).toBeCloseTo(0,5); expect(a.footRightY).toBeLessThan(-17);
    expect(b.footRightY).toBeCloseTo(0,5); expect(b.footLeftY).toBeLessThan(-17);
    expect(a.armLeftAngle).toBeGreaterThan(20); expect(a.armRightAngle).toBeLessThan(-20);
    expect(b.armLeftAngle).toBeLessThan(-20); expect(b.armRightAngle).toBeGreaterThan(20);
    for(let i=0;i<=400;i++) {
      const s = makeRestState(); applyBodyMotion(s,'walk',i/400,false);
      expect(Math.max(s.footLeftY,s.footRightY)).toBeCloseTo(0,5);
      expect(s.rootX).toBeGreaterThanOrEqual(-72.001); expect(s.rootX).toBeLessThanOrEqual(0);
    }
  });
  it('walks out, turns without a position jump, and returns home', () => {
    const positions = [0,.25,.5,.75,1].map(p => { const s=makeRestState(); applyBodyMotion(s,'walk',p,false); return s.rootX; });
    expect(positions).toEqual([0,-36,-72,-36.00000000000001,0].map(n => expect.closeTo(n,5)));
    const before=makeRestState(),after=makeRestState();
    applyBodyMotion(before,'walk',.499,false); applyBodyMotion(after,'walk',.501,false);
    expect(Math.abs(before.rootX-after.rootX)).toBeLessThan(.01);
  });
  it('walking preserves live gaze tracking while torso and limbs move', () => {
    const c=new AnimationController(()=>{}); c.play('walk'); c.lookAt(1,-.5); run(c,2);
    expect(c.state.rootX).toBeLessThan(-20); expect(c.state.gazeX).toBeGreaterThan(.99);
    expect(c.state.gazeY).toBeLessThan(-.49); expect(c.state.headAngle).toBeGreaterThan(1.5);
    expect(Math.abs(c.state.armLeftAngle)).toBeGreaterThan(1);
  });
  it.each(bodyBehaviorNames)('%s recovers all limb and posture channels', name => {
    const c=new AnimationController(()=>{}); c.play(name); run(c,behaviors[name].duration+2);
    expect(c.state.animation).toBe('idle'); expect(c.state.rootX).toBeCloseTo(0,4);
    for(const key of bodyChannels) expect(c.state[key]).toBeCloseTo(0,4);
    expect(c.state.footLeftScaleY).toBeCloseTo(1,4); expect(c.state.footRightScaleY).toBeCloseTo(1,4);
  });
  it.each(bodyBehaviorNames)('%s respects reduced motion while keeping its expression', name => {
    const s=makeRestState(); applyBodyMotion(s,name,.4,true);
    for(const key of bodyChannels) expect(s[key]).toBe(0);
    expect(s.rootX).toBe(0); expect(s.footLeftScaleY).toBe(1); expect(s.mouthOpen).toBeGreaterThan(.06);
  });
  it('a higher-priority reaction smoothly interrupts walking and settles both feet', () => {
    const c=new AnimationController(()=>{}); c.play('walk'); run(c,2);
    const prior={...c.state}; expect(c.play('surprisedPop')).toBe(true); c.step(1/60);
    expect(Math.abs(c.state.rootX-prior.rootX)).toBeLessThan(12);
    expect(Math.abs(c.state.footLeftY-prior.footLeftY)).toBeLessThan(8);
    run(c,3); expect(c.state.animation).toBe('idle'); expect(c.state.footRightY).toBeCloseTo(0,4);
  });
  it('stopping holds position, repeated walks stay in the lane, and Reset recenters', () => {
    const c=new AnimationController(()=>{}); c.play('walk'); run(c,2);
    const stoppedAt=c.state.rootX; c.idlePose(); run(c,2);
    expect(c.state.rootX).toBeCloseTo(stoppedAt,5); expect(c.state.footLeftY).toBeCloseTo(0,4);
    c.play('walk');
    for(let i=0;i<700;i++) { c.step(1/60); expect(c.state.rootX).toBeGreaterThan(-72.01); }
    expect(c.state.rootX).toBeCloseTo(stoppedAt,4);
    c.reset(); expect(c.state.rootX).toBe(0);
  });
  it('grabbing a walking character cancels locomotion without a root jump', () => {
    const c=new AnimationController(()=>{}); c.play('walk'); run(c,2);
    const x=c.state.rootX; c.beginDrag(); expect(c.machine.current).toBe('idle');
    c.step(1/60); expect(c.state.rootX).toBeCloseTo(x,5); expect(c.play('dance')).toBe(false);
    c.dragTo(x+25,-15); run(c,.5); expect(c.state.rootX).toBeGreaterThan(x+20);
    c.endDrag(); run(c,3); expect(c.state.rootX).toBeCloseTo(0,3);
  });
  it('pause freezes the gait and Reset removes every raised-limb pose', () => {
    const c=new AnimationController(()=>{}); c.play('walk'); run(c,1.5); c.pause();
    const held:CharacterState={...c.state}; run(c,2); expect(c.state).toEqual(held);
    c.reset(); expect(c.state).toEqual(makeRestState());
  });
});

import {describe,expect,it} from 'vitest';
import {AnimationController} from '../animation/AnimationController';
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<seconds*hz;i++)c.step(1/hz);};
describe('wing flutter while held or dragged',()=>{
  it('eases into visible mirrored flapping even when the held character is stationary',()=>{
    const c=new AnimationController(()=>{});c.beginDrag();c.step(1/60);expect(Math.abs(c.state.wingLeft)).toBeLessThan(1);
    let min=Infinity,max=-Infinity,previous=c.state.wingLeft;
    for(let i=0;i<120;i++){
      c.step(1/60);const angle=c.state.wingLeft;min=Math.min(min,angle);max=Math.max(max,angle);
      expect(Math.abs(angle)).toBeLessThan(26);expect(c.state.wingRight).toBeCloseTo(-angle,6);
      expect(Math.abs(angle-previous)).toBeLessThan(6);previous=angle;
    }
    expect(max-min).toBeGreaterThan(20);expect(c.state.rootX).toBe(0);
  });
  it('keeps the displayed wing pose on release and fades the last flaps back to idle',()=>{
    const c=new AnimationController(()=>{});c.beginDrag();c.dragTo(70,-60);run(c,.7);
    const held=c.state.wingLeft;c.endDrag();expect(c.state.wingLeft).toBe(held);c.step(1/60);
    expect(Math.abs(c.state.wingLeft-held)).toBeLessThan(6);run(c,2);
    expect(c.state.wingLeft).toBeCloseTo(0,4);expect(c.state.wingRight).toBeCloseTo(0,4);expect(c.state.rootX).toBeCloseTo(0,2);
  });
  it('freezes with pause, resumes through the same clock, and clears on reset',()=>{
    const c=new AnimationController(()=>{});c.beginDrag();run(c,.45);c.pause();const frozen={...c.state};run(c,.5);expect(c.state).toEqual(frozen);
    c.resume();run(c,.15);expect(c.state.wingLeft).not.toBe(frozen.wingLeft);c.reset();run(c,.5);
    expect(c.isDragging).toBe(false);expect(c.state.wingLeft).toBe(0);expect(c.state.wingRight).toBe(0);
  });
  it('suppresses flutter with reduced motion, including when enabled mid-drag',()=>{
    const c=new AnimationController(()=>{});c.setReducedMotion(true);c.beginDrag();c.dragTo(40,-30);run(c,1);
    expect(c.state.wingLeft).toBe(0);expect(c.state.wingRight).toBe(0);
    c.setReducedMotion(false);run(c,.8);expect(Math.abs(c.state.wingLeft)).toBeGreaterThan(1);
    c.setReducedMotion(true);run(c,1);expect(c.state.wingLeft).toBeCloseTo(0,5);expect(c.state.wingRight).toBeCloseTo(0,5);
  });
  it('keeps the flap phase and amplitude consistent at 30 and 120 fps',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.beginDrag();b.beginDrag();run(a,2,30);run(b,2,120);
    expect(Math.abs(a.state.wingLeft-b.state.wingLeft)).toBeLessThan(.8);
  });
});

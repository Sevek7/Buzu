import { describe, expect, it, vi, afterEach } from 'vitest';
import { AnimationController } from '../animation/AnimationController';
import { makeRestState } from '../character/BuzuConfig';
import { behaviorNames } from '../character/characterTypes';
import { behaviors } from '../animation/AnimationStateMachine';
import { applySpecial } from '../animation/specialAnimations';
import { IdleAnimations } from '../animation/idleAnimations';
import { advanceSpring, spring } from '../animation/spring';
import { envelope, easeInOutSine } from '../animation/easing';
const run = (c: AnimationController, seconds: number, hz = 60) => { for (let i = 0; i < seconds * hz; i++) c.step(1 / hz); };
afterEach(() => vi.unstubAllGlobals());
describe('motion math', () => {
  it('can disable idle breathing while retaining the blink and other idle channels',()=>{
    const idle=new IdleAnimations(()=>.5),s=makeRestState();
    idle.apply(s,2.4,false,0);idle.apply(s,2.505,false,0);
    expect(s.eyeOpen).toBeCloseTo(0,6);expect(s.breath).toBeCloseTo(0,6);expect(s.headY).toBeCloseTo(0,6);expect(s.bodyScaleY).toBe(1);expect(s.bodyScaleX).toBe(1);expect(s.tailTip).not.toBe(0);
  });
  it('eases the standing-body toggle without stopping the clock, tracking or walking',()=>{
    const c=new AnimationController(()=>{});run(c,1);
    const before=c.state.bodyScaleY,phase=c.elapsedSeconds;c.setIdleBodyMotion(false);
    expect(c.state.bodyScaleY).toBe(before);c.step(1/60);expect(Math.abs(c.state.bodyScaleY-before)).toBeLessThan(.002);
    run(c,4);expect(c.state.bodyScaleY).toBeCloseTo(1,6);expect(c.state.bodyScaleX).toBeCloseTo(1,6);expect(c.state.headY).toBeCloseTo(0,5);expect(c.elapsedSeconds).toBeGreaterThan(phase+3.9);
    c.lookAt(.8,-.5);run(c,2);expect(c.state.gazeX).toBeCloseTo(.8,3);
    c.play('walk');run(c,.6);expect(c.machine.current).toBe('walk');expect(Math.abs(c.state.footLeftX)+Math.abs(c.state.footRightX)).toBeGreaterThan(1);
    c.idlePose();run(c,3);c.setIdleBodyMotion(true);const samples:number[]=[];
    for(let i=0;i<240;i++){c.step(1/60);samples.push(c.state.bodyScaleY);}
    expect(Math.max(...samples)-Math.min(...samples)).toBeGreaterThan(.015);
  });
  it('retains the standing-body preference through pause and reset',()=>{
    const c=new AnimationController(()=>{});run(c,1);c.pause();const before={...c.state},phase=c.elapsedSeconds;
    c.setIdleBodyMotion(false);run(c,2);expect(c.state).toEqual(before);expect(c.elapsedSeconds).toBe(phase);
    c.resume();run(c,4);c.reset();run(c,1);expect(c.state.bodyScaleY).toBe(1);expect(c.state.breath).toBe(0);
    c.setReducedMotion(true);c.setIdleBodyMotion(true);run(c,1);expect(c.state.bodyScaleY).toBe(1);
  });
  it('adds a music nod only to ordinary idle motion', () => {
    const idle = new AnimationController(() => {});
    const listening = new AnimationController(() => {});
    const controllers = [idle, listening];
    for (const controller of controllers) controller.setIdleBodyMotion(false);
    let faceIsIdle = true;
    listening.setMusicPose(() => faceIsIdle);
    for (const controller of controllers) run(controller, .5);
    expect(listening.state.headY).toBeGreaterThan(idle.state.headY + 1);
    faceIsIdle = false;
    for (const controller of controllers) run(controller, .9);
    expect(listening.state.headY).toBeCloseTo(idle.state.headY, 4);
    faceIsIdle = true;
    for (const controller of controllers) { controller.play('happyBounce'); run(controller, .65); }
    expect(listening.state.headAngle).toBeCloseTo(idle.state.headAngle, 2);
    for (const controller of controllers) { controller.idlePose(); controller.setReducedMotion(true); run(controller, 1); }
    expect(listening.state.headY).toBeCloseTo(idle.state.headY, 4);
    listening.setReducedMotion(false);
    listening.setMusicPose(null);
    run(listening, 1);
    expect(listening.state.headY).toBeCloseTo(0, 4);
  });
  it('has continuous zero-ended easing envelopes', () => {
    expect(envelope(0)).toBe(0); expect(envelope(1)).toBe(0); expect(envelope(.4)).toBe(1);
    expect(easeInOutSine(0)).toBe(0); expect(easeInOutSine(1)).toBe(1);
  });
  it('spring converges across frame rates and large timesteps', () => {
    const a = spring(), b = spring();
    for (let i=0;i<60;i++) advanceSpring(a, 1, 1/60);
    for (let i=0;i<120;i++) advanceSpring(b, 1, 1/120);
    expect(a.value).toBeCloseTo(b.value, 6); expect(a.value).toBeCloseTo(1, 3);
    advanceSpring(a, 0, 1); expect(Number.isFinite(a.value)).toBe(true);
  });
  it('blinks fully and reopens without changing gaze or body scale', () => {
    const idle = new IdleAnimations(() => .5);
    const s = makeRestState(); idle.apply(s, 2.4, true); idle.apply(s, 2.505, true);
    expect(s.eyeOpen).toBeCloseTo(0, 6); expect(s.bodyScaleY).toBe(1);
    idle.apply(s, 2.689, true); expect(s.eyeOpen).toBeGreaterThan(.99);
  });
  it('occasionally double blinks then waits', () => {
    const idle = new IdleAnimations(() => 0); const s = makeRestState();
    idle.apply(s,2.4,true); idle.apply(s,2.78,true); idle.apply(s,2.885,true);
    expect(s.eyeOpen).toBeCloseTo(0,5);
    s.eyeOpen = 1; idle.apply(s,3.3,true); expect(s.eyeOpen).toBe(1);
  });
  it.each(behaviorNames)('%s has neutral endpoints and finite bounded poses', name => {
    const rest = makeRestState();
    for (let n=0;n<=100;n++) {
      const s = makeRestState(); applySpecial(s, name, n/100, false);
      for (const v of Object.values(s)) if (typeof v === 'number') expect(Number.isFinite(v)).toBe(true);
      expect(s.bodyScaleY).toBeGreaterThan(.8); expect(s.rootY).toBeGreaterThan(-60);
      if (n===0 || n===100) for (const k of Object.keys(rest) as (keyof typeof rest)[]) {
        if (typeof rest[k] === 'number') expect(s[k]).toBeCloseTo(rest[k] as number, 5);
      }
    }
  });
});
describe('controller blending and lifecycle', () => {
  it.each(behaviorNames)('%s recovers to an idle pose', name => {
    const c = new AnimationController(() => {}); c.setReducedMotion(true); c.play(name); run(c, behaviors[name].duration + 2);
    expect(c.state.animation).toBe('idle'); expect(c.state.headAngle).toBeCloseTo(0, 3);
    expect(c.state.rootY).toBeCloseTo(0, 3); expect(c.state.mouthOpen).toBeCloseTo(.06, 3);
  });
  it('clamps gaze, ignores invalid inputs and converges smoothly', () => {
    const c = new AnimationController(() => {}); c.lookAt(100,-100); run(c,2);
    expect(c.state.gazeX).toBeCloseTo(1,3); expect(c.state.gazeY).toBeCloseTo(-1,3);
    c.lookAt(NaN, Infinity); run(c,2); expect(c.state.gazeX).toBeCloseTo(0,3);
  });
  it('safe interruption blends motion instead of jumping', () => {
    const c = new AnimationController(() => {}); c.play('happyBounce'); run(c,.5);
    const y = c.state.rootY, eye = c.state.eyeOpen; c.play('surprisedPop');
    expect(c.state.rootY).toBe(y); c.step(1/60);
    expect(Math.abs(c.state.rootY-y)).toBeLessThan(12); expect(Math.abs(c.state.eyeOpen-eye)).toBeLessThan(.12);
  });
  it('clamps long frame gaps rather than skipping a behavior', () => {
    const c = new AnimationController(() => {}); c.play('happyBounce'); c.step(30);
    expect(c.machine.elapsed).toBeCloseTo(1/30); expect(c.state.animation).toBe('happyBounce');
  });
  it('follows and releases drag with bounded displacement and recovery', () => {
    const c = new AnimationController(() => {}); c.beginDrag(); c.dragTo(1000,-1000); run(c,1);
    expect(c.state.rootX).toBeLessThanOrEqual(166); expect(c.state.rootY).toBeGreaterThanOrEqual(-131);
    c.endDrag(); run(c,3); expect(c.state.rootX).toBeCloseTo(0,2); expect(c.state.rootY).toBeCloseTo(0,2);
  });
  it('reduced motion suppresses special motion channels', () => {
    for (const name of behaviorNames) {
      const c = new AnimationController(() => {}); c.setReducedMotion(true); c.play(name); run(c,.8);
      expect(c.state.rootY).toBe(0); expect(c.state.headAngle).toBe(0); expect(c.state.wingLeft).toBe(0);
      expect(c.state.tailBase).toBe(0); expect(c.state.bodyScaleY).toBe(1);
    }
  });
  it('pause preserves the pose; reset clears motion and queued behavior; destroy is terminal', () => {
    const render = vi.fn(); const c = new AnimationController(render); c.play('shyHide'); run(c,1); c.pause();
    const saved = {...c.state}; run(c,1); expect(c.state).toEqual(saved);
    c.play('curiousTilt'); c.reset(); expect(c.state).toEqual(makeRestState()); expect(c.machine.queued).toBe(null);
    c.resume(); c.destroy(); const count = render.mock.calls.length; run(c,1); expect(render).toHaveBeenCalledTimes(count); expect(c.play('happyBounce')).toBe(false);
  });
  it('is consistent at 30 and 120 FPS', () => {
    const a = new AnimationController(() => {}), b = new AnimationController(() => {});
    a.lookAt(.8,.2); b.lookAt(.8,.2); run(a,1.5,30); run(b,1.5,120);
    expect(a.state.gazeX).toBeCloseTo(b.state.gazeX,2); expect(a.state.headAngle).toBeCloseTo(b.state.headAngle,2);
    expect(Math.abs(a.state.tailBase-b.state.tailBase)).toBeLessThan(.1);
  });
  it('uses one frame loop, pauses when hidden, and removes listeners on destruction', () => {
    const doc = new EventTarget() as EventTarget & {hidden:boolean}; doc.hidden=false;
    const media = new EventTarget() as EventTarget & {matches:boolean}; media.matches=true;
    const raf = vi.fn(() => 1), cancel = vi.fn(), remove = vi.spyOn(doc,'removeEventListener');
    vi.stubGlobal('document',doc); vi.stubGlobal('matchMedia',() => media);
    vi.stubGlobal('requestAnimationFrame',raf); vi.stubGlobal('cancelAnimationFrame',cancel);
    const c = new AnimationController(() => {}); c.start(); c.start(); expect(raf).toHaveBeenCalledTimes(1); expect(c.reducedMotion).toBe(true);
    doc.hidden=true; doc.dispatchEvent(new Event('visibilitychange')); expect(c.paused).toBe(true); expect(cancel).toHaveBeenCalledTimes(1);
    doc.hidden=false; doc.dispatchEvent(new Event('visibilitychange')); expect(raf).toHaveBeenCalledTimes(2);
    c.destroy(); expect(remove).toHaveBeenCalledWith('visibilitychange',expect.any(Function)); expect(cancel).toHaveBeenCalledTimes(2);
  });
});

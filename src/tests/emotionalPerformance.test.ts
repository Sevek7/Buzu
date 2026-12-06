import {describe,expect,it} from 'vitest';
import {makeRestState} from '../character/BuzuConfig';
import {emotionNames} from '../character/characterTypes';
import {applyEmotionHold,applyEmotionReaction} from '../animation/emotionPoses';
import {applyEmotionalPerformance,emotionalSignatures} from '../animation/emotionalPerformance';
import {AnimationController} from '../animation/AnimationController';
import {applySpecial} from '../animation/specialAnimations';
const run=(c:AnimationController,t:number,hz=60)=>{for(let i=0;i<Math.round(t*hz);i++)c.step(1/hz);};
const visual=['faceHeat','faceCool','eyeAnger','eyeSpiral','eyeHeart','eyeStar','eyeWink','fxSteam','fxOrbit','fxSparkle','fxSweat','fxCloud','fxResolve','fxDots','fxBubble','fxQuestions','fxWeight'] as const;

describe('emotion as a full cartoon performance',()=>{
  it('keeps Paw pillow free of the sleep bubble while preserving its Zs and the other sleepy effects',()=>{
    for(const reduced of [false,true]){
      for(let frame=0;frame<=120;frame++){
        const s=makeRestState();applySpecial(s,'restSleepy',frame/120,reduced);expect(s.fxBubble).toBe(0);
      }
      const pillow=makeRestState();applySpecial(pillow,'restSleepy',.5,reduced);expect(pillow.emoteSleep).toBe(1);expect(pillow.faceCool).toBeGreaterThan(.1);
      const sleepy=makeRestState();applySpecial(sleepy,'sleepy',.5,reduced);expect(sleepy.fxBubble).toBe(.8);
      const sneaky=makeRestState();applySpecial(sneaky,'sneaky',.5,reduced);expect(sneaky.eyeWink).toBe(1);
    }
  });
  it('eases a contrasting switch over a visible interval without slowing the settled performance clock',()=>{
    const c=new AnimationController(()=>{});c.setEmotion('grumpy');run(c,2);const before={...c.state};
    c.setEmotion('dizzy');expect(c.state).toEqual(before);c.step(1/60);
    expect(c.state.fxOrbit).toBeGreaterThan(0);expect(c.state.fxOrbit).toBeLessThan(.04);
    expect(c.state.fxSteam).toBeGreaterThan(.96);expect(c.state.faceHeat).toBeGreaterThan(.88);
    run(c,.15);expect(c.state.fxSteam).toBeGreaterThan(.65);expect(c.state.fxOrbit).toBeLessThan(.35);
    run(c,.2);expect(c.state.fxOrbit).toBeGreaterThan(.4);expect(c.state.fxSteam).toBeGreaterThan(.2);
    run(c,.8);expect(c.state.fxOrbit).toBeCloseTo(1,5);expect(c.state.fxSteam).toBeCloseTo(0,5);
    const phase=c.state.fxPhase;run(c,1);expect(c.state.fxPhase-phase).toBeCloseTo(1,8);
    c.clearEmotion();c.step(1/60);expect(c.state.fxOrbit).toBeGreaterThan(.96);run(c,1.2);expect(c.state.fxOrbit).toBeCloseTo(0,5);
  });
  it('keeps fast drag response and reaches a settled hold despite repeated identical requests',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.setEmotion('grumpy');
    for(let i=0;i<90;i++){a.setEmotion('grumpy');a.step(1/60);}expect(a.state.fxSteam).toBeCloseTo(1,5);
    a.beginDrag();b.beginDrag();a.dragTo(70,-50);b.dragTo(70,-50);a.step(1/60);b.step(1/60);
    expect(a.state.rootX).toBe(b.state.rootX);expect(a.state.rootY).toBe(b.state.rootY);
  });
  it('keeps the transition ramp consistent across frame rates and resumes it smoothly after pause',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.setEmotion('grumpy');b.setEmotion('grumpy');run(a,2,30);run(b,2,120);
    a.setEmotion('dizzy');b.setEmotion('dizzy');run(a,.3,30);run(b,.3,120);
    for(const key of ['fxSteam','fxOrbit','faceHeat','eyeSpiral'] as const)expect(Math.abs(a.state[key]-b.state[key])).toBeLessThan(.003);
    a.pause();const saved={...a.state};run(a,2);expect(a.state).toEqual(saved);a.resume();a.step(1/60);
    expect(a.state.fxOrbit-saved.fxOrbit).toBeGreaterThan(0);expect(a.state.fxOrbit-saved.fxOrbit).toBeLessThan(.1);
  });
  it('makes anger visibly hot, narrowed and steaming, with zero/full intensity endpoints',()=>{
    const s=makeRestState();applyEmotionHold(s,'grumpy',1,.3,false);
    expect(s.faceHeat).toBeGreaterThan(.9);expect(s.eyeAnger).toBe(1);expect(s.fxSteam).toBe(1);
    expect(s.brow).toBeLessThan(-5);expect(s.browTilt).toBeGreaterThan(20);expect(s.mouthPout).toBeGreaterThan(.6);
    const zero=makeRestState();applyEmotionHold(zero,'grumpy',0,.3,false);expect(zero).toEqual(makeRestState());
    const half=makeRestState();applyEmotionHold(half,'grumpy',.5,.3,false);
    for(const k of visual)expect(half[k]).toBeCloseTo(s[k]*.5,8);
  });
  it('uses a synchronized circular head/gaze orbit and counterbalances the torso while dizzy',()=>{
    const states=[0,1/(.65*4),1/(.65*2),3/(.65*4)].map(t=>{const s=makeRestState();applyEmotionHold(s,'dizzy',1,t,false);return s;});
    expect(states[0].headX).toBeCloseTo(12);expect(states[0].headYaw).toBeCloseTo(13);expect(states[0].gazeY).toBeCloseTo(.65);
    expect(states[1].headY).toBeCloseTo(9);expect(states[1].headAngle).toBeCloseTo(11);expect(states[1].gazeX).toBeCloseTo(-.85);
    expect(states[2].headX).toBeCloseTo(-12);expect(states[3].headAngle).toBeCloseTo(-11);
    for(const s of states){expect(s.eyeSpiral).toBe(1);expect(s.fxOrbit).toBe(1);expect(s.headAngle*s.bodyAngle).toBeLessThanOrEqual(0);}
    const reaction=makeRestState();applyEmotionReaction(reaction,'dizzy',.45,false,1,.31);
    const hold=makeRestState();applyEmotionHold(hold,'dizzy',1,.31,false);
    for(const k of ['headX','headYaw','headPitch','headAngle','gazeX','gazeY','fxPhase'] as const)expect(reaction[k]).toBeCloseTo(hold[k],8);
  });
  it.each(emotionNames)('%s has an emotional signature, scales its effects and leaves a static reduced-motion motif',name=>{
    expect(Object.keys(emotionalSignatures[name]).length).toBeGreaterThan(0);
    const full=makeRestState(),half=makeRestState();applyEmotionHold(full,name,1,.43,true);applyEmotionHold(half,name,.5,.43,true);
    for(const k of visual)expect(half[k]).toBeCloseTo(full[k]*.5,8);
    for(const t of [0,.4,1,6]){
      const s=makeRestState();applyEmotionHold(s,name,1,t,true);
      expect(s).toEqual(full);expect(s.fxPhase).toBe(0);expect(s.headX).toBe(0);expect(s.bodyY).toBe(0);
    }
  });
  it('preserves readable eye motifs and effects in existing expressions and quick reactions',()=>{
    for(const name of ['happy','curious','sleepy','restHappy','restCurious','restSleepy','happyBounce','excitedFlutter','shyHide','surprisedPop','sleepyYawn','curiousTilt'] as const){
      const s=makeRestState();applySpecial(s,name,.45,false);
      expect(s.fxWeight).toBeGreaterThan(.9);expect(s.faceHeat+s.faceCool+s.fxSparkle+s.fxBubble+s.fxQuestions+s.eyeStar).toBeGreaterThan(.1);
    }
  });
  it('keeps phase monotonic across emotions, freezes on pause and clears effects after interruption/reset/destroy',()=>{
    const c=new AnimationController(()=>{});c.setEmotion('dizzy');run(c,2);const phase=c.state.fxPhase;
    c.setEmotion('grumpy');c.step(1/60);expect(c.state.fxPhase).toBeGreaterThan(phase);
    c.pause();const paused={...c.state};run(c,1);expect(c.state).toEqual(paused);c.resume();run(c,1);
    c.play('happyBounce');run(c,.8);expect(c.state.fxSteam).toBeLessThan(.001);expect(c.state.faceHeat).toBeLessThan(.2);
    run(c,3);expect(c.state.fxSteam).toBeGreaterThan(.999);c.clearEmotion();run(c,2);
    for(const k of visual)expect(c.state[k]).toBeCloseTo(0,6);
    c.setEmotion('dizzy');run(c,.5);c.reset();expect(c.state).toEqual(makeRestState());
    c.play('surprisedPop');run(c,.3);c.destroy();expect(c.state).toEqual(makeRestState());
  });
  it('uses one controller clock at 30/120 fps for head rotation and effect phase',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.setEmotion('dizzy');b.setEmotion('dizzy');run(a,2,30);run(b,2,120);
    expect(a.state.fxPhase).toBeCloseTo(b.state.fxPhase,8);
    for(const k of ['headX','headY','headYaw','headPitch','headAngle'] as const)expect(Math.abs(a.state[k]-b.state[k])).toBeLessThan(.9);
  });
  it('does not alter neutral or zero-weight geometry',()=>{
    for(const name of emotionNames){const s=makeRestState();applyEmotionalPerformance(s,name,0,25,false);expect(s).toEqual(makeRestState());}
  });
});

import {describe,expect,it} from 'vitest';
import {AnimationController} from '../animation/AnimationController';
import {behaviors} from '../animation/AnimationStateMachine';
import {applySpecial} from '../animation/specialAnimations';
import {makeRestState,config} from '../character/BuzuConfig';
import {restingExpressionNames} from '../character/characterTypes';
import {mapPointerToHead} from '../interactions/headTargetMapping';
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<seconds*hz;i++)c.step(1/hz);};

describe('resting expression performances',()=>{
  it('stages alternating paw play, an attentive listening turn and a cheek-on-paw doze',()=>{
    const pose=(name:typeof restingExpressionNames[number],p:number)=>{const s=makeRestState();applySpecial(s,name,p,false);return s;};
    const tap=pose('restHappy',.38),answer=pose('restHappy',.585);
    expect(tap.armLeftY).toBeLessThan(answer.armLeftY-10);
    expect(answer.armRightY).toBeLessThan(tap.armRightY-10);
    const listen=pose('restCurious',.42),turn=pose('restCurious',.65);
    expect(listen.headAngle).toBeGreaterThan(8);expect(turn.headAngle).toBeLessThan(0);
    expect(listen.gazeX).toBeLessThan(0);expect(turn.gazeX).toBeGreaterThan(0);
    expect(listen.armRightY).toBeLessThan(listen.armLeftY-30);
    expect(listen.earFoldRight).toBeGreaterThan(listen.earFoldLeft+.25);
    const yawn=pose('restSleepy',.265),doze=pose('restSleepy',.55);
    expect(yawn.mouthOpen).toBeGreaterThan(.4);expect(doze.mouthOpen).toBeLessThan(.02);
    expect(doze.headAngle).toBeLessThan(-10);expect(doze.headX).toBeLessThan(-20);
    expect(doze.armLeftX).toBeLessThan(-20);expect(doze.earFoldLeft).toBeGreaterThan(.4);
  });
  it.each(restingExpressionNames)('%s settles, holds, pauses and returns to the existing standing rig',name=>{
    const c=new AnimationController(()=>{});expect(c.playExpression(name)).toBe(true);
    run(c,behaviors[name].duration*.45);expect(c.state.restPose).toBeGreaterThan(.99);
    expect(c.state.pawPeekLeft).toBeGreaterThan(.99);expect(c.state.pawPeekRight).toBeGreaterThan(.99);
    c.pause();const frozen={...c.state};run(c,1);expect(c.state).toEqual(frozen);
    c.resume();run(c,behaviors[name].duration+2);
    expect(c.state.animation).toBe('idle');expect(c.state.restPose).toBeCloseTo(0,6);
    expect(c.state.pawPeekLeft).toBeCloseTo(0,6);expect(c.state.pawPeekRight).toBeCloseTo(0,6);
    expect(c.state.expressionWeight).toBeCloseTo(0,6);
  });
  it('preserves three different faces and adds no posture displacement under reduced motion',()=>{
    for(const [name,emote] of [['restHappy','emoteHappy'],['restCurious','emoteQuestion'],['restSleepy','emoteSleep']] as const){
      const s=makeRestState();applySpecial(s,name,.45,false);
      expect(s.restPose).toBe(1);expect(s[emote]).toBe(1);
      expect(s.eyeOpen).toBe(name==='restCurious'?1.1:0);
      expect(s.eyeJoy).toBe(name==='restHappy'?1:0);
      const quiet=makeRestState();applySpecial(quiet,name,.45,true);
      expect(quiet.restPose).toBe(0);expect(quiet.pawPeekLeft).toBe(0);expect(quiet.emoteFloat).toBe(0);
    }
  });
  it('switches and replays resting faces without rising between them; reset clears the posture',()=>{
    const c=new AnimationController(()=>{});c.playExpression('restHappy');run(c,1.4);
    for(const name of ['restCurious','restSleepy'] as const){
      expect(c.playExpression(name)).toBe(true);
      for(let i=0;i<75;i++){c.step(1/60);expect(c.state.restPose).toBeGreaterThan(.99);}
    }
    expect(c.replayExpression()).toBe(true);
    for(let i=0;i<75;i++){c.step(1/60);expect(c.state.restPose).toBeGreaterThan(.99);}
    expect(c.playExpression('happy')).toBe(true);run(c,2.8);expect(c.state.restPose).toBeCloseTo(0,6);
    c.playExpression('restHappy');run(c,1.4);c.reset();expect(c.state).toEqual(makeRestState());
  });
  it('recovers after priority interruption and matches settling across frame rates',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});
    a.playExpression('restSleepy');b.playExpression('restSleepy');run(a,.9,30);run(b,.9,120);
    expect(Math.abs(a.state.restPose-b.state.restPose)).toBeLessThan(.025);
    expect(a.play('surprisedPop')).toBe(true);run(a,3);expect(a.state.restPose).toBeCloseTo(0,6);
  });
  it('maps the pointer from the lowered face rather than the old standing face center',()=>{
    for(const restPose of [0,.3,1]){
      const s=makeRestState();s.restPose=restPose;s.headX=7;s.headY=3;s.bodyX=5;s.bodyY=2;
      const out=mapPointerToHead({x:0,y:0},350+12,340+5+restPose*config.artwork.restingHeadDrop,s);
      expect(out.x).toBeCloseTo(0,6);expect(out.y).toBeCloseTo(0,6);
    }
  });
});

import {describe,expect,it,vi} from 'vitest';
import {AnimationController} from '../animation/AnimationController';
import {behaviors} from '../animation/AnimationStateMachine';
import {applySpecial} from '../animation/specialAnimations';
import {makeRestState} from '../character/BuzuConfig';
import {expressionSetNames,type ExpressionName} from '../character/characterTypes';
import {applyExpressionPose} from '../animation/expressionPoses';
import {handStyleNames,resolveStyleArm,shortArmLimit} from '../character/handStyles';
import {smoothstep} from '../animation/easing';
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<seconds*hz;i++)c.step(1/hz);};
const pose=(name:ExpressionName,p=.45,reduced=false)=>{const s=makeRestState();applySpecial(s,name,p,reduced);return s;};
const emotes=['emoteHappy','emoteQuestion','emoteSleep'] as const;

describe('Expression Set 01',()=>{
  it('has exactly three performances within their requested duration ranges',()=>{
    expect(expressionSetNames).toEqual(['happy','curious','sleepy']);
    for(const [name,min,max] of [['happy',1,1.6],['curious',1.2,1.8],['sleepy',1.6,2.5]] as const){
      expect(behaviors[name].duration).toBeGreaterThanOrEqual(min);expect(behaviors[name].duration).toBeLessThanOrEqual(max);
    }
  });
  it('distinguishes joy, attention and drowsiness through existing pose channels',()=>{
    const happy=pose('happy'),curious=pose('curious'),sleepy=pose('sleepy');
    expect(happy.eyeOpen).toBe(0);expect(happy.eyeJoy).toBe(1);expect(happy.mouthOpen).toBeGreaterThan(.7);expect(happy.wingLeft).toBeGreaterThan(0);
    expect(curious.eyeOpen).toBeGreaterThan(1.05);expect(curious.gazeY).toBeLessThan(-.4);expect(curious.headAngle).toBeLessThan(-7);expect(curious.mouthRound).toBe(1);
    expect(sleepy.eyeOpen).toBe(0);expect(sleepy.eyeJoy).toBe(0);expect(sleepy.headY).toBeGreaterThan(8);expect(sleepy.mouthOpen).toBeLessThan(.2);expect(sleepy.earFoldLeft).toBeGreaterThan(.1);
    for(const s of [happy,sleepy]){expect(s.armLeftX).toBe(-s.armRightX);expect(s.armLeftY).toBe(s.armRightY);}
    expect(curious.armRightY).toBeLessThan(curious.armLeftY-15);expect(curious.armReachRight).toBe(.25);
    for(const s of [happy,curious,sleepy])expect(s.pawPeekLeft).toBe(0);
  });
  it('preserves the approved facial channels at every stage, including reduced motion',()=>{
    for(const reduced of [false,true])for(const name of expressionSetNames)for(let n=0;n<=100;n++){
      const before=makeRestState();applyExpressionPose(before,name,n/100,reduced);
      if(n>95)before.brow*=1-smoothstep((n/100-.95)/.05);
      const after=pose(name,n/100,reduced);
      for(const key of ['eyeOpen','eyeJoy','mouthOpen','mouthRound','smile','blush','brow'] as const)expect(after[key]).toBe(before[key]);
    }
  });
  it.each(handStyleNames)('%s keeps distinct paw silhouettes on the existing connected rig',style=>{
    const arm=(s:ReturnType<typeof makeRestState>,side:'Left'|'Right')=>resolveStyleArm({shoulderX:0,shoulderY:0,handX:0,handY:0,handAngle:0,bend:0},s,side,style);
    const neutral=[arm(makeRestState(),'Left'),arm(makeRestState(),'Right')];
    const happy=[arm(pose('happy'),'Left'),arm(pose('happy'),'Right')];
    const curious=[arm(pose('curious'),'Left'),arm(pose('curious'),'Right')];
    const sleepy=[arm(pose('sleepy'),'Left'),arm(pose('sleepy'),'Right')];
    expect(happy[1].handX-happy[0].handX).toBeGreaterThan(62);
    expect(happy[1].handX-happy[0].handX).toBeLessThan(neutral[1].handX-neutral[0].handX);
    expect(happy[0].handY).toBeLessThan(neutral[0].handY-8);
    expect(curious[1].handY).toBeLessThan(curious[0].handY-28);
    expect(curious[1].handX).toBeGreaterThan(398);expect(curious[1].handY).toBeGreaterThan(440);
    for(const side of [0,1])expect(sleepy[side].handY).toBeGreaterThan(happy[side].handY+23);
    if(style==='short-arms')for(const hand of [...happy,...curious,...sleepy])expect(Math.hypot(hand.handX-hand.shoulderX,hand.handY-hand.shoulderY)).toBeLessThanOrEqual(shortArmLimit+.001);
  });
  it('shows happy accents briefly and reveals sleeping letters in order',()=>{
    expect(pose('happy',.12).emoteHappy).toBe(0);expect(pose('happy',.45).emoteHappy).toBe(1);expect(pose('happy',.78).emoteHappy).toBe(0);
    const early=pose('sleepy',.17),middle=pose('sleepy',.30),held=pose('sleepy',.5);
    expect(early.sleepZ1).toBeGreaterThan(0);expect(early.sleepZ2).toBe(0);expect(early.sleepZ3).toBe(0);
    expect(middle.sleepZ2).toBeGreaterThan(0);expect(middle.sleepZ3).toBe(0);
    expect(held.sleepZ1).toBe(1);expect(held.sleepZ2).toBe(.86);expect(held.sleepZ3).toBe(.72);
  });
  it.each(expressionSetNames)('%s triggers, holds and returns all temporary expression channels to idle',name=>{
    const c=new AnimationController(()=>{});expect(c.playExpression(name)).toBe(true);run(c,behaviors[name].duration*.45);
    expect(c.state.animation).toBe(name);expect(c.state.expressionWeight).toBeGreaterThan(.95);
    const index=expressionSetNames.indexOf(name);for(let i=0;i<emotes.length;i++){
      if(i===index)expect(c.state[emotes[i]]).toBeGreaterThan(.95);else expect(c.state[emotes[i]]).toBe(0);
    }
    run(c,behaviors[name].duration+2);expect(c.state.animation).toBe('idle');
    for(const key of [...emotes,'emoteFloat','eyeJoy','expressionWeight','browAsymmetry','sleepZ1','sleepZ2','sleepZ3'] as const)expect(c.state[key]).toBeCloseTo(0,5);
    expect(c.state.armLeftX).toBeCloseTo(0,5);expect(c.state.mouthOpen).toBeCloseTo(.06,5);
  });
  it.each(expressionSetNames)('%s has neutral endpoints and meaningful anticipation/hold/release',name=>{
    expect(pose(name,0)).toEqual(makeRestState());expect(pose(name,1)).toEqual(makeRestState());
    expect(pose(name,.08).expressionWeight).toBeLessThan(.3);expect(pose(name,.45).expressionWeight).toBe(1);
    expect(pose(name,.95).expressionWeight).toBeLessThan(.04);
  });
  it('crossfades expression changes and higher-priority interruptions without snapping or orphan emotes',()=>{
    const c=new AnimationController(()=>{});c.playExpression('happy');run(c,.6);const previous={...c.state};
    expect(c.playExpression('curious')).toBe(true);expect(c.state).toEqual(previous);c.step(1/60);
    expect(Math.abs(c.state.eyeOpen-previous.eyeOpen)).toBeLessThan(.35);expect(Math.abs(c.state.bodyY-previous.bodyY)).toBeLessThan(2);
    run(c,.6);expect(c.play('surprisedPop')).toBe(true);run(c,2.5);
    for(const key of emotes)expect(c.state[key]).toBeCloseTo(0,4);
  });
  it('temporarily attenuates automatic tracking while keeping pinned ear folds and restoring live gaze',()=>{
    const c=new AnimationController(()=>{});c.lookAt(.8,-.35);c.setEarFold('both',.6);run(c,2);
    const yaw=c.state.headYaw;c.playExpression('curious');run(c,.7);
    expect(c.state.headYaw).toBeLessThan(yaw*.7);expect(c.state.earFoldLeft).toBeCloseTo(.6,3);
    run(c,3);expect(c.state.headYaw).toBeCloseTo(20,2);expect(c.state.gazeX).toBeCloseTo(.8,3);expect(c.state.earFoldLeft).toBeCloseTo(.6,3);
  });
  it.each(expressionSetNames)('%s preserves manually pinned head rotation and each ear throughout the performance',name=>{
    for(const reduced of [false,true]){
      const c=new AnimationController(()=>{});c.setReducedMotion(reduced);c.setHeadRotation({yaw:12,pitch:4,roll:3});c.setEarFold('left',.6);c.setEarFold('right',.35);run(c,2);
      c.playExpression(name);
      for(let n=0;n<Math.ceil(behaviors[name].duration*60);n++){
        c.step(1/60);expect(c.state.headYaw).toBeCloseTo(12,3);expect(c.state.headPitch).toBeCloseTo(4,3);
        expect(c.state.headRoll+c.state.headAngle).toBeCloseTo(3,3);expect(c.state.earFoldLeft).toBeCloseTo(.6,3);expect(c.state.earFoldRight).toBeCloseTo(.35,3);
      }
    }
  });
  it('replays through the same controller and pauses, resets and cleans up correctly',()=>{
    const c=new AnimationController(()=>{});expect(c.replayExpression()).toBe(false);c.playExpression('sleepy');run(c,.8);const shown={...c.state};
    expect(c.replayExpression()).toBe(true);expect(c.state).toEqual(shown);expect(c.machine.elapsed).toBe(0);
    c.pause();run(c,1);expect(c.state).toEqual(shown);c.reset();expect(c.state).toEqual(makeRestState());expect(c.replayExpression()).toBe(false);
    c.resume();c.destroy();expect(c.playExpression('happy')).toBe(false);expect(c.replayExpression()).toBe(false);
  });
  it('toggles only overlay visibility even on a paused expression frame and preserves the preference on reset',()=>{
    const render=vi.fn(),c=new AnimationController(render);c.playExpression('curious');run(c,.65);c.pause();const before={...c.state};
    c.setEmotesEnabled(false);expect(c.state).toEqual({...before,emotesEnabled:false});expect(render).toHaveBeenLastCalledWith(c.state);
    c.setEmotesEnabled(true);expect(c.state).toEqual(before);c.setEmotesEnabled(false);c.reset();expect(c.state.emotesEnabled).toBe(false);expect(c.state.emoteQuestion).toBe(0);
  });
  it.each(expressionSetNames)('%s keeps reduced-motion poses expressive while removing movement and symbol drift',name=>{
    const s=pose(name,.45,true);expect(s.expressionWeight).toBe(1);expect(s.emoteFloat).toBe(0);
    for(const key of ['headYaw','headPitch','headAngle','headY','bodyY','armLeftX','armRightX','armLeftY','armRightY','wingLeft','wingRight','earFoldLeft','tailBase'] as const)expect(s[key]).toBe(0);
    expect(s.bodyScaleX).toBe(1);expect(s.bodyScaleY).toBe(1);expect(s.eyeOpen).toBe(name==='curious'?1.1:0);
  });
  it('preserves an explicitly posed head, gaze and ears during reduced-motion expressions',()=>{
    const c=new AnimationController(()=>{});c.setReducedMotion(true);c.setHeadRotation({yaw:12,pitch:4,roll:3});c.lookAt(.4,-.2);c.setEarFold('both',.6);run(c,2);
    c.playExpression('happy');run(c,.6);
    expect(c.state.headYaw).toBeCloseTo(12,3);expect(c.state.headPitch).toBeCloseTo(4,3);expect(c.state.headRoll).toBeCloseTo(3,3);
    expect(c.state.gazeX).toBeCloseTo(.4,3);expect(c.state.earFoldLeft).toBeCloseTo(.6,3);
  });
  it('keeps the expression and emote crossfade consistent at 30 and 120 fps',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.playExpression('curious');b.playExpression('curious');run(a,.8,30);run(b,.8,120);
    expect(a.state.emoteQuestion).toBeCloseTo(b.state.emoteQuestion,2);expect(Math.abs(a.state.headAngle-b.state.headAngle)).toBeLessThan(.3);
  });
});

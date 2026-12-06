import {describe,expect,it} from 'vitest';
import {signatureMoveNames,type SignatureMoveName} from '../character/characterTypes';
import {makeRestState} from '../character/BuzuConfig';
import {applySpecial} from '../animation/specialAnimations';
import {AnimationController} from '../animation/AnimationController';
import {behaviors} from '../animation/AnimationStateMachine';
const run=(c:AnimationController,seconds:number)=>{for(let i=0;i<Math.round(seconds*60);i++)c.step(1/60);};
const pose=(name:SignatureMoveName,p:number,reduced=false)=>{const s=makeRestState();applySpecial(s,name,p,reduced);return s;};
const props=['fxKiss','kissTravel','fxWish','wishRise','fxAchoo','sneezeTravel'] as const;

describe('seven signature performances',()=>{
  it.each(['courtesyBow','balanceWobble','moonwalk'] as const)('%s never adds a right-eye wink during its recovery',name=>{
    for(const reduced of [false,true])for(let frame=0;frame<=120;frame++)expect(pose(name,frame/120,reduced).eyeWink).toBe(0);
  });
  it('offers seven staged performances with room for anticipation, action and recovery',()=>{
    expect(signatureMoveNames).toEqual(['blowKiss','magicWish','sneeze','courtesyBow','victoryHop','balanceWobble','moonwalk']);
    for(const name of signatureMoveNames){expect(behaviors[name].duration).toBeGreaterThanOrEqual(4);expect(behaviors[name].duration).toBeLessThanOrEqual(6);}
  });
  it('takes the kiss paw to the mouth, then opens it and sends a traveling heart',()=>{
    const prep=pose('blowKiss',.30),send=pose('blowKiss',.64);
    expect(prep.pawPeekLeft).toBeGreaterThan(.9);expect(prep.armReachLeft).toBeGreaterThan(.6);expect(prep.fxKiss).toBe(0);
    expect(send.pawPeekLeft).toBe(0);expect(send.pawOpenLeft).toBeGreaterThan(.5);expect(send.armLeftX).toBeLessThan(-15);
    expect(send.fxKiss).toBeGreaterThan(.9);expect(send.kissTravel).toBeGreaterThan(.6);
  });
  it('gathers a wish between joined paws, levitates with tucked feet, then cushions the landing',()=>{
    const gather=pose('magicWish',.24),air=pose('magicWish',.55),land=pose('magicWish',.84);
    expect(gather.armLeftX).toBeGreaterThan(20);expect(gather.armRightX).toBeLessThan(-20);expect(gather.rootY).toBe(0);
    expect(air.rootY).toBeLessThan(-25);expect(air.footLeftY).toBeLessThan(-7);expect(air.fxWish).toBe(1);expect(air.wishRise).toBeGreaterThan(.7);
    expect(land.rootY).toBe(0);expect(land.bodyScaleY).toBeLessThan(1);
  });
  it('stages an inhale, sneeze recoil/puff and recovery with the paw turned toward the face',()=>{
    const inhale=pose('sneeze',.30),burst=pose('sneeze',.465),recover=pose('sneeze',.78);
    expect(inhale.bodyScaleY).toBeGreaterThan(1);expect(inhale.mouthRound).toBeGreaterThan(.9);
    expect(burst.bodyScaleY).toBeLessThan(.93);expect(burst.headY).toBeGreaterThan(12);expect(burst.pawPeekRight).toBeGreaterThan(.95);
    expect(burst.fxAchoo).toBe(1);expect(burst.rootX).toBeGreaterThan(6);expect(recover.eyeJoy).toBeGreaterThan(.9);
  });
  it('bows the head/torso, celebrates with two separate hops and counterbalances a raised foot',()=>{
    const bow=pose('courtesyBow',.45);expect(bow.headPitch).toBeLessThan(-8);expect(bow.headY).toBeGreaterThan(18.8);expect(bow.headY).toBeLessThan(21.3);expect(bow.bodyScaleY).toBeLessThan(.93);
    expect(pose('victoryHop',.335).rootY).toBeLessThan(-40);expect(pose('victoryHop',.46).rootY).toBe(0);expect(pose('victoryHop',.595).rootY).toBeLessThan(-30);
    expect(pose('victoryHop',.78).bodyScaleY).toBeLessThan(.96);
    const balance=pose('balanceWobble',.4);expect(balance.footRightY).toBe(-20);expect(balance.footLeftY).toBe(0);expect(balance.fxSweat).toBe(1);
    expect(balance.armLeftX).toBeLessThan(-20);expect(balance.armRightX).toBeGreaterThan(20);
  });
  it('moonwalks with low heel/toe motion, sideways travel and a precise return home',()=>{
    const slide=pose('moonwalk',.5);expect(slide.rootX).toBe(-44);expect(Math.abs(slide.footLeftAngle)).toBeGreaterThan(13);expect(slide.footLeftY).toBeGreaterThan(-4);
    expect(pose('moonwalk',.5625).footLeftX).toBeGreaterThan(10);expect(pose('moonwalk',1)).toEqual(makeRestState());
  });
  it.each(signatureMoveNames)('%s restores a held emotion, supports replay/pause and cleans its props',name=>{
    const c=new AnimationController(()=>{});c.setEmotion('love',{intensity:.6});run(c,2);expect(c.playExpression(name)).toBe(true);run(c,behaviors[name].duration*.45);
    expect(c.state.animation).toBe(name);c.pause();const frozen={...c.state};run(c,1);expect(c.state).toEqual(frozen);c.resume();
    expect(c.replayExpression()).toBe(true);expect(c.state).toEqual(frozen);run(c,behaviors[name].duration+2);
    expect(c.state.animation).toBe('idle');expect(c.state.emoteLove).toBeGreaterThan(.5);for(const key of props)expect(c.state[key]).toBeCloseTo(0,6);
    c.reset();expect(c.state).toEqual(makeRestState());
  });
  it.each(signatureMoveNames)('%s preserves manual head/ear pins and suppresses movement under reduced motion',name=>{
    for(const reduced of [false,true]){
      const c=new AnimationController(()=>{});c.setReducedMotion(reduced);c.setHeadRotation({yaw:12,pitch:4,roll:3});c.setEarFold('both',.6);run(c,2);c.play(name);run(c,1.5);
      expect(c.state.headYaw).toBeCloseTo(12,3);expect(c.state.headPitch).toBeCloseTo(4,3);expect(c.state.headRoll+c.state.headAngle).toBeCloseTo(3,3);expect(c.state.earFoldLeft).toBeCloseTo(.6,3);
    }
    for(const p of [.12,.3,.45,.6,.82]){
      const s=pose(name,p,true);for(const key of ['rootX','rootY','bodyX','bodyY','bodyAngle','headX','headY','headAngle','headYaw','headPitch','wingLeft','wingRight','armLeftX','armRightY','footLeftY','footRightY','pawOpenLeft','pawPeekRight'] as const)expect(s[key]).toBe(0);
      expect(s.bodyScaleY).toBe(1);expect(s.fxPhase).toBe(0);
    }
  });
  it('switches between signature moves immediately, preserving the displayed frame and soft handover',()=>{
    const c=new AnimationController(()=>{});c.play('magicWish');run(c,2.6);const before={...c.state};expect(c.play('blowKiss')).toBe(true);expect(c.state).toEqual(before);
    c.step(1/60);expect(Math.abs(c.state.armLeftY-before.armLeftY)).toBeLessThan(2);expect(c.state.fxWish).toBeGreaterThan(.9);
    run(c,6);expect(c.state.animation).toBe('idle');for(const key of props)expect(c.state[key]).toBeCloseTo(0,6);
  });
});

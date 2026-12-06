import {describe,expect,it} from 'vitest';
import {AnimationController,initialAnimationStatus} from '../animation/AnimationController';
import {behaviors} from '../animation/AnimationStateMachine';
import {applyEmotionReaction,applyEmotionHold,clampEmotionIntensity,emotionDefinitions} from '../animation/emotionPoses';
import {makeRestState} from '../character/BuzuConfig';
import {emotionNames,emotionSet02Names,emotionSet03Names} from '../character/characterTypes';
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let n=0;n<Math.round(seconds*hz);n++)c.step(1/hz);};
const visual=['eyeUpperLid','browTilt','mouthPout','mouthFlat','cheekPuff','emoteLove','emoteTear','emoteGrumpy','emoteSigh'] as const;
const controller=()=>{const c=new AnimationController(()=>{});let status=initialAnimationStatus();c.onStatus=s=>status=s;return {c,status:()=>status};};

describe('Expression Set 02',()=>{
  it('defines exactly six independently authored facial and body poses',()=>{
    expect(emotionSet02Names).toEqual(['love','sadPout','grumpy','worried','bored','proud']);
    expect(new Set(emotionSet02Names.map(name=>JSON.stringify(emotionDefinitions[name].face))).size).toBe(6);
    expect(new Set(emotionSet02Names.map(name=>JSON.stringify(emotionDefinitions[name].body))).size).toBe(6);
    const poses=emotionSet02Names.map(name=>{const s=makeRestState();applyEmotionReaction(s,name,.45,false);return s;});
    expect(poses[0].emoteLove).toBeGreaterThan(.8);expect(poses[1].mouthPout).toBe(1);
    expect(poses[2].browTilt).toBeGreaterThan(20);expect(poses[3].eyeOpen).toBeGreaterThan(1.05);
    expect(poses[4].eyeUpperLid).toBeGreaterThan(.7);expect(poses[4].eyeOpen).toBeGreaterThan(1);
    expect(poses[5].bodyY).toBeLessThan(0);expect(poses[5].armLeftX).toBeLessThan(0);
  });
  it.each(emotionNames)('%s plays once and cleans all temporary emotion channels',name=>{
    const {c}=controller();expect(c.playExpression(name)).toBe(true);run(c,behaviors[name].duration*.45);
    expect(c.state.animation).toBe(name);expect(c.state.expressionWeight).toBeGreaterThan(.95);
    run(c,behaviors[name].duration+2);expect(c.state.animation).toBe('idle');
    for(const key of visual)expect(c.state[key]).toBeCloseTo(0,6);
    expect(c.state.mouthOpen).toBeCloseTo(.06,5);
  });
  it.each(emotionNames)('%s holds without repeating entrances, stomps or suppressing natural blinking',name=>{
    const {c,status}=controller();c.setEmotion(name,{intensity:.75});let min=2,max=0;
    for(let n=0;n<720;n++){c.step(1/60);min=Math.min(min,c.state.eyeOpen);max=Math.max(max,c.state.eyeOpen);if(n>=90)expect(c.state.footRightY).toBeCloseTo((emotionDefinitions[name].body.footRightY??0)*.75,6);}
    expect(status().emotion).toBe(name);expect(status().emotionIntensity).toBe(.75);
    expect(c.state.animation).toBe('idle');expect(c.state.expressionWeight).toBe(0);expect(min).toBeLessThan(.1);expect(max).toBeGreaterThan(.75*(emotionDefinitions[name].face.eyeOpen??1));
    c.clearEmotion();run(c,2);expect(status().emotion).toBeNull();for(const key of visual)expect(c.state[key]).toBeCloseTo(0,6);
  });
  it('clamps intensity, applies it to authored channels, and preserves zero-intensity neutrality',()=>{
    for(const [input,wanted] of [[-2,0],[0,0],[.25,.25],[1,1],[7,1],[Infinity,1],[-Infinity,0],[NaN,1]] as const)expect(clampEmotionIntensity(input)).toBe(wanted);
    for(const name of emotionNames){
      const zero=makeRestState();applyEmotionHold(zero,name,0,1,false);expect(zero).toEqual(makeRestState());
      const full=makeRestState(),half=makeRestState();applyEmotionReaction(full,name,.45,true,1);applyEmotionReaction(half,name,.45,true,.5);
      for(const key of visual)expect(half[key]).toBeCloseTo(full[key]*.5,8);
    }
    const {c,status}=controller();c.setEmotion('sadPout',{intensity:4});expect(status().emotionIntensity).toBe(1);
    c.setEmotion('love',{intensity:-2});expect(status().emotionIntensity).toBe(0);
  });
  it('crossfades contrasting holds and clears them without snapping',()=>{
    const {c}=controller();c.setEmotion('love');run(c,1);const before={...c.state};c.setEmotion('grumpy');expect(c.state).toEqual(before);
    c.step(1/60);expect(c.state.emoteLove).toBeGreaterThan(.5);expect(c.state.cheekPuff).toBeGreaterThan(0);
    run(c,1.2);expect(c.state.cheekPuff).toBeCloseTo(1,4);expect(c.state.emoteLove).toBeCloseTo(0,5);
    c.setEmotion('sadPout');run(c,1.2);c.setEmotion('proud');run(c,1.2);expect(c.state.mouthPout).toBeCloseTo(0,5);
    c.clearEmotion();const held={...c.state};expect(c.state).toEqual(held);run(c,2);expect(c.state.bodyY).toBeCloseTo(0,5);
  });
  it('temporarily yields to reactions, restores the hold, and honors a clear made during interruption',()=>{
    const {c}=controller();c.setEmotion('sadPout');run(c,1);c.play('surprisedPop');run(c,.9);expect(c.state.mouthPout).toBeLessThan(.01);
    run(c,2);expect(c.state.mouthPout).toBeGreaterThan(.99);
    c.playExpression('love');run(c,1.2);expect(c.state.emoteLove).toBeGreaterThan(.8);expect(c.state.emoteTear).toBeLessThan(.01);
    c.clearEmotion();run(c,4);for(const key of visual)expect(c.state[key]).toBeCloseTo(0,5);
    c.setEmotion('bored');run(c,1);c.playExpression('curious');run(c,3);expect(c.state.eyeUpperLid).toBeGreaterThan(.79);
    c.setEmotion('worried');run(c,1);c.playExpression('happy');run(c,3);expect(c.state.browTilt).toBeLessThan(-11.9);
    c.setEmotion('sadPout');run(c,1);c.playExpression('love');run(c,5);
    expect(c.state.mouthPout).toBeGreaterThan(.99);expect(c.state.emoteTear).toBeGreaterThan(.64);expect(c.state.emoteLove).toBeLessThan(.001);
  });
  it('keeps queued one-shot intensity and replay intensity without changing the held emotion',()=>{
    const {c,status}=controller();c.setEmotion('proud',{intensity:.7});c.play('surprisedPop');expect(c.playExpression('grumpy',{intensity:.25})).toBe(false);
    run(c,2.8);expect(c.state.cheekPuff).toBeCloseTo(.25,3);expect(status().emotion).toBe('proud');expect(status().emotionIntensity).toBe(.7);
    expect(c.replayExpression()).toBe(true);run(c,1.2);expect(c.state.cheekPuff).toBeCloseTo(.25,3);
  });
  it('preserves hold state while paused, clears on reset/destroy, and prevents use after destroy',()=>{
    const {c,status}=controller();c.setEmotion('love');run(c,1);c.pause();const saved={...c.state};run(c,2);expect(c.state).toEqual(saved);
    c.resume();run(c,.2);expect(status().emotion).toBe('love');c.reset();expect(status().emotion).toBeNull();expect(c.state).toEqual(makeRestState());
    c.setEmotion('bored');run(c,1);c.clearEmotion();c.destroy();expect(c.state).toEqual(makeRestState());expect(c.setEmotion('love')).toBe(false);expect(c.playExpression('love')).toBe(false);
  });
  it('keeps pointer tracking and the existing drag-wing behavior compatible with holds',()=>{
    const {c,status}=controller();c.setEmotion('love');c.pointAt(500,320);run(c,1.5);expect(c.state.headYaw).toBeGreaterThan(8);
    c.beginDrag();expect(status().emotionSuspended).toBe(true);c.dragTo(60,-55);run(c,.8);expect(c.state.rootX).toBeGreaterThan(55);
    const wing=c.state.wingLeft;run(c,.13);expect(Math.abs(c.state.wingLeft-wing)).toBeGreaterThan(2);
    c.endDrag();c.play('happyBounce');run(c,3.5);expect(c.state.emoteLove).toBeGreaterThan(.8);expect(status().emotion).toBe('love');
  });
  it.each(emotionNames)('%s respects manual head/ear pins and reduced-motion settings in both modes',name=>{
    for(const reduced of [false,true]){
      const {c}=controller();c.setReducedMotion(reduced);c.setHeadRotation({yaw:12,pitch:4,roll:3});c.setEarFold('both',.6);run(c,2);
      for(const hold of [true,false]){
        if(hold)c.setEmotion(name);else c.playExpression(name);
        run(c,1);expect(c.state.headYaw).toBeCloseTo(12,3);expect(c.state.headPitch).toBeCloseTo(4,3);expect(c.state.headRoll+c.state.headAngle).toBeCloseTo(3,3);expect(c.state.earFoldLeft).toBeCloseTo(.6,3);
        if(reduced){expect(c.state.bodyY).toBe(0);expect(c.state.wingLeft).toBe(0);expect(c.state.footRightY).toBe(0);expect(c.state.emoteFloat).toBe(0);}
      }
    }
  });
  it('agrees across 30 and 120 fps and lets a new emotion own legacy mood contributions',()=>{
    for(const hold of [false,true]){
      const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});
      if(hold){a.setEmotion('sadPout');b.setEmotion('sadPout');}else{a.playExpression('worried');b.playExpression('worried');}
      run(a,.9,30);run(b,.9,120);for(const key of ['mouthPout','browTilt','armLeftX','eyeUpperLid'] as const)expect(Math.abs(a.state[key]-b.state[key])).toBeLessThan(.06);
    }
    const c=new AnimationController(()=>{});c.setMood('happy');c.setEmotion('sadPout');run(c,1);expect(c.state.mouthOpen).toBeLessThan(.001);
    const sleepy=new AnimationController(()=>{});sleepy.setMood('sleepy');sleepy.setEmotion('bored');run(sleepy,1);
    expect(sleepy.state.eyeOpen).toBeGreaterThan(1.05);sleepy.clearEmotion();run(sleepy,1);expect(sleepy.state.eyeOpen).toBeCloseTo(.65,3);
  });
});

describe('Expression Set 03',()=>{
  it('adds nine different face silhouettes and paw/body poses without replacing Set 02',()=>{
    expect(emotionSet03Names).toEqual(['bashful','amazed','confused','determined','relieved','sneaky','dizzy','impatient','grateful']);
    expect(emotionNames).toHaveLength(15);
    const poses=emotionSet03Names.map(name=>{const s=makeRestState();applyEmotionHold(s,name,1,0,false);return s;});
    const [shy,wow,huh,brave,phew,sneak,dizzy,tap,thanks]=poses;
    expect(shy.pawPeekLeft).toBeGreaterThan(.8);expect(shy.blush).toBe(1);
    expect(wow.mouthRound).toBe(1);expect(wow.mouthOpen).toBeGreaterThan(.6);expect(wow.armLeftX).toBeLessThan(-15);
    expect(huh.emoteQuestion).toBe(.8);expect(huh.earFoldRight-huh.earFoldLeft).toBeGreaterThan(.4);
    expect(brave.browTilt).toBeGreaterThan(15);expect(brave.footLeftX).toBeLessThan(-5);
    expect(phew.eyeOpen).toBeLessThan(.1);expect(phew.armLeftY).toBe(12);
    expect(sneak.eyeUpperLid).toBeGreaterThan(.5);expect(sneak.gazeX).toBeGreaterThan(.7);
    expect(dizzy.eyeSpiral).toBe(1);expect(dizzy.fxOrbit).toBe(1);
    expect(tap.mouthFlat).toBe(.8);expect(tap.pawPeekLeft).toBe(.7);
    expect(thanks.pawClapLeft).toBe(.7);expect(thanks.eyeJoy).toBe(1);
    expect(new Set(poses.map(s=>[s.eyeOpen,s.eyeUpperLid,s.browTilt,s.mouthOpen,s.mouthFlat].join(','))).size).toBe(9);
  });
  it('authors one-shot beats without looping them in held mode',()=>{
    const reaction=(name:typeof emotionSet03Names[number],p:number)=>{const s=makeRestState();applyEmotionReaction(s,name,p,false);return s;};
    expect(reaction('impatient',.29).footRightY).toBeLessThan(-5);
    expect(reaction('impatient',.55).footRightY).toBeLessThan(-5);
    expect(reaction('relieved',.5).emoteSigh).toBeGreaterThan(.4);
    expect(reaction('grateful',.5).headY).toBeGreaterThan(8);
    expect(Math.abs(reaction('dizzy',.42).headAngle-reaction('dizzy',.58).headAngle)).toBeGreaterThan(5);
    for(const time of [0,.29,.55,2,10]){const s=makeRestState();applyEmotionHold(s,'impatient',1,time,false);expect(s.footRightY).toBe(0);}
  });
  it.each(emotionSet03Names)('%s scales all authored facial channels and recovers after an interrupted hold',name=>{
    const full=makeRestState(),half=makeRestState(),neutral=makeRestState();
    applyEmotionReaction(full,name,.45,true);applyEmotionReaction(half,name,.45,true,.5);
    for(const key of Object.keys(emotionDefinitions[name].face) as (keyof typeof emotionDefinitions[typeof name]['face'])[]){
      expect(half[key]-neutral[key]).toBeCloseTo((full[key]-neutral[key])*.5,8);
    }
    const {c,status}=controller();c.setEmotion(name,{intensity:.6});run(c,1);c.play('surprisedPop');run(c,3);
    expect(status().emotion).toBe(name);expect(status().emotionIntensity).toBe(.6);expect(c.state.animation).toBe('idle');
    c.clearEmotion();run(c,2);expect(c.state.eyeJoy).toBeCloseTo(0,6);expect(c.state.browAsymmetry).toBeCloseTo(0,6);expect(c.state.emoteQuestion).toBeCloseTo(0,6);
  });
});

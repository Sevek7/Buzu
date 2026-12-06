import {describe,it,expect} from 'vitest';
import source from '../flame/FlameRenderer.vue?raw';
import performanceSource from '../flame/FlamePerformanceArt.vue?raw';
import {FlameRig} from '../flame/FlameRig';
import {FlameExpressionPlayback,flameExpressionTiming,flameExpressionTimingFor} from '../flame/FlameExpressionPlayback';
import {flameExpressions} from '../flame/flameDesign';
import {flameVoiceCue} from '../flame/flameVoiceCues';
import {AnimationController} from '../animation/AnimationController';
import {flameArmPoses,flameArmJoints,flameArmTransitionDuration,flameNeutralArmJoints,flameShoulderInset} from '../flame/flameArms';

function fixture(){
  const names=[...(source+performanceSource).matchAll(/data-flame-part="([a-zA-Z0-9]+)"/g)].map(m=>m[1]!);
  for(const side of ['Left','Right'])for(const part of ['arm','armFront','armShape','armShine','forearmShape','forearmShine','hand','handShape','handCrease','handShine','eye','eyeClip','eyeNormal','pupil','eyeClosed','eyeHeart','brow','tear'])names.push(part+side);
  const nodes=new Map(names.map(name=>[name,{dataset:{flamePart:name},values:new Map<string,string>(),setAttribute(key:string,value:string){this.values.set(key,value);}}]));
  const rig=new FlameRig({querySelectorAll:()=>[...nodes.values()],setAttribute:()=>{}} as unknown as SVGSVGElement),finished:number[]=[];
  let player:FlameExpressionPlayback;
  const controller=new AnimationController(s=>{player?.update();rig.render(s);});
  player=new FlameExpressionPlayback(controller,rig,request=>finished.push(request));rig.render(controller.state);
  const advance=(seconds:number)=>{for(let i=0;i<Math.ceil(seconds*30);i++)controller.step(1/30);};
  return {rig,player,controller,advance,finished,value:(part:string,key:string)=>nodes.get(part)!.values.get(key)};
}

describe('flame one-shot expression performances',()=>{
  it('switches a click face promptly from its visible pose and cancels the old completion',()=>{
    const {player,controller,advance,finished,value}=fixture();player.play('happy',-1,false,1,.35);advance(.45);
    const displayed=value('mouthShape','d');player.play('grumpy',-2,false,.48,.35);
    expect(value('mouthShape','d')).toBe(displayed);advance(.4);expect(Number(value('heat','opacity'))).toBeGreaterThan(.2);
    advance(2);expect(finished).toEqual([]);advance(5);expect(finished).toEqual([-2]);controller.destroy();
  });
  it('lets a very short fast flick reach a readable dizzy pose before its recovery',()=>{
    const {player,rig,controller,advance,finished,value}=fixture();controller.beginDrag();rig.setExpression('dizzy',false,1.1);advance(.05);
    expect(Number(value('actDizzy','opacity'))).toBeLessThan(.02);controller.endDrag();player.recover(-1,2.8,.35);advance(.4);
    expect(Number(value('actDizzy','opacity'))).toBeGreaterThan(.95);advance(1.5);
    expect(Number(value('actDizzy','opacity'))).toBeGreaterThan(.1);expect(Number(value('actDizzy','opacity'))).toBeLessThan(.8);
    advance(1.6);expect(value('actDizzy','opacity')).toBe('0');expect(finished).toEqual([-1]);controller.destroy();
  });
  it('recovers a held drag-dizzy pose gradually on the existing clock without replaying an entrance',()=>{
    const {player,rig,controller,advance,finished,value}=fixture();controller.beginDrag();rig.setExpression('dizzy',true);advance(1);
    expect(value('actDizzy','opacity')).toBe('1');controller.endDrag();player.recover(-1);advance(1.4);
    const held=Number(value('actDizzy','opacity'));expect(held).toBeGreaterThan(.2);expect(held).toBeLessThan(.8);expect(finished).toEqual([]);
    controller.pause();advance(5);expect(Number(value('actDizzy','opacity'))).toBe(held);controller.resume();advance(1.5);
    expect(value('actDizzy','opacity')).toBe('0');expect(finished).toEqual([-1]);controller.destroy();
  });
  it('uses a mild grumpy face and body without changing the authored default expression',()=>{
    const {player,controller,advance,value}=fixture();player.play('grumpy',1);advance(1.4);const original=Number(value('heat','opacity'));
    player.play('grumpy',-1,false,.48);advance(1.4);expect(Number(value('heat','opacity'))/original).toBeCloseTo(.48,2);
    player.play('grumpy',2);advance(1.4);expect(Number(value('heat','opacity'))).toBe(original);controller.destroy();
  });
  it('closes a recorded expression during silence and keeps it closed after the audio ends',()=>{
    const {player,rig,controller,advance,value}=fixture();player.play('happy',1,true);
    rig.setVoiceLevel(false,0);advance(1.2);
    expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');
    rig.setVoiceLevel(true,.9);advance(.25);expect(value('mouthOpen','opacity')).toBe('1');
    rig.setVoiceLevel(false,0);advance(.25);
    // The expression is still held; finishing a recording must not restore its open smile.
    expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');
    advance(.8);expect(value('mouthOpen','opacity')).toBe('0');controller.destroy();
  });
  it('responds to a syllable within two frames while keeping one opaque mouth',()=>{
    const {player,rig,controller,advance,value}=fixture();player.play('happy',1,true);rig.setVoiceLevel(false,0);advance(1.2);
    const shape=()=>value('mouthShape','d')!.match(/-?\d+(?:\.\d+)?/g)!.map(Number);
    const closed=shape();rig.setVoiceLevel(true,1);controller.step(1/60);controller.step(1/60);const onset=shape();advance(.2);const settled=shape();
    const distance=(a:number[],b:number[])=>Math.sqrt(a.reduce((sum,x,i)=>sum+(x-b[i]!)**2,0));
    expect(distance(onset,closed)/distance(settled,closed)).toBeGreaterThan(.75);
    expect(value('mouthOpen','opacity')).toBe('1');expect(value('mouthClosed','opacity')).toBe('0');controller.destroy();
  });
  it('lets the recorded happy line finish before recovery and keeps the retimed sneeze body/face on one clock',()=>{
    const {player,rig,controller,advance,finished,value}=fixture();
    player.play('happy',1,true);rig.setVoiceLevel(true,.8);advance(3.3);expect(finished).toEqual([]);expect(Number(value('mouthOpen','opacity'))).toBe(1);
    rig.setVoiceLevel(false,0);
    const timing=flameExpressionTimingFor('happy',true);advance(timing.enter+timing.hold+timing.exit-3.3+.15);expect(finished).toEqual([1]);
    player.play('sneeze',2,true);advance(flameVoiceCue('sneeze')!.timing!.at);expect(controller.machine.progress).toBeCloseTo(.46,1);expect(controller.machine.current).toBe('sneeze');
    controller.pause();const progress=controller.machine.progress;advance(5);expect(controller.machine.progress).toBe(progress);
    controller.resume();advance(7);expect(finished).toEqual([1,2]);controller.destroy();
  });
  it('allows every authored elbow bend enough recovery time before clearing the selection',()=>{
    for(const name of flameExpressions.filter(name=>name!=='neutral'))for(const pose of flameArmPoses[name]){
      const needed=flameArmTransitionDuration(flameArmJoints({...pose,x:pose.x-flameShoulderInset}),flameNeutralArmJoints,1);
      expect(flameExpressionTiming[name].exit).toBeGreaterThanOrEqual(needed);
    }
  });
  it('settles sleepy into a closed resting mouth after one yawn and replays the yawn on request',()=>{
    const {player,controller,advance,value}=fixture();player.play('sleepy',1);advance(1.4);expect(value('mouthOpen','opacity')).toBe('1');
    advance(2);expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');
    controller.pause();const mouth=value('mouthShape','d');advance(2);expect(value('mouthShape','d')).toBe(mouth);
    controller.resume();player.play('sleepy',2);advance(1.4);expect(value('mouthOpen','opacity')).toBe('1');controller.destroy();
  });
  it('closes the eyes during the sneeze burst, then recovers without a second mouth',()=>{
    const {player,controller,advance,value}=fixture();player.play('sneeze',1);advance(1.8);
    expect(Number(value('eyeClosedLeft','opacity'))).toBeGreaterThan(.85);
    expect(value('mouthOpen','opacity')).toBe('1');expect(value('mouthClosed','opacity')).toBe('0');
    controller.pause();const held=value('eyeClipLeft','d');advance(1);expect(value('eyeClipLeft','d')).toBe(held);
    controller.resume();advance(4.5);expect(value('mouthOpen','opacity')).toBe('0');expect(value('mouthClosed','opacity')).toBe('1');controller.destroy();
  });
  it.each(flameExpressions.filter(name=>name!=='neutral'))('gives %s its own full beat and returns face, arms and effects to neutral',name=>{
    const {player,controller,advance,finished,value}=fixture(),neutral=value('mouthClosed','d'),skin=value('bodySkin0','stop-color'),limb=value('bodyLimb0','stop-color'),timing=flameExpressionTiming[name];
    player.play(name,1);advance(timing.enter+timing.hold-.15);expect(finished).toEqual([]);
    advance(timing.exit+.4);expect(finished).toEqual([1]);
    expect(value('mouthClosed','d')).toBe(neutral);expect(value('mouthOpen','opacity')).toBe('0');
    expect(value('bodySkin0','stop-color')).toBe(skin);expect(value('bodyLimb0','stop-color')).toBe(limb);
    for(const part of ['heat','anger','steam','thought','sleep','hearts','questions'])expect(value(part,'opacity')).toBe('0');
    for(const side of ['Left','Right']){
      const hand=value(`hand${side}`,'transform')!.match(/^translate\(([^ ]+) ([^)]+)\)/)!;
      expect(Math.abs(Number(hand[1])+116)).toBeLessThan(.3);expect(Math.abs(Number(hand[2])-250)).toBeLessThan(.3);
    }
    advance(.5);expect(finished).toEqual([1]);controller.destroy();
  });
  it('freezes the duration on pause and permits replay of the same selected expression',()=>{
    const {player,controller,advance,finished,value}=fixture();player.play('grumpy',1);advance(2);
    controller.pause();const clock=controller.elapsedSeconds,heat=value('heat','opacity');advance(20);
    expect(controller.elapsedSeconds).toBe(clock);expect(value('heat','opacity')).toBe(heat);expect(finished).toEqual([]);
    controller.resume();player.play('grumpy',2);advance(5);expect(finished).toEqual([]);advance(2);expect(finished).toEqual([2]);controller.destroy();
  });
  it('finishes reduced-motion performances even though the visual FX phase is zero',()=>{
    const {player,controller,advance,finished,value}=fixture();controller.setReducedMotion(true);player.play('sad',3);advance(1);
    const tear=value('tearLeft','transform');advance(2);expect(value('tearLeft','transform')).toBe(tear);expect(controller.state.fxPhase).toBe(0);expect(controller.elapsedSeconds).toBeGreaterThan(2.9);
    advance(5);expect(finished).toEqual([3]);expect(value('tearLeft','opacity')).toBe('0');controller.destroy();
  });
  it('interrupts from the currently displayed face and hands, without an old completion resetting the new one',()=>{
    const {player,controller,advance,finished,value}=fixture();player.play('grumpy',1);advance(.5);
    const current=[value('heat','opacity'),value('mouthClosed','d'),value('handRight','transform')];player.play('sad',2);
    expect([value('heat','opacity'),value('mouthClosed','d'),value('handRight','transform')]).toEqual(current);
    advance(.7);player.play('thinking',3);advance(6);expect(finished).toEqual([]);advance(1.5);expect(finished).toEqual([3]);controller.destroy();
  });
  it('eases both ends of transitions instead of starting with a fast exponential jump',()=>{
    const {player,controller,value}=fixture();player.play('grumpy',1);const samples:number[]=[];
    for(let i=0;i<30;i++){controller.step(1/30);samples.push(Number(value('heat','opacity')));}
    expect(samples[0]).toBeLessThan(.001);expect(samples[1]!-samples[0]!).toBeLessThan(samples[14]!-samples[13]!);
    expect(Math.max(...samples.slice(1).map((v,i)=>Math.abs(v-samples[i]!)))).toBeLessThan(.03);
    player.cancel();controller.reset();for(let i=0;i<40;i++)controller.step(1/30);controller.destroy();
  });
  it('returns on an explicit neutral choice and cancels pending completion on reset/unmount',()=>{
    const {player,controller,advance,finished,value}=fixture();player.play('love',1);advance(2);player.play('neutral',2);advance(2);
    expect(value('hearts','opacity')).toBe('0');expect(finished).toEqual([]);player.play('sleepy',3);advance(.5);player.cancel();controller.reset();advance(10);expect(finished).toEqual([]);controller.destroy();
  });
});

import {afterEach,describe,expect,it,vi} from 'vitest';
import {AnimationController} from '../animation/AnimationController';
import {FlameSuspension} from '../flame/FlameSuspension';
import {makeRestState} from '../character/BuzuConfig';
import {drawFlamePerformance} from '../flame/flamePerformanceDrawing';
import {facePoses} from '../flame/flameDesign';

afterEach(()=>vi.restoreAllMocks());
describe('head-only work suppression',()=>{
 it.each(['idle','walk','happyBounce','surprisedPop','sneeze','blowKiss'] as const)('retains the visible head and shared clock for %s',action=>{
  vi.spyOn(Math,'random').mockReturnValue(.5);
  const full=new AnimationController(()=>{}),head=new AnimationController(()=>{});head.setBodyVisible(false);
  if(action!=='idle'){full.play(action);head.play(action);}
  full.lookAt(.7,-.4);head.lookAt(.7,-.4);
  for(let i=0;i<240;i++){
   full.step(1/60);head.step(1/60);
   for(const key of ['rootX','rootY','rootRotation','headX','headY','headAngle','headYaw','headPitch','headRoll','eyeOpen','mouthOpen','gazeX','gazeY','breath','tailTip','wingLeft','fxPhase','fxKiss','fxAchoo'] as const)expect(head.state[key]).toBeCloseTo(full.state[key],10);
  }
  expect(head.elapsedSeconds).toBe(full.elapsedSeconds);
  expect(head.state.bodyScaleY).toBe(1);expect(head.state.footLeftY).toBe(0);
 });
 it('restores current body breathing and manual limbs before reveal, including while paused',()=>{
  const c=new AnimationController(()=>{});c.setBodyVisible(false);c.setArmPose('left',{reach:.8});
  for(let i=0;i<90;i++)c.step(1/60);
  expect(c.state.bodyScaleY).toBe(1);const phase=c.elapsedSeconds;c.pause();c.setBodyVisible(true);
  expect(c.elapsedSeconds).toBe(phase);expect(c.state.armReachLeft).toBe(.8);expect(c.state.bodyScaleY).not.toBe(1);
  c.resume();c.step(1/60);expect(Number.isFinite(c.state.bodyScaleY)).toBe(true);
  c.setBodyVisible(false);c.reset();c.pause();c.setBodyVisible(true);expect(c.state.bodyScaleY).toBe(1);expect(c.state.armReachLeft).toBe(0);
 });
 it('preserves suspended head balance without calculating limb offsets',()=>{
  const full=new FlameSuspension(),head=new FlameSuspension(),s=makeRestState();
  for(let i=0;i<180;i++){
   s.rootX=Math.sin(i/20)*40;const a=full.sample(s,i/60,i<100),b=head.sample(s,i/60,i<100,.05,false);
   expect(b.headAngle).toBe(a.headAngle);expect(b.rootRotation).toBe(a.rootRotation);
   expect(b.footLeftY).toBe(s.footLeftY);expect(b.armLeftAngle).toBe(s.armLeftAngle);expect(b.bodyAngle).toBe(s.bodyAngle);
  }
 });
 it('keeps head motifs but skips hidden confetti, orb, focus ring and held tissue work',()=>{
  const writes:string[]=[];drawFlamePerformance({...facePoses.neutral,party:1,enchanted:1,focused:1,sneeze:1},makeRestState(),{attr:part=>writes.push(part),opacity:part=>writes.push(part)},undefined,false);
  expect(writes).toContain('musicNote0');expect(writes).toContain('focusScan');expect(writes).toContain('sneezePuff');
  for(const part of ['confetti0','magicOrb','orbStar0','focusRing','heldSneezeTissue'])expect(writes).not.toContain(part);
 });
});

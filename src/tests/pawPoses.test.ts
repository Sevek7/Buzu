import {describe,expect,it} from 'vitest';
import {pawPoses,pawPoseNames,resolvePaw,pawPoint} from '../character/pawGeometry';
import {makeRestState} from '../character/BuzuConfig';
import {applySpecial} from '../animation/specialAnimations';
import {AnimationController} from '../animation/AnimationController';
import {behaviorNames} from '../character/characterTypes';
import {behaviors} from '../animation/AnimationStateMachine';
const appearance=()=>({...pawPoses.neutral});
const channels=['pawOpenLeft','pawOpenRight','pawClapLeft','pawClapRight','pawPeekLeft','pawPeekRight','pawReachLeft','pawReachRight'] as const;
const run=(c:AnimationController,t:number)=>{for(let n=0;n<t*60;n++)c.step(1/60);};

describe('five cat-like paw poses',()=>{
  it('gives the turn a full second, keeps the paw plump, and bounds changes at 60 fps',()=>{
    const c=new AnimationController(()=>{});c.play('peekaboo');let previous=resolvePaw(appearance(),c.state,'Left'),maxWidthChange=0;
    for(let n=0;n<(behaviors.peekaboo.duration+1)*60;n++){
      c.step(1/60);const p=resolvePaw(appearance(),c.state,'Left');
      maxWidthChange=Math.max(maxWidthChange,Math.abs(p.radiusX-previous.radiusX));
      expect(p.radiusX).toBeGreaterThan(25);previous=p;
    }
    expect(maxWidthChange).toBeLessThan(.25);
    const start=makeRestState(),held=makeRestState();applySpecial(start,'peekaboo',.15,false);applySpecial(held,'peekaboo',.45,false);
    expect(start.pawPeekLeft).toBeLessThan(.35);expect(held.pawPeekLeft).toBe(1);
    expect(behaviors.peekaboo.duration*.44).toBeGreaterThanOrEqual(1);
  });
  it('turns each paw smoothly away during peekaboo, hiding the pads before showing its back',()=>{
    const s=makeRestState();let previous=resolvePaw(appearance(),s,'Left');
    for(let n=0;n<=100;n++){
      s.pawPeekLeft=n/100;const p=resolvePaw(appearance(),s,'Left');
      expect(p.turn).toBeCloseTo(n/100);expect(p.padOpacity).toBeLessThanOrEqual(previous.padOpacity);
      expect(Math.abs(p.radiusX-previous.radiusX)).toBeLessThan(.3);
      if(n>=65)expect(p.padOpacity).toBe(0);
      expect(resolvePaw(appearance(),s,'Right')).toEqual(pawPoses.neutral);previous=p;
    }
    s.pawPeekLeft=0;expect(resolvePaw(appearance(),s,'Left')).toEqual(pawPoses.neutral);
  });
  it('has exactly the requested five related profiles with restrained shape changes',()=>{
    expect(pawPoseNames).toEqual(['neutral','open','clap','peekaboo','reach']);
    for(const p of Object.values(pawPoses)){expect(p.radiusX).toBeGreaterThanOrEqual(26);expect(p.radiusX).toBeLessThanOrEqual(30);expect(p.radiusY).toBeGreaterThanOrEqual(28);expect(p.radiusY).toBeLessThanOrEqual(30);}
    expect(pawPoses.open.radiusX).toBeGreaterThan(pawPoses.neutral.radiusX);
    expect(pawPoses.clap.radiusX).toBeLessThan(pawPoses.neutral.radiusX);
    expect(pawPoses.peekaboo.radiusX).toBeGreaterThan(pawPoses.reach.radiusX);
    expect(pawPoses.open.padOpacity).toBeGreaterThan(pawPoses.clap.padOpacity);
  });
  it('keeps the toe cushions smooth and shallow, and leaves the rear attachment round',()=>{
    for(const p of Object.values(pawPoses))for(let n=0;n<=360;n++){
      const t=n*Math.PI/180,v=pawPoint({x:0,y:0,dx:0,dy:0},p,t);
      expect(Math.hypot(v.dx,v.dy)).toBeGreaterThan(15);
      expect(Math.hypot(v.x/p.radiusX,v.y/p.radiusY)).toBeGreaterThan(.90);
      expect(Math.hypot(v.x/p.radiusX,v.y/p.radiusY)).toBeLessThanOrEqual(1.081);
      if(n<150)expect(Math.hypot(v.x/p.radiusX,v.y/p.radiusY)).toBeCloseTo(1,3);
    }
  });
  it('selects the pose from each action, with the opposite reach paw staying neutral',()=>{
    for(const [action,side,pose] of [['wave','Right','open'],['stretch','Left','open'],['littleClap','Left','clap'],['peekaboo','Left','peekaboo'],['tinyReach','Left','reach']] as const){
      const s=makeRestState();applySpecial(s,action,.32,false,'left');expect(resolvePaw(appearance(),s,side).pose).toBe(pose);
      if(action==='tinyReach')expect(resolvePaw(appearance(),s,'Right').pose).toBe('neutral');
    }
  });
  it('interpolates profiles continuously and normalizes overlapping pose contributions',()=>{
    const s=makeRestState();s.pawOpenLeft=.5;s.pawReachLeft=.5;const p=resolvePaw(appearance(),s,'Left');
    expect(p.radiusX).toBeCloseTo((30+26.5)/2);expect(p.radiusY).toBeCloseTo(29.5);
    s.pawClapLeft=1;expect(resolvePaw(appearance(),s,'Left').radiusX).toBeCloseTo((30*.5+26.5*.5+27.2)/2);
    s.pawOpenLeft=NaN;s.pawReachLeft=Infinity;s.pawClapLeft=-1;expect(resolvePaw(appearance(),s,'Left')).toEqual(pawPoses.neutral);
  });
  it('blends a new gesture without a silhouette jump, then restores neutral on reset',()=>{
    const c=new AnimationController(()=>{});c.play('stretch');run(c,.8);const before=resolvePaw(appearance(),c.state,'Left');
    c.play('peekaboo');c.step(1/60);const next=resolvePaw(appearance(),c.state,'Left');
    expect(Math.abs(next.radiusX-before.radiusX)).toBeLessThan(.6);expect(Math.abs(next.padOpacity-before.padOpacity)).toBeLessThan(.25);
    c.reset();for(const key of channels)expect(c.state[key]).toBe(0);expect(resolvePaw(appearance(),c.state,'Left')).toEqual(pawPoses.neutral);
  });
  it('lets the independent reach control select a matching paw and settle on release',()=>{
    const c=new AnimationController(()=>{});c.setArmPose('right',{reach:1});run(c,.8);
    expect(resolvePaw(appearance(),c.state,'Right').pose).toBe('reach');expect(resolvePaw(appearance(),c.state,'Left').pose).toBe('neutral');
    c.resetLimbs();run(c,2);for(const key of channels)expect(c.state[key]).toBeCloseTo(0,4);
  });
  it.each(behaviorNames)('%s preserves reduced-motion suppression for pose changes',name=>{
    const s=makeRestState();applySpecial(s,name,.32,true);for(const key of channels)expect(s[key]).toBe(0);
  });
});

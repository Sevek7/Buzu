import { describe,expect,it,vi } from 'vitest';
import { AnimationController } from '../animation/AnimationController';
import { LimbMotion } from '../animation/limbMotion';
import { applySpecial } from '../animation/specialAnimations';
import { behaviors } from '../animation/AnimationStateMachine';
import { config,makeRestState } from '../character/BuzuConfig';
import { resolveArm } from '../character/limbPose';
import { softArmContour,footGroundOffset } from '../character/limbGeometry';
import {resolvePaw,pawPoses} from '../character/pawGeometry';
import { limbBehaviorNames,bodyBehaviorNames,type CharacterState } from '../character/characterTypes';

const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<seconds*hz;i++)c.step(1/hz);};
const arm=(s:CharacterState,side:'Left'|'Right')=>resolveArm({shoulderX:0,shoulderY:0,handX:0,handY:0,handAngle:0,bend:0},s,side);
const newChannels=['armShoulderLeft','armShoulderRight','armReachLeft','armReachRight','armBendLeft','armBendRight','armHandLeft','armHandRight','armOverrideLeft','armOverrideRight'] as const;

describe('independent soft limb rig',()=>{
  it('converges at 30 and 120 FPS through the shared spring and blend path',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});
    for(const c of [a,b]){c.setArmPose('left',{reach:.8,shoulderRotation:-50,bend:.6});c.setFootPose('right',{lift:.7,tilt:12});}
    run(a,1.5,30);run(b,1.5,120);
    for(const key of [...newChannels,'footRightY','bodyX'] as const)expect(a.state[key]).toBeCloseTo(b.state[key],2);
  });
  it('initializes mirrored shoulder, hand and foot pivots',()=>{
    const s=makeRestState(),l=arm(s,'Left'),r=arm(s,'Right');
    expect([l.shoulderX,l.shoulderY]).toEqual(config.pivots.shoulderLeft);
    expect([r.shoulderX,r.shoulderY]).toEqual(config.pivots.shoulderRight);
    expect(l.handX+r.handX).toBe(700);expect(l.handY).toBe(r.handY);
    expect(config.pivots.footLeft[0]+config.pivots.footRight[0]).toBe(700);
    expect(config.pivots.footLeft[1]).toBe(config.pivots.footRight[1]);
    for(const key of newChannels)expect(s[key]).toBe(0);
  });
  it('holds two different arm poses simultaneously without changing opposite legacy channels',()=>{
    const m=new LimbMotion(),s=makeRestState();s.armRightAngle=19;
    m.setArm('left',{reach:.8,shoulderRotation:-25,bend:.3});m.apply(s,1/60);
    expect(s.armReachLeft).toBe(.8);expect(s.armReachRight).toBe(0);expect(s.armRightAngle).toBe(19);
    m.setArm('right',{reach:.2,handRotation:12});const t=makeRestState();m.apply(t,1/60);
    expect(t.armReachLeft).toBe(.8);expect(t.armReachRight).toBe(.2);expect(Math.abs(t.armHandRight-12)).toBeLessThan(.1); // residual follow-through from the prior legacy swing
    expect(arm(t,'Left').handY).toBeLessThan(arm(t,'Right').handY);
  });
  it('lifts either foot independently with weight over the supporting foot',()=>{
    for(const side of ['left','right'] as const){
      const m=new LimbMotion(),s=makeRestState(),moving=side==='left'?'Left':'Right',support=side==='left'?'Right':'Left';
      m.setFoot(side,{lift:1,tilt:10,offset:8,squash:.5});m.apply(s,1/60);
      expect(s[`foot${moving}Y`]).toBe(-28);expect(s[`foot${support}Y`]).toBe(0);
      expect(s[`foot${moving}X`]).toBe(8);expect(s[`foot${support}X`]).toBe(0);
      expect(s[`foot${moving}ScaleY`]).toBeCloseTo(.94);expect(s.bodyX*(side==='left'?1:-1)).toBeGreaterThan(0);
    }
  });
  it('clamps public pose inputs, rejects nonfinite values and preserves partial settings',()=>{
    const m=new LimbMotion(),s=makeRestState();
    m.setArm('left',{shoulderRotation:-999,reach:99,bend:4,handRotation:999});
    m.setArm('left',{reach:.6});m.setArm('right',{reach:NaN,shoulderRotation:Infinity});
    m.setFoot('right',{lift:99,tilt:-999,offset:999,squash:99});m.setFoot('left',{lift:Infinity,offset:NaN});m.apply(s,1/60);
    expect(s.armShoulderLeft).toBe(-65);expect(s.armReachLeft).toBe(.6);expect(s.armBendLeft).toBe(1);
    expect(s.armReachRight).toBe(0);expect(s.armShoulderRight).toBe(0);
    expect(s.footRightY).toBe(-28);expect(s.footRightAngle).toBe(-20);expect(s.footRightX).toBe(24);expect(s.footRightScaleY).toBe(.88);
    for(const v of Object.values(s))if(typeof v==='number')expect(Number.isFinite(v)).toBe(true);
  });
  it('bounds arm length and generates a single finite contour throughout combined extremes',()=>{
    for(const side of ['Left','Right'] as const)for(const rotation of [-65,0,65])for(const reach of [0,.5,1])for(const wrist of [-35,35])for(const bend of [-1,1]){
      const s=makeRestState();s[`armShoulder${side}`]=rotation;s[`armReach${side}`]=reach;s[`armHand${side}`]=wrist;s[`armBend${side}`]=bend;
      const p=arm(s,side),path=softArmContour({fill:'',outline:'',highlight:''},p.shoulderX,p.shoulderY,p.handX,p.handY,p.handAngle,p.bend);
      expect(Math.hypot(p.handX-p.shoulderX,p.handY-p.shoulderY)).toBeLessThanOrEqual(125.001);
      expect((path.fill.match(/M/g)??[]).length).toBe(1);expect(path.fill.endsWith('Z')).toBe(true);
      for(const v of Object.values(path))expect(v).not.toMatch(/NaN|Infinity|undefined/);
    }
  });
  it('keeps the flattened sole on the floor under either tilt and contact squash',()=>{
    // Dense independent evaluation of the actual foot cubic curves, including the straight sole.
    const curves=[[314,585,293,584,278,594,278,608],[278,608,278,623,291,632,310,633],[324,633,342,632,350,623,349,610],[349,610,348,595,334,585,314,585]];
    for(const side of ['Left','Right'] as const)for(const angle of [-24,-12,0,12,24])for(const scale of [.85,1,1.15]){
      let bottom=-Infinity;const r=angle*Math.PI/180,pivot=side==='Left'?314:386;
      for(const c of curves)for(let n=0;n<=1000;n++){
        const t=n/1000,u=1-t,x=u**3*c[0]+3*u*u*t*c[2]+3*u*t*t*c[4]+t**3*c[6],y=u**3*c[1]+3*u*u*t*c[3]+3*u*t*t*c[5]+t**3*c[7];
        const mirror=side==='Left'?x:700-x;
        bottom=Math.max(bottom,607+(mirror-pivot)*(1+(1-scale)*.45)*Math.sin(r)+(y-607)*scale*Math.cos(r));
      }
      expect(Math.abs(bottom+footGroundOffset(side,angle,scale)-633)).toBeLessThan(.04);
    }
  });
  it('smoothly resets all four manual limbs and stops accepting changes after destruction',()=>{
    const render=vi.fn(),c=new AnimationController(render);c.setArmPose('left',{reach:1});c.setArmPose('right',{reach:.5});c.setFootPose('left',{lift:.7});c.setFootPose('right',{lift:.3});run(c,.8);
    const before=c.state.armReachLeft;c.resetLimbs();c.step(1/60);expect(c.state.armReachLeft).toBeGreaterThan(0);expect(c.state.armReachLeft).toBeLessThan(before);
    run(c,2);for(const key of newChannels)expect(c.state[key]).toBeCloseTo(0,4);expect(c.state.footLeftY).toBeCloseTo(0,4);
    c.destroy();const held={...c.state},count=render.mock.calls.length;c.setArmPose('left',{reach:1});c.setFootPose('right',{lift:1});run(c,1);expect(c.state).toEqual(held);expect(render).toHaveBeenCalledTimes(count);
  });
});

describe('six limb gestures and compatibility',()=>{
  it('has exactly six actions with the requested duration ranges',()=>{
    expect(limbBehaviorNames).toHaveLength(6);
    for(const name of limbBehaviorNames)expect(behaviors[name].duration).toBeGreaterThanOrEqual(name==='sideShuffle'?2:1.2);
    expect(behaviors.littleClap.duration).toBeLessThanOrEqual(2);expect(behaviors.peekaboo.duration).toBeLessThanOrEqual(2.5);
    expect(behaviors.tinyReach.duration).toBeLessThanOrEqual(1.8);expect(behaviors.tiptoe.duration).toBeLessThanOrEqual(1.8);expect(behaviors.footTap.duration).toBeLessThanOrEqual(1.8);expect(behaviors.sideShuffle.duration).toBeLessThanOrEqual(3);
  });
  it('claps twice with hand contact after controller blending and no deep intersection',()=>{
    const c=new AnimationController(()=>{});c.play('littleClap');let contacts=0,wasContact=false,minGap=100;
    for(let n=0;n<120;n++){
      c.step(1/60);const l=arm(c.state,'Left'),r=arm(c.state,'Right');
      const radius=(angle:number,side:'Left'|'Right')=>{const paw=resolvePaw({...pawPoses.neutral},c.state,side);return Math.hypot(paw.radiusX*Math.cos(angle*Math.PI/180),paw.radiusY*Math.sin(angle*Math.PI/180));};
      const gap=r.handX-l.handX-radius(l.handAngle,'Left')-radius(r.handAngle,'Right');minGap=Math.min(gap,minGap);
      const contact=gap<.8;if(contact&&!wasContact)contacts++;wasContact=contact;expect(gap).toBeGreaterThan(-1.5);
    }
    expect(contacts).toBe(2);expect(minGap).toBeLessThan(.8);
  });
  it('covers the lower eyes with connected arms then reveals a happy expression',()=>{
    const hide=makeRestState(),reveal=makeRestState();applySpecial(hide,'peekaboo',.45,false);applySpecial(reveal,'peekaboo',.7,false);
    for(const side of ['Left','Right'] as const){const p=arm(hide,side);expect(p.handY-26).toBeLessThan(370);expect(p.handY).toBeGreaterThan(380);expect(Math.hypot(p.handX-p.shoulderX,p.handY-p.shoulderY)).toBeLessThan(125.01);}
    expect(reveal.armReachLeft).toBeLessThan(hide.armReachLeft);expect(reveal.mouthOpen).toBeGreaterThan(.4);
  });
  it('mirrors reach and tap while keeping the other limb relaxed or grounded',()=>{
    for(const name of ['tinyReach','footTap'] as const){const l=makeRestState(),r=makeRestState();applySpecial(l,name,.3,false,'left');applySpecial(r,name,.3,false,'right');
      expect(l.bodyX).toBeCloseTo(-r.bodyX);expect(l.armReachLeft).toBe(r.armReachRight);expect(l.footLeftY).toBe(r.footRightY);
      expect(l.armReachRight).toBe(0);expect(r.armReachLeft).toBe(0);expect(l.footRightY).toBe(0);expect(r.footLeftY).toBe(0);
    }
  });
  it('keeps a grounded supporting foot throughout taps, tiptoe and shuffle',()=>{
    for(const name of ['footTap','tiptoe','sideShuffle'] as const)for(let n=0;n<=400;n++){
      const s=makeRestState();applySpecial(s,name,n/400,false);expect(Math.max(s.footLeftY,s.footRightY)).toBeCloseTo(0,6);expect(s.rootY).toBe(0);
      expect(Math.abs(s.footLeftX)).toBeLessThanOrEqual(24);expect(Math.abs(s.footRightX)).toBeLessThanOrEqual(24);
    }
  });
  it('plants shuffle support feet in world space, with two out-and-home steps',()=>{
    const at=(p:number)=>{const s=makeRestState();applySpecial(s,'sideShuffle',p,false);return s;};
    for(const [a,b,support] of [[.12,.21,'Left'],[.32,.42,'Right'],[.58,.68,'Right'],[.76,.86,'Left']] as const){
      const x=at(a),y=at(b);expect(x.rootX+x[`foot${support}X`]).toBeCloseTo(y.rootX+y[`foot${support}X`],5);
    }
    expect(at(.5).rootX).toBe(16);expect(at(1).rootX).toBe(0);expect(at(1).footLeftX).toBe(0);
  });
  it.each(limbBehaviorNames)('%s releases manual ownership, preserves head/folds, and restores limbs',name=>{
    const c=new AnimationController(()=>{});c.setMouseHeadTracking(false);c.setHeadRotation({yaw:20,pitch:8});c.setEarFold('left',.7);
    c.setArmPose('left',{reach:1});c.setFootPose('right',{lift:1});run(c,.7);expect(c.play(name,{side:'right'})).toBe(true);run(c,behaviors[name].duration+2);
    expect(c.state.animation).toBe('idle');for(const key of newChannels)expect(c.state[key]).toBeCloseTo(0,3);
    expect(c.state.footRightY).toBeCloseTo(0,3);expect(c.state.headYaw).toBeCloseTo(20,2);expect(c.state.earFoldLeft).toBeCloseTo(.7,3);
  });
  it.each(limbBehaviorNames)('%s suppresses automatic limb and secondary motion under reduced motion',name=>{
    const s=makeRestState();applySpecial(s,name,.35,true);
    for(const key of newChannels)expect(s[key]).toBe(0);
    for(const key of ['rootX','rootY','bodyX','bodyY','bodyAngle','headAngle','armLeftX','armRightY','footLeftY','footRightY','footLeftAngle','footRightAngle'] as const)expect(s[key]).toBe(0);
    expect(s.bodyScaleY).toBe(1);expect(s.mouthOpen).toBeGreaterThanOrEqual(.06);
  });
  it('queues the selected side, interrupts safely and restores neutral after a higher-priority action',()=>{
    const c=new AnimationController(()=>{});c.play('peekaboo');run(c,.8);c.play('footTap',{side:'right'});expect(c.machine.queued).toBe('footTap');run(c,behaviors.peekaboo.duration-.8+.1);expect(c.machine.current).toBe('footTap');expect(c.machine.side).toBe('right');
    const before={...c.state};expect(c.play('surprisedPop')).toBe(true);c.step(1/60);expect(Math.abs(c.state.armReachLeft-before.armReachLeft)).toBeLessThan(.3);run(c,4);expect(c.state.footRightY).toBeCloseTo(0,4);
  });
  it.each(bodyBehaviorNames)('keeps %s working after manual pose ownership is released',name=>{
    const c=new AnimationController(()=>{});c.setArmPose('right',{reach:1});c.setFootPose('left',{lift:1});run(c,.5);c.play(name);run(c,behaviors[name].duration+2);
    expect(c.state.armReachRight).toBeCloseTo(0,4);expect(c.state.footLeftY).toBeCloseTo(0,4);expect(c.state.animation).toBe('idle');
  });
  it('keeps Stretch anchors connected at 0/25/50/75/100 percent and eases through recovery',()=>{
    let prior:ReturnType<typeof arm>|undefined;
    for(let n=0;n<=400;n++){
      const s=makeRestState();applySpecial(s,'stretch',n/400,false);const p=arm(s,'Left');
      expect(p.shoulderY).toBeCloseTo(600+(505-600)*s.bodyScaleY);
      if(prior)expect(Math.hypot(p.handX-prior.handX,p.handY-prior.handY)).toBeLessThan(1.5);prior=p;
      if(n%100===0){const r=arm(s,'Right');expect(p.handX+r.handX).toBeCloseTo(700);expect(p.handY).toBeCloseTo(r.handY);}
    }
  });
});

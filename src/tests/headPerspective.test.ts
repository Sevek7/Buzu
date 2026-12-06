import { describe,expect,it } from 'vitest';
import { createHeadPerspective,updateHeadPerspective,deformHeadContour,HeadContourPath,finiteAngle } from '../character/headPerspective';
import { mapPointerToHead } from '../interactions/headTargetMapping';
import { makeRestState,config } from '../character/BuzuConfig';
import { AnimationController } from '../animation/AnimationController';
import { behaviorNames } from '../character/characterTypes';
import { behaviors } from '../animation/AnimationStateMachine';
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<seconds*hz;i++)c.step(1/hz);};

describe('head perspective geometry',()=>{
  it('clamps yaw and pitch and handles invalid inputs',()=>{
    const p=createHeadPerspective();updateHeadPerspective(p,900,-900);
    expect(p.yaw).toBe(25);expect(p.pitch).toBe(-12);
    updateHeadPerspective(p,-900,900);expect(p.yaw).toBe(-25);expect(p.pitch).toBe(12);
    updateHeadPerspective(p,NaN,Infinity);expect(p.neutral).toBe(true);expect(finiteAngle(-Infinity,25)).toBe(0);
  });
  it('exactly restores approved neutral anchors, scales and contour strings',()=>{
    const p=updateHeadPerspective(createHeadPerspective(),0,0);
    expect(p.eyeLeft).toEqual({x:278,y:348,scaleX:1,scaleY:1});
    expect(p.eyeRight).toEqual({x:422,y:348,scaleX:1,scaleY:1});
    expect(p.nose).toEqual({x:350,y:388,scaleX:1,scaleY:1});
    expect(p.earRight).toEqual({x:451,y:275,scaleX:1,scaleY:1});
    const d='M350 215 C269 208 210 249 195 312 Q185 371 199 369Z',path=new HeadContourPath(d);
    expect(path.at(25,12)).not.toBe(d);expect(path.at(0,0)).toBe(d);
    expect(deformHeadContour({x:0,y:0},195,312,0,0)).toEqual({x:195,y:312});
  });
  it.each([10,25])('mirrors left/right eye and ear geometry at ±%s degrees',yaw=>{
    for(const pitch of [-12,0,12]){
      const a=updateHeadPerspective(createHeadPerspective(),yaw,pitch),b=updateHeadPerspective(createHeadPerspective(),-yaw,pitch);
      for(const pair of [[a.eyeLeft,b.eyeRight],[a.eyeRight,b.eyeLeft],[a.earLeft,b.earRight],[a.earRight,b.earLeft]]){
        expect(pair[0].x+pair[1].x).toBeCloseTo(700,9);expect(pair[0].y).toBeCloseTo(pair[1].y,9);
        expect(pair[0].scaleX).toBeCloseTo(pair[1].scaleX,9);expect(pair[0].scaleY).toBeCloseTo(pair[1].scaleY,9);
      }
    }
  });
  it('makes the near eye prominent and the far eye narrower without excessive distortion',()=>{
    const p=updateHeadPerspective(createHeadPerspective(),25,0);
    expect(p.eyeLeft.scaleX).toBeGreaterThan(1);expect(p.eyeRight.scaleX).toBeLessThan(.9);
    expect(p.eyeRight.scaleX).toBeGreaterThan(.8);expect(p.eyeRight.x-p.eyeLeft.x).toBeLessThan(144);
    expect(p.nose.x).toBeGreaterThan(375);expect(p.forelock.x).toBeLessThan(p.nose.x);
    expect(p.earRight.scaleX).toBeLessThan(p.earLeft.scaleX);
  });
  it('combines yaw/pitch by depth while keeping nose and mouth on one centerline',()=>{
    const up=updateHeadPerspective(createHeadPerspective(),25,12),down=updateHeadPerspective(createHeadPerspective(),25,-12);
    expect(up.nose.x).toBe(up.mouth.x);expect(down.nose.x).toBe(down.mouth.x);
    expect(up.eyeLeft.y).toBeLessThan(348);expect(down.eyeLeft.y).toBeGreaterThan(348);
    expect(up.eyeLeft.y).not.toBeCloseTo(up.eyeRight.y,1);
    expect(up.mouth.y-up.nose.y).toBeCloseTo(17*Math.cos(12*Math.PI/180),8);
  });
  it('keeps all supported combined poses finite with bounded feature proportions',()=>{
    const p=createHeadPerspective(),point={x:0,y:0};
    for(let yaw=-25;yaw<=25;yaw+=5)for(let pitch=-12;pitch<=12;pitch+=3){
      updateHeadPerspective(p,yaw,pitch);
      for(const key of ['eyeLeft','eyeRight','earLeft','earRight','nose','mouth','forelock'] as const){
        for(const v of Object.values(p[key]))expect(Number.isFinite(v)).toBe(true);
        expect(p[key].scaleX).toBeGreaterThan(.8);expect(p[key].scaleY).toBeGreaterThan(.9);
      }
      deformHeadContour(point,175,364,yaw,pitch);expect(Number.isFinite(point.x+point.y)).toBe(true);
    }
  });
  it('has a mirrored, smooth contour deformation field',()=>{
    const a=deformHeadContour({x:0,y:0},195,312,25,12),b=deformHeadContour({x:0,y:0},505,312,-25,12);
    expect(a.x+b.x).toBeCloseTo(700,9);expect(a.y).toBeCloseTo(b.y,9);
    const c=deformHeadContour({x:0,y:0},195,312,24.99,12);
    expect(Math.abs(a.x-c.x)).toBeLessThan(.02);
  });
});

describe('current-frame pointer mapping',()=>{
  it('maps local directions with the positive-up pitch convention',()=>{
    const s=makeRestState(),out={x:0,y:0};
    expect({...mapPointerToHead(out,590,340,s)}).toEqual({x:1,y:0});
    expect({...mapPointerToHead(out,350,100,s)}).toEqual({x:0,y:-1});
    expect({...mapPointerToHead(out,350,580,s)}).toEqual({x:0,y:1});
    expect({...mapPointerToHead(out,NaN,0,s)}).toEqual({x:0,y:0});
  });
  it('inverts translation, root rotation, body posture and expressive head roll',()=>{
    const s=makeRestState();Object.assign(s,{rootX:-62,rootY:-20,rootRotation:4,bodyX:3,bodyY:-5,bodyAngle:3,bodyFollow:1,headX:2,headY:-3,headAngle:9,headRoll:2});
    const rotate=(x:number,y:number,a:number,cx:number,cy:number)=>{const r=a*Math.PI/180;return{x:cx+(x-cx)*Math.cos(r)-(y-cy)*Math.sin(r),y:cy+(x-cx)*Math.sin(r)+(y-cy)*Math.cos(r)};};
    let p=rotate(350+240*.4,340-240*.6,11,350,427);p.x+=2;p.y-=3;
    p=rotate(p.x,p.y,4,350,560);p.x+=3;p.y-=5;
    p=rotate(p.x,p.y,4,350,605);p.x-=62;p.y-=20;
    const mapped=mapPointerToHead({x:0,y:0},p.x,p.y,s);
    expect(mapped.x).toBeCloseTo(.4,9);expect(mapped.y).toBeCloseTo(-.6,9);
  });
});

describe('head channels in the existing controller',()=>{
  it('distinguishes clamped targets from the interpolated pose',()=>{
    const c=new AnimationController(()=>{});let target=0;c.onStatus=s=>target=s.targetHeadYaw;
    c.setHeadRotation({yaw:100,pitch:-100,roll:100});expect(c.state.headYaw).toBe(0);expect(target).toBe(25);
    c.step(1/60);expect(c.state.headYaw).toBeGreaterThan(0);expect(c.state.headYaw).toBeLessThan(1);
    run(c,3);expect(c.state.headYaw).toBeCloseTo(25,3);expect(c.state.headPitch).toBeCloseTo(-12,3);expect(c.state.headRoll).toBeCloseTo(15,3);
  });
  it('keeps manual roll independent of yaw and pitch changes',()=>{
    const c=new AnimationController(()=>{});c.setHeadRotation({yaw:15,pitch:7,roll:8});run(c,3);
    c.setHeadRotation({yaw:-25,pitch:-12});run(c,3);expect(c.state.headRoll).toBeCloseTo(8,4);
    expect(c.state.headAngle).toBe(0);expect(c.state.headYaw).toBeCloseTo(-25,3);
  });
  it('responds with eyes first, head next and body last',()=>{
    const c=new AnimationController(()=>{});c.lookAt(1,0);run(c,.25);
    expect(c.state.gazeX).toBeGreaterThan(c.state.headYaw/25);
    expect(c.state.headYaw/25).toBeGreaterThan(c.state.bodyFollow/config.headTracking.bodyFollowLimit);
    run(c,4);expect(c.state.headYaw).toBeCloseTo(25,3);expect(c.state.bodyFollow).toBeLessThanOrEqual(1.4);
  });
  it('restores neutral smoothly after a head reset',()=>{
    const c=new AnimationController(()=>{});c.setHeadRotation({yaw:25,pitch:12,roll:7});run(c,3);
    c.resetHeadRotation();expect(c.state.headYaw).toBeGreaterThan(24);
    run(c,4);expect(c.state.headYaw).toBeCloseTo(0,3);expect(c.state.headPitch).toBeCloseTo(0,3);expect(c.state.headRoll).toBeCloseTo(0,3);
    c.lookAt(-1,0);run(c,3);expect(c.state.headYaw).toBeCloseTo(-25,3);
  });
  it('holds a manual pose while gaze continues, then resumes the latest target',()=>{
    const c=new AnimationController(()=>{});c.setHeadRotation({yaw:-10,pitch:5});c.lookAt(1,0);run(c,3);
    expect(c.state.headYaw).toBeCloseTo(-10,3);expect(c.state.gazeX).toBeGreaterThan(.99);
    c.setMouseHeadTracking(true);run(c,3);expect(c.state.headYaw).toBeCloseTo(25,3);
  });
  it('waits for the leave delay before returning naturally',()=>{
    const c=new AnimationController(()=>{});c.lookAt(1,0);run(c,3);c.pointerLeft();run(c,.2);
    expect(c.state.headYaw).toBeGreaterThan(24);run(c,4);expect(c.state.headYaw).toBeCloseTo(0,3);
  });
  it('suspends automatic head turning while dragged without snapping',()=>{
    const c=new AnimationController(()=>{});c.lookAt(1,-1);run(c,3);c.beginDrag();const yaw=c.state.headYaw;
    c.lookAt(-1,1);run(c,1);expect(c.state.headYaw).toBeCloseTo(yaw,3);
    c.endDrag();run(c,3);expect(c.state.headYaw).toBeCloseTo(-25,3);expect(c.state.headPitch).toBeCloseTo(-12,3);
  });
  it('suppresses automatic head/secondary motion in reduced mode, allowing deliberate manual posing',()=>{
    const c=new AnimationController(()=>{});c.setReducedMotion(true);c.lookAt(1,-1);run(c,3);
    expect(c.state.headYaw).toBe(0);expect(c.state.bodyFollow).toBe(0);expect(c.state.earFollow).toBe(0);
    c.setHeadRotation({yaw:10,pitch:5});run(c,3);expect(c.state.headYaw).toBeCloseTo(10,3);expect(c.state.bodyFollow).toBe(0);
  });
  it.each(behaviorNames)('preserves the latest yaw/pitch target through %s',name=>{
    const c=new AnimationController(()=>{});c.setHeadRotation({yaw:18,pitch:-6});c.play(name);run(c,behaviors[name].duration+2);
    expect(c.state.animation).toBe('idle');expect(c.state.headYaw).toBeCloseTo(18,3);expect(c.state.headPitch).toBeCloseTo(-6,3);
    for(const v of Object.values(c.state))if(typeof v==='number')expect(Number.isFinite(v)).toBe(true);
  });
});

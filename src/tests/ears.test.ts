import { describe, expect, it } from 'vitest';
import artwork from '../character/BuzuRenderer.vue?raw';
import { EarGeometry, EarPath, deformEarPoint } from '../character/earGeometry';
import { makeRestState, config } from '../character/BuzuConfig';
import { earBehaviorNames, behaviorNames, type EarSide } from '../character/characterTypes';
import { applySpecial } from '../animation/specialAnimations';
import { EarDynamics } from '../animation/earDynamics';
import { AnimationController } from '../animation/AnimationController';
import { AnimationStateMachine, behaviors } from '../animation/AnimationStateMachine';

const masters=Array.from(artwork.matchAll(/(?:outer|inner|rimLight|tip): '([^']+)'/g),m=>m[1]);
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<Math.round(seconds*hz);i++)c.step(1/hz);};
const flexKeys=['earUpperLeft','earUpperRight','earCurlLeft','earCurlRight','earStretchLeft','earStretchRight'] as const;

describe('approved ear artwork and continuous deformation',()=>{
  it('retains one master reflected across x=350 and six consistently deformable layers',()=>{
    expect(masters).toHaveLength(4);
    expect(artwork).toContain("const earSides = ['Left', 'Right']");
    expect(artwork).toContain('scale(-1 1)');
    expect(Array.from(artwork.matchAll(/data-ear-path=/g))).toHaveLength(6);
    for(const d of masters){const path=new EarPath(d);expect(path.at(0,0,1)).toBe(d);}
  });
  it('keeps the attachment zone fixed for all supported bends',()=>{
    for(const upper of [-8,0,8])for(const curl of [-3.5,3.5])for(const stretch of [.985,1.015]){
      for(const [x,y] of [[249,275],[251,298],[243,278]]){
        const p=deformEarPoint({x:0,y:0},x,y,upper,curl,stretch);
        expect(p.x).toBeCloseTo(x,10);expect(p.y).toBeCloseTo(y,10);
      }
    }
  });
  it('moves the upper section while preserving the curled path topology and finite coordinates',()=>{
    for(const d of masters){
      const path=new EarPath(d),commands=d.match(/[MCQLZ]/g);
      for(const upper of [-8,8])for(const curl of [-3.5,3.5])for(const stretch of [.985,1.015]){
        const result=path.at(upper,curl,stretch);
        expect(result).not.toBe(d);expect(result.match(/[MCQLZ]/g)).toEqual(commands);
        expect(result).not.toMatch(/NaN|Infinity|undefined/);
      }
      expect(path.at(0,0,1)).toBe(d);
    }
  });
  it('keeps the deformation field locally orientation-preserving throughout its limits',()=>{
    for(const upper of [-8,8])for(const curl of [-3.5,3.5])for(const stretch of [.985,1.015]){
      for(let x=100;x<=280;x+=20)for(let y=100;y<=300;y+=20){
        const a=deformEarPoint({x:0,y:0},x,y,upper,curl,stretch);
        const b=deformEarPoint({x:0,y:0},x+.01,y,upper,curl,stretch);
        const c=deformEarPoint({x:0,y:0},x,y+.01,upper,curl,stretch);
        const determinant=((b.x-a.x)*(c.y-a.y)-(c.x-a.x)*(b.y-a.y))/.0001;
        expect(determinant).toBeGreaterThan(.4);
      }
    }
  });
  it('applies the same field to every layer, mirrors signed poses and restores byte-exact paths',()=>{
    const fixture=()=>{
      const nodes=masters.map(d=>({d,writes:0,getAttribute:()=>d,setAttribute(_name:string,value:string){this.d=value;this.writes++;}}));
      const root={querySelectorAll:()=>nodes};
      return {nodes,root:root as unknown as SVGElement};
    };
    const a=fixture(),b=fixture(),left=new EarGeometry(a.root,1),right=new EarGeometry(b.root,-1);
    left.render(5,2,1.01);right.render(-5,-2,1.01);
    for(let i=0;i<masters.length;i++){
      expect(a.nodes[i].d).toBe(b.nodes[i].d);expect(a.nodes[i].d).toBe(new EarPath(masters[i]).at(5,2,1.01));
    }
    const writes=a.nodes[0].writes;left.render(5.001,2.001,1.01001);expect(a.nodes[0].writes).toBe(writes);
    left.render(0,0,1);expect(a.nodes.map(n=>n.d)).toEqual(masters);
  });
  it('sanitizes invalid geometry inputs and clamps extreme values',()=>{
    const a=deformEarPoint({x:0,y:0},120,150,Infinity,NaN,NaN);
    expect(a).toEqual({x:120,y:150});
    const b=deformEarPoint({x:0,y:0},120,150,900,-900,100);
    expect(b).toEqual(deformEarPoint({x:0,y:0},120,150,8,-3.5,1.015));
  });
});

describe('ear personalities and option ownership',()=>{
  it.each(['left','right'] as const)('curious %s ear acts independently with correct screen-side convention',side=>{
    const s=makeRestState();applySpecial(s,'curiousEar',.4,false,side);
    const selected=side==='left'?'Left':'Right',other=side==='left'?'Right':'Left';
    expect(Math.abs(s[`ear${selected}`])).toBeGreaterThan(8);
    expect(Math.abs(s[`earUpper${selected}`])).toBeGreaterThan(4);
    expect(s[`ear${other}`]).toBe(0);expect(s[`earUpper${other}`]).toBe(0);expect(s[`earCurl${other}`]).toBe(0);
    expect(Math.sign(s[`ear${selected}`])).toBe(side==='left'?1:-1);
  });
  it('wiggles both ears with different timing, then folds both gently outward',()=>{
    const a=makeRestState();applySpecial(a,'happyEarWiggle',.37,false);
    expect(Math.abs(a.earLeft)).toBeGreaterThan(1);expect(Math.abs(a.earRight)).toBeGreaterThan(1);
    expect(Math.abs(a.earLeft+a.earRight)).toBeGreaterThan(.5);
    const b=makeRestState();applySpecial(b,'shyEarFold',.45,false);
    expect(b.earLeft).toBeLessThan(-10);expect(b.earRight).toBeGreaterThan(10);
    expect(b.earUpperLeft).toBeLessThan(-5);expect(b.earUpperRight).toBeGreaterThan(5);
    expect(b.earStretchLeft).toBeGreaterThan(.99);
  });
  it.each(earBehaviorNames)('%s changes only ear channels and has smooth neutral endpoints',name=>{
    const rest=makeRestState();
    for(const side of ['left','right'] as EarSide[])for(let n=0;n<=100;n++){
      const s=makeRestState();applySpecial(s,name,n/100,false,side);
      for(const key of Object.keys(rest) as (keyof typeof rest)[])if(!key.startsWith('ear'))expect(s[key]).toBe(rest[key]);
      expect(Math.abs(s.earLeft)).toBeLessThanOrEqual(12);expect(Math.abs(s.earRight)).toBeLessThanOrEqual(12);
      if(n===0||n===100)for(const key of flexKeys)expect(s[key]).toBeCloseTo(rest[key],8);
    }
  });
  it('keeps the selected side attached to queued requests and clears it on interruption/reset',()=>{
    const m=new AnimationStateMachine();m.play('happyBounce');m.play('curiousEar',{side:'right'});
    m.update(behaviors.happyBounce.duration);expect(m.current).toBe('curiousEar');expect(m.side).toBe('right');
    m.play('surprisedPop');expect(m.side).toBe('left');expect(m.queued).toBeNull();
    m.reset();expect(m.side).toBe('left');
  });
  it('does not replace a queued side when a lower-priority request is ignored',()=>{
    const m=new AnimationStateMachine();m.play('surprisedPop');m.play('happyEarWiggle',{side:'right'});m.play('curiousEar',{side:'left'});
    m.update(behaviors.surprisedPop.duration);expect(m.current).toBe('happyEarWiggle');expect(m.side).toBe('right');
  });
});

describe('flexible ears in the existing simulation',()=>{
  it('lets the base lead the upper section and the curl follow more softly',()=>{
    const d=new EarDynamics(),s=makeRestState();s.earLeft=8;s.earUpperLeft=5;s.earCurlLeft=2;
    d.apply(s,1/60);
    expect(s.earUpperLeft/5).toBeGreaterThan(0);expect(s.earUpperLeft/5).toBeLessThan(.1);
    expect(s.earCurlLeft/2).toBeLessThan(s.earUpperLeft/5);
    expect(s.earUpperRight).toBe(0);expect(s.earCurlRight).toBe(0);
  });
  it.each(earBehaviorNames)('%s stays finite through yaw/pitch extremes and returns to the live head target',name=>{
    for(const yaw of [-25,25])for(const pitch of [-12,12]){
      const c=new AnimationController(()=>{});c.setHeadRotation({yaw,pitch});run(c,3);
      c.play(name,{side:'right'});run(c,behaviors[name].duration+2);
      expect(c.state.animation).toBe('idle');expect(c.state.headYaw).toBeCloseTo(yaw,3);expect(c.state.headPitch).toBeCloseTo(pitch,3);
      for(const key of flexKeys)expect(Number.isFinite(c.state[key])).toBe(true);
      expect(Math.abs(c.state.earUpperLeft)).toBeLessThan(config.ears.upperLimit);
    }
  });
  it('blends interruptions smoothly, freezes on pause and resets all secondary springs',()=>{
    const c=new AnimationController(()=>{});c.play('shyEarFold');run(c,.7);
    const before={...c.state};c.play('surprisedPop');expect(c.state).toEqual(before);c.step(1/60);
    expect(Math.abs(c.state.earLeft-before.earLeft)).toBeLessThan(2);
    c.pause();const paused={...c.state};run(c,1);expect(c.state).toEqual(paused);
    c.reset();expect(c.state).toEqual(makeRestState());c.resume();c.step(1/60);
    expect(c.state.earUpperLeft).toBe(0);expect(c.state.earCurlLeft).toBe(0);expect(c.state.earStretchLeft).toBe(1);
  });
  it('safely cancels an ear action on drag and preserves the current head pose',()=>{
    const c=new AnimationController(()=>{});c.setHeadRotation({yaw:25,pitch:12});run(c,3);
    c.play('shyEarFold');run(c,.6);const base=c.state.earLeft;c.beginDrag();
    expect(c.machine.current).toBe('idle');expect(c.state.earLeft).toBe(base);expect(c.play('curiousEar')).toBe(false);
    c.dragTo(50,-40);run(c,.5);c.endDrag();run(c,2);
    expect(c.state.headYaw).toBeCloseTo(25,3);expect(c.state.headPitch).toBeCloseTo(12,3);
  });
  it('preserves idle twitch inputs and suppresses ear motion in reduced mode',()=>{
    const c=new AnimationController(()=>{});run(c,7.65);expect(Math.abs(c.state.earUpperLeft)).toBeGreaterThan(.1);
    c.setReducedMotion(true);run(c,2);
    for(const name of earBehaviorNames){c.idlePose();c.play(name,{side:'right'});run(c,.6);
      for(const key of flexKeys)expect(c.state[key]).toBeCloseTo(makeRestState()[key],6);
      expect(c.state.earLeft).toBeCloseTo(0,6);expect(c.state.earTipRight).toBeCloseTo(0,6);
    }
  });
  it('is stable at 30 and 120 FPS without an additional animation loop',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.play('shyEarFold');b.play('shyEarFold');run(a,.9,30);run(b,.9,120);
    expect(Math.abs(a.state.earUpperLeft-b.state.earUpperLeft)).toBeLessThan(.15);
    expect(Math.abs(a.state.earCurlLeft-b.state.earCurlLeft)).toBeLessThan(.15);
  });
  it.each(behaviorNames)('retains valid flexible ears during existing/new %s motion and blinking',name=>{
    const c=new AnimationController(()=>{});c.lookAt(1,-1);c.play(name);
    for(let i=0;i<180;i++){
      c.step(1/60);for(const key of flexKeys)expect(Number.isFinite(c.state[key])).toBe(true);
      expect(Math.abs(c.state.earUpperLeft)).toBeLessThanOrEqual(8);
      expect(Math.abs(c.state.earCurlRight)).toBeLessThanOrEqual(3.5);
      expect(c.state.eyeOpen).toBeGreaterThanOrEqual(0);
    }
  });
});

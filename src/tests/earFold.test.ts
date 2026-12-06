import { describe,expect,it } from 'vitest';
import artwork from '../character/BuzuRenderer.vue?raw';
import { clampFold, deriveEarFoldPoint, mixEarFoldPoint } from '../character/earFoldGeometry';
import { deformEarPoint, EarPath, EarGeometry } from '../character/earGeometry';
import { makeRestState } from '../character/BuzuConfig';
import { AnimationController, type AnimationStatus } from '../animation/AnimationController';
import { AnimationStateMachine, behaviors } from '../animation/AnimationStateMachine';
import { applySpecial } from '../animation/specialAnimations';
import { behaviorNames, earBehaviorNames, type EarFoldTarget } from '../character/characterTypes';

const masters=Array.from(artwork.matchAll(/(?:outer|inner|rimLight|tip): '([^']+)'/g),m=>m[1]);
const run=(c:AnimationController,seconds:number,hz=60)=>{for(let i=0;i<Math.round(seconds*hz);i++)c.step(1/hz);};
function contour(d:string,steps=16){
  const tokens=d.match(/[MCQLZ]|[-+]?(?:\d*\.\d+|\d+)/g)!;
  const points:Array<{x:number;y:number}>=[];let index=0,x=0,y=0;
  while(index<tokens.length){
    const command=tokens[index++];
    if(command==='M'||command==='L'){x=Number(tokens[index++]);y=Number(tokens[index++]);points.push({x,y});}
    else if(command==='C'){
      const ax=x,ay=y,bx=Number(tokens[index++]),by=Number(tokens[index++]),cx=Number(tokens[index++]),cy=Number(tokens[index++]);x=Number(tokens[index++]);y=Number(tokens[index++]);
      for(let n=1;n<=steps;n++){const t=n/steps,u=1-t;points.push({x:u*u*u*ax+3*u*u*t*bx+3*u*t*t*cx+t*t*t*x,y:u*u*u*ay+3*u*u*t*by+3*u*t*t*cy+t*t*t*y});}
    }else if(command==='Z')points.push({...points[0]});else throw new Error(`Unexpected test path command ${command}`);
  }
  return points;
}
function inside(x:number,y:number,polygon:ReturnType<typeof contour>){let hit=false;for(let i=0,j=polygon.length-1;i<polygon.length;j=i++){
  const a=polygon[i],b=polygon[j];if((a.y>y)!==(b.y>y)&&x<(b.x-a.x)*(y-a.y)/(b.y-a.y)+a.x)hit=!hit;
}return hit;}
function crossings(points:ReturnType<typeof contour>){
  const cross=(a:typeof points[number],b:typeof a,c:typeof a)=>(b.x-a.x)*(c.y-a.y)-(b.y-a.y)*(c.x-a.x);
  for(let i=0;i<points.length-1;i++)for(let j=i+2;j<points.length-1;j++){
    if(i===0&&j===points.length-2)continue;
    const a=points[i],b=points[i+1],c=points[j],d=points[j+1];
    if(cross(a,b,c)*cross(a,b,d)<-1e-8&&cross(c,d,a)*cross(c,d,b)<-1e-8)return true;
  }return false;
}
function point(x:number,y:number,fold:number,tip=fold,inner=false,upper=0,curl=0){
  const b=deriveEarFoldPoint({x:0,y:0},x,y,.5,inner),c=deriveEarFoldPoint({x:0,y:0},x,y,1,inner);
  const p=mixEarFoldPoint({x:0,y:0},x,y,b.x,b.y,c.x,c.y,fold,tip);
  return deformEarPoint(p,p.x,p.y,upper,curl,1);
}

describe('compatible forward-fold key shapes',()=>{
  it('clamps fold amounts and sanitizes nonfinite inputs',()=>{
    expect([clampFold(-1),clampFold(2),clampFold(NaN),clampFold(Infinity)]).toEqual([0,1,0,0]);
    for(const d of masters)expect(new EarPath(d).at(0,0,1,NaN,Infinity)).toBe(d);
  });
  it('restores every approved path exactly at zero after both fold key poses',()=>{
    for(const d of masters){const path=new EarPath(d);expect(path.at(0,0,1,.5)).not.toBe(d);expect(path.at(0,0,1,1)).not.toBe(d);expect(path.at(0,0,1,0)).toBe(d);}
  });
  it('keeps path commands and point correspondence unchanged across A/B/C',()=>{
    for(const d of masters)for(const fold of [0,.1,.499,.5,.501,.9,1]){
      const result=new EarPath(d).at(0,0,1,fold);
      expect(result.match(/[MCQLZ]/g)).toEqual(d.match(/[MCQLZ]/g));
      expect(result.match(/[-+]?(?:\d*\.\d+|\d+)/g)!.length).toBe(d.match(/[-+]?(?:\d*\.\d+|\d+)/g)!.length);
      expect(result).not.toMatch(/NaN|Infinity|undefined/);
    }
  });
  it('matches the derived soft and deep key points and is smooth across 50%',()=>{
    for(const [x,y] of [[169,100],[120,160],[255,211]]){
      const b=deriveEarFoldPoint({x:0,y:0},x,y,.5),c=deriveEarFoldPoint({x:0,y:0},x,y,1);
      expect(point(x,y,.5)).toEqual(b);expect(point(x,y,1)).toEqual(c);
      const before=point(x,y,.4999),after=point(x,y,.5001);
      expect(Math.hypot(after.x-before.x,after.y-before.y)).toBeLessThan(.001);
    }
  });
  it('fixes the attachment while moving the upper ear inward and downward',()=>{
    for(const fold of [0,.5,1])for(const [x,y] of [[249,275],[251,298],[243,278]])expect(point(x,y,fold)).toEqual({x,y});
    const top=point(169,100,1);expect(top.x).toBeGreaterThan(190);expect(top.y).toBeGreaterThan(145);
    // Curl opening retains its local height instead of becoming a thin flattened slit.
    const a=point(120,145,1),b=point(120,180,1);expect(b.y-a.y).toBeGreaterThan(33);
  });
  it('progressively reduces the pink surface area while keeping it anchored',()=>{
    const a=point(168,153,0,0,true),b=point(168,153,.5,.5,true),c=point(168,153,1,1,true);
    expect(b.x).toBeGreaterThan(a.x);expect(c.x).toBeGreaterThan(b.x);expect(c.y).toBeGreaterThan(b.y);
    expect(point(243,278,1,1,true)).toEqual({x:243,y:278});
  });
  it('preserves material-region orientation through fold/tip lag and existing flex extremes',()=>{
    let minimum={value:Infinity,x:0,y:0,fold:0,lag:0,inner:false,upper:0};
    const polygons=[contour(masters[0]),contour(masters[1])];
    for(const fold of [0,.25,.5,.75,1])for(const lag of [-.18,0,.18])for(const inner of [false,true])for(const upper of [-8,8]){
      for(let x=100;x<=280;x+=15)for(let y=105;y<=300;y+=15){
        if(!inside(x,y,polygons[inner?1:0]))continue;
        const a=point(x,y,fold,fold+lag,inner,upper,upper>0?3.5:-3.5);
        const b=point(x+.01,y,fold,fold+lag,inner,upper,upper>0?3.5:-3.5);
        const c=point(x,y+.01,fold,fold+lag,inner,upper,upper>0?3.5:-3.5);
        const jacobian=((b.x-a.x)*(c.y-a.y)-(c.x-a.x)*(b.y-a.y))/.0001;
        if(jacobian<minimum.value)minimum={value:jacobian,x,y,fold,lag,inner,upper};
      }
    }
    expect(minimum.value,JSON.stringify(minimum)).toBeGreaterThan(.02);
  });
  it('uses an invisible-at-rest clipped fold surface with the existing palette',()=>{
    expect(artwork).toContain('data-ear-fold-surface opacity="0"');
    expect(artwork).toContain('clipPathUnits="userSpaceOnUse"');
    expect(artwork).toContain('data-ear-fold-path="clip" :d="earArtwork.outer"');
    expect(artwork).toContain('data-ear-fold-path="surface"');
  });
  it('keeps sampled outer, inner and curl contours free of self-intersections',()=>{
    for(let index=0;index<masters.length;index++)for(const fold of [0,.25,.5,.75,1])for(const lag of [-.18,0,.18])for(const upper of [-8,0,8]){
      const path=new EarPath(masters[index],index===1).at(upper,upper>0?3.5:-3.5,1,fold,fold+lag);
      expect(crossings(contour(path)),JSON.stringify({index,fold,lag,upper})).toBe(false);
    }
  });
  it('retains substantial projected ear volume in both folded key poses',()=>{
    const area=(d:string)=>{const points=contour(d,32);let sum=0;for(let i=1;i<points.length;i++)sum+=points[i-1].x*points[i].y-points[i].x*points[i-1].y;return Math.abs(sum)/2;};
    const path=new EarPath(masters[0]),a=area(masters[0]),b=area(path.at(0,0,1,.5)),c=area(path.at(0,0,1,1));
    expect(b/a).toBeGreaterThan(.7);expect(c/a).toBeGreaterThan(.5);expect(c).toBeLessThan(b);expect(b).toBeLessThan(a);
  });
  it('updates the fold-over surface and matching clip with the same morph and hides it exactly at rest',()=>{
    const node=(d:string,role:string)=>({values:new Map([['d',d],['role',role]]),getAttribute(name:string){return name==='data-ear-path'?this.values.get('role')??null:this.values.get(name)??null;},setAttribute(name:string,value:string){this.values.set(name,value);}});
    const outer=node(masters[0],'outer'),inner=node(masters[1],'inner'),clip=node(masters[0],'clip'),surface=node('M150 133 C177 117 213 136 245 164 L150 144Z','surface');
    const layer=node('','layer');
    const root={querySelector:()=>layer,querySelectorAll:(selector:string)=>selector==='[data-ear-path]'?[outer,inner]:[clip,surface]} as unknown as SVGElement;
    const geometry=new EarGeometry(root,1);geometry.render(0,0,1,1,1);
    expect(clip.getAttribute('d')).toBe(outer.getAttribute('d'));expect(layer.getAttribute('opacity')).toBe('0.8');
    expect(inner.getAttribute('d')).toBe(new EarPath(masters[1],true).at(0,0,1,1,1));
    geometry.render(0,0,1,0,0);expect(layer.getAttribute('opacity')).toBe('0');expect(outer.getAttribute('d')).toBe(masters[0]);
  });
  it('mirrors the same local fold on each side and preserves the legacy zero-fold deformation',()=>{
    const fixture=()=>{const nodes=masters.map(d=>({d,getAttribute:()=>d,setAttribute(_n:string,value:string){this.d=value;}}));return{nodes,root:{querySelectorAll:()=>nodes} as unknown as SVGElement};};
    const a=fixture(),b=fixture(),left=new EarGeometry(a.root,1),right=new EarGeometry(b.root,-1);
    left.render(3,1,1,.5,.5);right.render(-3,-1,1,.5,.5);expect(a.nodes.map(n=>n.d)).toEqual(b.nodes.map(n=>n.d));
    left.render(3,1,1,0,0);for(let i=0;i<masters.length;i++)expect(a.nodes[i].d).toBe(new EarPath(masters[i]).at(3,1,1));
  });
});

describe('independent fold control and soft curl demonstration',()=>{
  it.each(['left','right'] as const)('manually folds %s independently and holds it through existing actions',side=>{
    const c=new AnimationController(()=>{});c.setEarFold(side,.5);run(c,3);
    const selected=side==='left'?'Left':'Right',other=side==='left'?'Right':'Left';
    expect(c.state[`earFold${selected}`]).toBeCloseTo(.5,5);expect(c.state[`earFold${other}`]).toBe(0);
    c.play('happyEarWiggle');run(c,.6);expect(c.state[`earFold${selected}`]).toBeCloseTo(.5,5);
  });
  it('clamps API input, distinguishes requested/current values and ignores an invalid side',()=>{
    const c=new AnimationController(()=>{});let status:AnimationStatus|undefined;c.onStatus=value=>status=value;
    c.setEarFold('both',100);expect(status!.targetEarFoldLeft).toBe(1);expect(status!.earFoldLeft).toBe(0);
    run(c,3);expect(c.state.earFoldLeft).toBeCloseTo(1,5);
    c.setEarFold('left',NaN);c.setEarFold('right',-1);run(c,3);expect(c.state.earFoldLeft).toBeCloseTo(0,5);expect(c.state.earFoldRight).toBeCloseTo(0,5);
    c.setEarFold('wrong' as EarFoldTarget,1);run(c,.2);expect(c.state.earFoldLeft).toBeCloseTo(0,5);
  });
  it('synchronizes both ears from rest and delays tips behind the upper fold',()=>{
    const c=new AnimationController(()=>{});c.setEarFold('both',.8);run(c,.2);
    expect(c.state.earFoldLeft).toBe(c.state.earFoldRight);expect(c.state.earFoldTipLeft).toBe(c.state.earFoldTipRight);
    expect(c.state.earFoldTipLeft).toBeLessThan(c.state.earFoldLeft);expect(c.state.earFoldLeft).toBeLessThan(.8);
    run(c,3);expect(c.state.earFoldTipLeft).toBeCloseTo(.8,5);
  });
  it('smoothly resets folds without changing head targets, and global Reset clears springs exactly',()=>{
    const c=new AnimationController(()=>{});c.setHeadRotation({yaw:25,pitch:12});c.setEarFold('both',1);run(c,3);
    c.resetEarFold();expect(c.state.earFoldLeft).toBeGreaterThan(.99);run(c,3);
    expect(c.state.earFoldLeft).toBeCloseTo(0,5);expect(c.state.headYaw).toBeCloseTo(25,4);
    c.setEarFold('both',1);run(c,.4);c.reset();expect(c.state).toEqual(makeRestState());c.step(1/60);expect(c.state.earFoldTipLeft).toBe(0);
  });
  it.each(['left','right','both'] as const)('plays Soft Ear Curl for %s and returns to the live baseline',side=>{
    const c=new AnimationController(()=>{});c.setEarFold('both',.3);run(c,2);c.play('softEarCurl',{side});run(c,.75);
    if(side!=='right')expect(c.state.earFoldLeft).toBeGreaterThan(.7);else expect(c.state.earFoldLeft).toBeCloseTo(.3,4);
    if(side!=='left')expect(c.state.earFoldRight).toBeGreaterThan(.7);else expect(c.state.earFoldRight).toBeCloseTo(.3,4);
    run(c,3);expect(c.machine.current).toBe('idle');if(side!=='right')expect(c.state.earFoldLeft).toBeCloseTo(0,4);if(side!=='left')expect(c.state.earFoldRight).toBeCloseTo(0,4);
  });
  it('retains a both-ear queued target and releases manual control only on actual demo start',()=>{
    const c=new AnimationController(()=>{});c.setEarFold('both',.4);c.play('surprisedPop');c.play('softEarCurl',{side:'both'});run(c,1);
    expect(c.state.earFoldLeft).toBeCloseTo(.4,3);run(c,1.4);expect(c.machine.current).toBe('softEarCurl');expect(c.state.earFoldLeft).toBeGreaterThan(.7);
    const m=new AnimationStateMachine();m.play('curiousEar',{side:'both'});expect(m.side).toBe('left');
  });
  it('lets manual input take priority and resets only the fold channel of an active ear action',()=>{
    const c=new AnimationController(()=>{});c.play('softEarCurl',{side:'both'});run(c,.5);c.setEarFold('left',.2);run(c,.3);
    expect(c.state.earFoldLeft).toBeLessThan(.4);expect(c.state.earFoldRight).toBeGreaterThan(.7);
    c.resetEarFold();expect(c.machine.current).toBe('softEarCurl');run(c,3);expect(c.state.earFoldRight).toBeCloseTo(0,4);
  });
  it('keeps base gestures and queued requests when resetting fold, then restores automatic folding on the next action',()=>{
    const c=new AnimationController(()=>{});c.play('shyEarFold');run(c,.6);const base=c.state.earLeft;c.play('happyEarWiggle');c.resetEarFold();
    expect(c.machine.current).toBe('shyEarFold');expect(c.machine.queued).toBe('happyEarWiggle');expect(c.state.earLeft).toBe(base);
    run(c,1.4);expect(c.machine.current).toBe('happyEarWiggle');run(c,.4);expect(c.state.earFoldLeft+c.state.earFoldRight).toBeGreaterThan(.005);
  });
  it('supports interruption, pause and drag without snapping or clearing manual folds',()=>{
    const c=new AnimationController(()=>{});c.play('softEarCurl',{side:'both'});run(c,.6);const before=c.state.earFoldLeft;
    c.play('surprisedPop');expect(c.state.earFoldLeft).toBe(before);c.step(1/60);expect(Math.abs(c.state.earFoldLeft-before)).toBeLessThan(.05);
    c.pause();const pose={...c.state};run(c,.3);expect(c.state).toEqual(pose);c.resume();
    c.setEarFold('left',.5);c.beginDrag();c.dragTo(40,-30);run(c,1);c.endDrag();run(c,1);expect(c.state.earFoldLeft).toBeCloseTo(.5,4);
  });
  it('suppresses automatic fold in reduced mode while preserving deliberate manual posing',()=>{
    for(const name of [...earBehaviorNames,'softEarCurl'] as const){const c=new AnimationController(()=>{});c.setReducedMotion(true);c.play(name,{side:'both'});run(c,.7);expect(c.state.earFoldLeft).toBe(0);expect(c.state.earFoldRight).toBe(0);}
    const c=new AnimationController(()=>{});c.setReducedMotion(true);c.setEarFold('both',.5);run(c,4);expect(c.state.earFoldLeft).toBeCloseTo(.5,5);expect(c.state.earUpperLeft).toBe(0);
  });
  it('adds bounded folds to Phase 03 actions without replacing their original base/tip targets',()=>{
    for(const name of earBehaviorNames){const s=makeRestState();applySpecial(s,name,.4,false,'left');expect(s.earFoldLeft).toBeGreaterThan(0);expect(s.earFoldLeft).toBeLessThanOrEqual(.5);expect(Math.abs(s.earLeft)).toBeGreaterThan(0);}
    for(const side of ['left','right','both'] as const)for(const p of [0,1]){const s=makeRestState();applySpecial(s,'softEarCurl',p,false,side);expect(s.earFoldLeft).toBe(0);expect(s.earFoldRight).toBe(0);}
  });
  it('keeps folds stable across frame rates',()=>{
    const a=new AnimationController(()=>{}),b=new AnimationController(()=>{});a.setEarFold('both',1);b.setEarFold('both',1);run(a,.6,30);run(b,.6,120);
    expect(Math.abs(a.state.earFoldLeft-b.state.earFoldLeft)).toBeLessThan(.01);expect(Math.abs(a.state.earFoldTipLeft-b.state.earFoldTipLeft)).toBeLessThan(.02);
  });
  it.each(behaviorNames)('preserves head yaw/pitch, manual fold and finite channels through %s',name=>{
    for(const yaw of [-25,25])for(const pitch of [-12,12]){
      const c=new AnimationController(()=>{});c.setHeadRotation({yaw,pitch});c.play(name,{side:'right'});c.setEarFold('left',.5);run(c,behaviors[name].duration+2);
      expect(c.state.headYaw).toBeCloseTo(yaw,3);expect(c.state.headPitch).toBeCloseTo(pitch,3);expect(c.state.earFoldLeft).toBeCloseTo(.5,4);
      for(const value of Object.values(c.state))if(typeof value==='number')expect(Number.isFinite(value)).toBe(true);
    }
  });
});

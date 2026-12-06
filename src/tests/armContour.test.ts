import {describe,expect,it} from 'vitest';
import {makeRestState} from '../character/BuzuConfig';
import {resolveArm,type ResolvedArm} from '../character/limbPose';
import {softArmContour,pawProfile} from '../character/limbGeometry';
import {applySpecial} from '../animation/specialAnimations';
import {behaviorNames,type CharacterState} from '../character/characterTypes';
import {resolvePaw,pawPoses,pawPoseNames,type PawAppearance} from '../character/pawGeometry';
import {handStyleNames,resolveStyleArm,handContour,shortArmLimit,parseHandStyle} from '../character/handStyles';
import {AnimationController} from '../animation/AnimationController';

type Point=readonly[number,number];
const pose=(s:CharacterState,side:'Left'|'Right')=>resolveArm({shoulderX:0,shoulderY:0,handX:0,handY:0,handAngle:0,bend:0},s,side);
const contour=(p:ResolvedArm,appearance:PawAppearance=pawPoses.neutral)=>softArmContour({fill:'',outline:'',highlight:''},p.shoulderX,p.shoulderY,p.handX,p.handY,p.handAngle,p.bend,appearance);
/** Sample the rendered absolute M/C/A/Z contour, using its known paw/root arc centers. */
function samples(p:ResolvedArm,appearance:PawAppearance=pawPoses.neutral,fill=contour(p,appearance).fill):Point[]{
  const tokens=fill.match(/[MCAZ]|[-+]?\d*\.?\d+(?:e[-+]?\d+)?/gi)!;
  let i=0;const points:Point[]=[];const number=()=>Number(tokens[i++]);
  while(i<tokens.length){
    const command=tokens[i++];
    if(command==='M')points.push([number(),number()]);
    else if(command==='C'){
      const a=points[points.length-1],b:Point=[number(),number()],c:Point=[number(),number()],d:Point=[number(),number()];
      for(let n=1;n<=16;n++){const t=n/16,u=1-t;points.push([u**3*a[0]+3*u*u*t*b[0]+3*u*t*t*c[0]+t**3*d[0],u**3*a[1]+3*u*u*t*b[1]+3*u*t*t*c[1]+t**3*d[1]]);}
    }else if(command==='A'){
      const rx=number(),ry=number(),angle=number()*Math.PI/180,large=number(),sweep=number(),end:Point=[number(),number()];
      const start=points[points.length-1],cx=p.shoulderX,cy=p.shoulderY;
      const theta=(v:Point)=>Math.atan2((-(v[0]-cx)*Math.sin(angle)+(v[1]-cy)*Math.cos(angle))/ry,((v[0]-cx)*Math.cos(angle)+(v[1]-cy)*Math.sin(angle))/rx);
      const a=theta(start),b=theta(end),tau=Math.PI*2;let delta=(b-a+tau)%tau;
      if(!sweep)delta-=tau;
      expect((Math.abs(delta)>Math.PI+1e-6)?1:0).toBe(Math.abs(Math.abs(delta)-Math.PI)<1e-6?0:large);
      for(let n=1;n<=32;n++){const t=a+delta*n/32,x=rx*Math.cos(t),y=ry*Math.sin(t);points.push([cx+x*Math.cos(angle)-y*Math.sin(angle),cy+x*Math.sin(angle)+y*Math.cos(angle)]);}
    }else if(command==='Z'){
      const last=points[points.length-1],first=points[0];if(Math.hypot(last[0]-first[0],last[1]-first[1])>1e-6)points.push(first);
    }else throw Error('Unsupported contour command '+command);
  }
  return points;
}
const bounds=(v:Point[])=>({left:Math.min(...v.map(p=>p[0])),right:Math.max(...v.map(p=>p[0])),top:Math.min(...v.map(p=>p[1])),bottom:Math.max(...v.map(p=>p[1]))});
const cross=(a:Point,b:Point,c:Point)=>(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
const distanceToEdge=(p:Point,a:Point,b:Point)=>{const dx=b[0]-a[0],dy=b[1]-a[1],t=Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/Math.max(1e-9,dx*dx+dy*dy)));return Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy);};
function simple(points:Point[]):boolean{
  for(let a=0;a<points.length-1;a++)for(let b=a+2;b<points.length-1;b++){
    if(a===0&&b===points.length-2)continue;
    if(cross(points[a],points[a+1],points[b])*cross(points[a],points[a+1],points[b+1])<-.00001&&cross(points[b],points[b+1],points[a])*cross(points[b],points[b+1],points[a+1])<-.00001)return false;
  }
  return true;
}

describe('cat paw silhouette and tapered arm',()=>{
  it('has full rounded volume at rest, without a neck tab or shoulder closure',()=>{
    for(const side of ['Left','Right'] as const){
      const p=pose(makeRestState(),side),path=contour(p),v=samples(p),b=bounds(v);
      expect(path.fill).not.toMatch(/[LQA]/);expect(path.outline).toBe(path.fill);
      expect(b.right-b.left).toBeGreaterThan(54);expect(b.bottom-b.top).toBeGreaterThan(55);
      let area=0;for(let n=0;n<v.length-1;n++)area+=v[n][0]*v[n+1][1]-v[n+1][0]*v[n][1];
      expect(Math.abs(area/2)).toBeGreaterThan(2350);expect(Math.abs(area/2)).toBeLessThan(2700);
    }
  });
  it('mirrors the neutral silhouette and contains the shoulder inside each plush paw',()=>{
    const l=pose(makeRestState(),'Left'),r=pose(makeRestState(),'Right'),lb=bounds(samples(l)),rb=bounds(samples(r));
    expect(lb.left+rb.right).toBeCloseTo(700,4);expect(lb.top).toBeCloseTo(rb.top,4);expect(lb.bottom).toBeCloseTo(rb.bottom,4);
    for(const p of [l,r]){
      const angle=p.handAngle*Math.PI/180,dx=p.shoulderX-p.handX,dy=p.shoulderY-p.handY;
      const x=dx*Math.cos(angle)+dy*Math.sin(angle),y=-dx*Math.sin(angle)+dy*Math.cos(angle);
      expect((x/28)**2+(y/28)**2).toBeLessThan(.5);
    }
  });
  it('grows a continuous neck without a sudden silhouette jump when extending from rest',()=>{
    let previous:Point[]|undefined;
    for(let n=0;n<=40;n++){
      const s=makeRestState();s.armReachLeft=n/200;const v=samples(pose(s,'Left'));
      if(previous){const other=previous;const gap=Math.max(...v.map(a=>Math.min(...other.slice(1).map((b,i)=>distanceToEdge(a,other[i],b)))));expect(gap).toBeLessThan(1);}
      expect(simple(v)).toBe(true);previous=v;
    }
  });
  it('keeps the contour simple at combined manual bend, wrist and shoulder limits',()=>{
    for(const side of ['Left','Right'] as const)for(const shoulder of [-65,0,65])for(const reach of [0,.5,1])for(const wrist of [-35,35])for(const bend of [-1,1]){
      const s=makeRestState();s[`armShoulder${side}`]=shoulder;s[`armReach${side}`]=reach;s[`armHand${side}`]=wrist;s[`armBend${side}`]=bend;
      expect(simple(samples(pose(s,side))),`${side}, shoulder ${shoulder}, reach ${reach}, wrist ${wrist}, bend ${bend}`).toBe(true);
    }
  });
  it.each(pawPoseNames)('%s stays rounded and connected at manual limits',name=>{
    for(const side of ['Left','Right'] as const)for(const reach of [0,.5,1])for(const rotation of [-65,0,65])for(const wrist of [-35,35]){
      const s=makeRestState();s[`armReach${side}`]=reach;s[`armShoulder${side}`]=rotation;s[`armHand${side}`]=wrist;
      expect(simple(samples(pose(s,side),pawPoses[name]))).toBe(true);
    }
  });
  it.each(behaviorNames)('%s keeps one clean arm silhouette through sampled poses and recovery',name=>{
    for(const side of ['Left','Right'] as const)for(let n=0;n<=10;n++){
      const s=makeRestState();applySpecial(s,name,n/10,false,side==='Left'?'left':'right');
      expect(simple(samples(pose(s,side),resolvePaw({...pawPoses.neutral},s,side))),`${side} at ${n/10}`).toBe(true);
    }
  });
});

describe('three selectable hand designs',()=>{
  it('keeps the standalone paw outline tangent-continuous at every join, including its closure',()=>{
    for(const side of ['Left','Right'] as const)for(const paw of Object.values(pawPoses)){
      const s=makeRestState(),p=resolveStyleArm({...pose(s,side)},s,side,'paws-only');
      const fill=handContour({fill:'',outline:'',highlight:''},p,paw,s,side,'paws-only').fill;
      const numbers=fill.match(/[-+]?\d*\.?\d+/g)!.map(Number),curves:number[][]=[];
      for(let i=2;i<numbers.length;i+=6)curves.push(numbers.slice(i,i+6));
      for(let i=0;i<curves.length;i++){
        const a=curves[i],b=curves[(i+1)%curves.length];
        const incoming=[a[4]-a[2],a[5]-a[3]],outgoing=[b[0]-a[4],b[1]-a[5]];
        const lengths=Math.hypot(...incoming)*Math.hypot(...outgoing);
        expect(lengths).toBeGreaterThan(0);
        expect(Math.abs(incoming[0]*outgoing[1]-incoming[1]*outgoing[0])/lengths).toBeLessThan(.002);
        expect(incoming[0]*outgoing[0]+incoming[1]*outgoing[1]).toBeGreaterThan(0);
      }
    }
  });
  it.each(handStyleNames)('%s makes two gentle clap contacts with its actual artwork width',style=>{
    const c=new AnimationController(()=>{});c.play('littleClap');let wasContact=false,contacts=0,minGap=Infinity;
    for(let n=0;n<120;n++){
      c.step(1/60);const box=(side:'Left'|'Right')=>{const p=resolveStyleArm({...pose(c.state,side)},c.state,side,style),paw=resolvePaw({...pawPoses.neutral},c.state,side);return bounds(samples(p,paw,handContour({fill:'',outline:'',highlight:''},p,paw,c.state,side,style).fill));};
      const gap=box('Right').left-box('Left').right,contact=gap<1.2;
      minGap=Math.min(minGap,gap);
      if(contact&&!wasContact)contacts++;wasContact=contact;expect(gap).toBeGreaterThan(-2);
    }
    expect(contacts,`minimum artwork gap: ${minGap}`).toBe(2);
  });
  it('validates shareable design names and defaults to the selected standalone paws',()=>{
    for(const name of handStyleNames)expect(parseHandStyle(name)).toBe(name);
    expect(parseHandStyle(null)).toBe('paws-only');expect(parseHandStyle('unknown')).toBe('paws-only');
  });
  it('raises the shoulder, angles the arm outward and bounds the actual extension',()=>{
    for(const side of ['Left','Right'] as const)for(const name of behaviorNames)for(const progress of [0,.25,.5,.75,1]){
      const s=makeRestState();applySpecial(s,name,progress,false);
      const p=resolveStyleArm({...pose(s,side)},s,side,'short-arms');
      expect(Math.hypot(p.handX-p.shoulderX,p.handY-p.shoulderY)).toBeLessThanOrEqual(shortArmLimit+.001);
      expect(p.shoulderY).toBeCloseTo(600+(476-600)*s.bodyScaleY);
    }
  });
  it('draws no arm surface at any reach for either standalone-hand version',()=>{
    for(const style of ['paws-only','toon-gloves'] as const)for(const side of ['Left','Right'] as const)for(const reach of [0,.5,1]){
      const s=makeRestState();s[`armReach${side}`]=reach;const p=resolveStyleArm({...pose(s,side)},s,side,style),paw=resolvePaw({...pawPoses.neutral},s,side);
      const path=handContour({fill:'',outline:'',highlight:''},p,paw,s,side,style);
      expect(p.shoulderX).toBe(p.handX);expect(p.shoulderY).toBe(p.handY);
      expect(path.fill).not.toMatch(/[ALQ]/);expect(path.fill.match(/M/g)).toHaveLength(1);expect(path.fill).toBe(path.outline);
    }
  });
  for(const style of handStyleNames)it.each(behaviorNames)(`${style}: %s stays finite and has a clean silhouette`,name=>{
    for(const side of ['Left','Right'] as const)for(const progress of [0,.25,.5,.75,1]){
      const s=makeRestState();applySpecial(s,name,progress,false,side==='Left'?'left':'right');
      const p=resolveStyleArm({...pose(s,side)},s,side,style),paw=resolvePaw({...pawPoses.neutral},s,side);
      const path=handContour({fill:'',outline:'',highlight:''},p,paw,s,side,style);
      expect(path.fill).not.toMatch(/NaN|Infinity|undefined/);expect(simple(samples(p,paw,path.fill)),`${side} at ${progress}`).toBe(true);
    }
  });
});

import {describe,it,expect} from 'vitest';
import {drawFlamePerformance,flameSneezeBeat,flameSleepYawn} from '../flame/flamePerformanceDrawing';
import {facePoses} from '../flame/flameDesign';
import {flamePerformanceNames,flamePerformances} from '../flame/flamePerformances';
import {makeRestState} from '../character/BuzuConfig';

function sample(name:keyof typeof facePoses,time:number,reduced=false){
 const s=makeRestState();s.fxPhase=time;s.reducedMotion=reduced;s.fxAchoo=.8;s.sneezeTravel=.5;s.fxKiss=.8;s.kissTravel=.5;
 const values=new Map<string,string>();drawFlamePerformance(facePoses[name],s,{attr:(p,k,v)=>values.set(`${p}.${k}`,String(v)),opacity:(p,v)=>values.set(`${p}.opacity`,String(v))});return values;
}
describe('flame performances',()=>{
 it('sends whistle notes upward with an invisible recycle and freezes them in reduced motion',()=>{
  const x=(map:Map<string,string>)=>Number(map.get('whistleNote0.transform')!.match(/translate\(([^ ]+)/)![1]);
  const y=(map:Map<string,string>)=>Number(map.get('whistleNote0.transform')!.match(/translate\([^ ]+ ([^)]+)/)![1]);
  const a=sample('whistle',.8),b=sample('whistle',1.5);
  expect(x(b)).toBeGreaterThan(x(a));expect(y(b)).toBeLessThan(y(a));
  expect(sample('whistle',0).get('whistleNote0.opacity')).toBe('0');expect(sample('whistle',2.69).get('whistleNote0.opacity')).toBe('0');
  expect(sample('whistle',1,true)).toEqual(sample('whistle',100,true));
  expect(sample('neutral',1).get('actWhistle.opacity')).toBe('0');
 });
 it('lets the opening yawn finish before the held sleeping pose',()=>{
  expect(flameSleepYawn(0)).toBe(0);expect(flameSleepYawn(1)).toBe(1);expect(flameSleepYawn(3)).toBe(0);
  expect(sample('sneeze',1).get('heldSneezeTissue.opacity')).toBeDefined();expect(sample('neutral',1).get('heldSneezeTissue.opacity')).toBe('0');
 });
 it('gives the sneeze a clear eye-closing burst after anticipation and before recovery',()=>{
  expect(flameSneezeBeat(1)).toBe(0);expect(flameSneezeBeat(1.8)).toBe(1);expect(flameSneezeBeat(2.1)).toBeGreaterThan(.8);expect(flameSneezeBeat(3)).toBe(0);
 });
 it('provides distinct complete performances with readable beats and recovery',()=>{
  expect(flamePerformanceNames).toHaveLength(13);
  expect(new Set(flamePerformanceNames.map(name=>flamePerformances[name].label)).size).toBe(flamePerformanceNames.length);
  for(const name of flamePerformanceNames){
   const p=flamePerformances[name];expect(p.enter).toBeGreaterThanOrEqual(.8);expect(p.hold).toBeGreaterThanOrEqual(3.5);expect(p.exit).toBeGreaterThanOrEqual(1.5);
   expect(p.emotion??p.reaction).toBeTruthy();expect(p.arms).toHaveLength(2);
  }
 });
 it('keeps all effect geometry finite, bounded in opacity and deterministically reproducible',()=>{
  for(const name of flamePerformanceNames)for(const t of [0,.2,1,2.4,4.1,8,31]){
   const a=sample(name,t);expect(a).toEqual(sample(name,t));
   for(const [key,value] of a){expect(value).not.toMatch(/NaN|Infinity|undefined/);if(key.endsWith('.opacity')){expect(Number(value)).toBeGreaterThanOrEqual(0);expect(Number(value)).toBeLessThanOrEqual(1);}}
  }
 });
 it('stays static in reduced motion and gives particles distinct staggered positions',()=>{
  expect(sample('party',1,true)).toEqual(sample('party',50,true));
  for(const name of flamePerformanceNames)expect(sample(name,1,true)).toEqual(sample(name,10,true));
  const party=sample('party',1),rain=sample('heartbroken',1);
  expect(new Set(Array.from({length:24},(_,i)=>party.get(`confetti${i}.transform`))).size).toBe(24);
  expect(new Set(Array.from({length:7},(_,i)=>rain.get(`rain${i}.transform`))).size).toBe(7);
  expect(party.get('confetti0.transform')).not.toBe(sample('party',2).get('confetti0.transform'));
 });
 it('removes every visual signature on neutral',()=>{
  const neutral=sample('neutral',5);
  for(const [key,value] of neutral)if(key.startsWith('act')&&key.endsWith('.opacity'))expect(value).toBe('0');
  expect([...neutral.keys()].some(key=>key.endsWith('.transform'))).toBe(false);
 });
 it('keeps the flying heart moving outward when the controller releases its travel channel',()=>{
  const s=makeRestState();s.fxKiss=.8;let previousX=0;
  for(const age of [1.7,2.1,2.7,3.2,4.2]){
   s.kissTravel=1-age/5;let transform='';
   drawFlamePerformance(facePoses.kiss,s,{attr:(p,k,v)=>{if(p==='kissHeart'&&k==='transform')transform=String(v);},opacity:()=>{}},{kiss:age,sneeze:0});
   const x=Number(transform.match(/translate\(([^ ]+)/)![1]);expect(x).toBeGreaterThanOrEqual(previousX);previousX=x;
  }
 });
});

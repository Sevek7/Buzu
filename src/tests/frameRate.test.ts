import {afterEach,describe,expect,it,vi} from 'vitest';
import {AnimationController,frameRateOptions,type FrameRateLimit} from '../animation/AnimationController';

afterEach(()=>vi.unstubAllGlobals());
function setup(rate:FrameRateLimit){
 const doc=Object.assign(new EventTarget(),{hidden:false});
 const media=Object.assign(new EventTarget(),{matches:false});
 let nextId=0;const frames=new Map<number,FrameRequestCallback>();
 vi.stubGlobal('document',doc);vi.stubGlobal('matchMedia',()=>media);
 vi.stubGlobal('requestAnimationFrame',(callback:FrameRequestCallback)=>{frames.set(++nextId,callback);return nextId;});
 vi.stubGlobal('cancelAnimationFrame',(id:number)=>frames.delete(id));
 let draws=0,steps=0;
 const c=new AnimationController(()=>draws++);c.beforeStep=()=>steps++;c.setFrameRateLimit(rate);c.start();
 const pump=(time:number)=>{expect(frames.size).toBe(1);const [id,callback]=[...frames.entries()][0]!;frames.delete(id);callback(time);};
 return {c,doc,frames,pump,draws:()=>draws,steps:()=>steps};
}
describe('user-selected render frame rate',()=>{
 it.each(frameRateOptions)('limits painting to %s without slowing simulation',rate=>{
  const f=setup(rate);f.c.play('walk');f.pump(1000);const start=f.c.elapsedSeconds,draws=f.draws();
  for(let i=1;i<=480;i++)f.pump(1000+i*1000/240);
  const expected=rate==='unlimited'?480:rate*2;
  expect(f.draws()-draws).toBe(expected);
  expect(f.steps()).toBe(481);expect(f.c.elapsedSeconds-start).toBeCloseTo(2,8);
  f.c.destroy();expect(f.frames.size).toBe(0);
 });
 it('follows the display refresh ceiling and switches immediately without catch-up bursts',()=>{
  const f=setup(160);f.pump(1000);let before=f.draws();
  for(let i=1;i<=60;i++)f.pump(1000+i*1000/60);
  expect(f.draws()-before).toBe(60);
  f.c.setFrameRateLimit(15);f.pump(2010);before=f.draws();
  for(let i=1;i<=120;i++)f.pump(2010+i*1000/120);
  expect(f.draws()-before).toBe(15);
  f.c.setFrameRateLimit('unlimited');before=f.draws();f.pump(3020);expect(f.draws()).toBe(before+1);
  f.c.destroy();
 });
 it('retains the cap after reset, pause/resume and hidden-tab cancellation',()=>{
  const f=setup(15);f.pump(1000);f.pump(1010);const phase=f.c.elapsedSeconds;
  f.c.pause();expect(f.frames.size).toBe(0);f.c.resume();f.pump(100000);
  expect(f.c.elapsedSeconds-phase).toBeCloseTo(1/60,8);
  f.doc.hidden=true;f.doc.dispatchEvent(new Event('visibilitychange'));expect(f.frames.size).toBe(0);
  f.doc.hidden=false;f.doc.dispatchEvent(new Event('visibilitychange'));f.pump(200000);
  f.c.reset();f.pump(200010);const before=f.draws();f.pump(200020);expect(f.draws()).toBe(before);
  f.c.destroy();expect(f.frames.size).toBe(0);
 });
 it('reports drawn FPS and ignores invalid runtime settings',()=>{
  const f=setup(30);let measured=0;f.c.onStatus=s=>{measured=s.fps;};f.pump(1000);
  f.c.setFrameRateLimit(0 as FrameRateLimit);
  for(let i=1;i<=240;i++)f.pump(1000+i*1000/120);
  expect(measured).toBeGreaterThanOrEqual(29);expect(measured).toBeLessThanOrEqual(31);
  f.c.destroy();
 });
});

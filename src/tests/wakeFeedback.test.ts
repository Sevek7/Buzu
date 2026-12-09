import {describe,it,expect} from 'vitest';
import {WakeFeedback,MISSED_MS,START_GRACE_MS,SEND_GRACE_MS,levelBar,wakeText} from '../desktop/wakeFeedback';
function fixture(){let t=0;const f=new WakeFeedback(()=>t);return{f,advance:(ms:number)=>{t+=ms;return f.expire();},at:()=>t};}
const wake=(id:number,phase:'starting'|'recording'|'processing'|'ready'|'error',sendRequested=false)=>({id,phase,wake:true,sendRequested});
describe('"Hey Buzu" island feedback',()=>{
 it('shows listening at detection, then Got it, Thinking and clears when the reply arrives',()=>{
  const {f}=fixture();
  expect(f.detected()).toBe(true);expect(f.phase).toBe('listening');expect(wakeText[f.phase]).toBe('I’m listening…');
  f.speech(wake(4,'starting'));f.speech(wake(4,'recording'));expect(f.phase).toBe('listening');expect(f.deadline()).toBe(Infinity);
  f.speech(wake(4,'processing',true));expect(f.phase).toBe('heard');expect(wakeText.heard).toBe('Got it…');
  f.speech(wake(4,'ready',true));expect(f.phase).toBe('heard');
  f.speech({id:0,phase:'idle'});expect(f.phase).toBe('thinking');
  f.chat('waiting');expect(f.deadline()).toBe(Infinity);
  f.chat('responding');expect(f.phase).toBe('idle');
 });
 it('says it did not catch anything and collapses after a short hold',()=>{
  const {f,advance}=fixture();
  f.detected();f.speech(wake(1,'recording'));
  f.silent();f.speech({id:0,phase:'idle'});
  expect(f.phase).toBe('missed');expect(wakeText.missed).toBe('I didn’t catch that');
  expect(advance(MISSED_MS-1)).toBe(false);expect(f.phase).toBe('missed');
  expect(advance(1)).toBe(true);expect(f.phase).toBe('idle');
 });
 it('clears a detection whose recording never started',()=>{
  const {f,advance}=fixture();
  f.detected();expect(f.deadline()).toBe(START_GRACE_MS);
  expect(advance(START_GRACE_MS)).toBe(true);expect(f.phase).toBe('idle');
 });
 it('clears Thinking when no reply starts, and on a cancelled wake request',()=>{
  const a=fixture();a.f.detected();a.f.speech(wake(2,'processing',true));a.f.speech({id:0,phase:'idle'});
  expect(a.advance(SEND_GRACE_MS)).toBe(true);expect(a.f.phase).toBe('idle');
  const b=fixture();b.f.detected();b.f.speech(wake(3,'recording'));b.f.speech({id:0,phase:'idle'});expect(b.f.phase).toBe('idle');
 });
 it('ignores ordinary recordings and yields to them',()=>{
  const {f}=fixture();
  expect(f.speech({id:5,phase:'recording'})).toBe(false);expect(f.phase).toBe('idle');
  f.silent();f.speech({id:6,phase:'starting'});expect(f.phase).toBe('idle');
 });
 it('resets for privacy, hide or pause and errors',()=>{
  const {f}=fixture();f.detected();f.reset();expect(f.phase).toBe('idle');
  f.detected();f.speech(wake(7,'error'));expect(f.phase).toBe('idle');
 });
 it('maps microphone loudness to a bounded bar',()=>{
  expect(levelBar(0)).toBe(0);expect(levelBar(NaN)).toBe(0);expect(levelBar(1)).toBe(1);
  expect(levelBar(.001)).toBe(0);expect(levelBar(.05)).toBeGreaterThan(.5);expect(levelBar(.05)).toBeLessThan(1);
 });
});

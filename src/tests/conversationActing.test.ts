import {describe,it,expect,vi} from 'vitest';
import {ConversationActing,isChatActivity,type ChatPhase,type ConversationCue} from '../chat/conversationActing';

function setup(){
 const state={time:0,active:true,sound:true,mode:'playful' as 'quiet'|'balanced'|'playful',random:0};
 const apply=vi.fn((_cue:ConversationCue)=>true),clear=vi.fn();
 const director=new ConversationActing({apply,clear,now:()=>state.time,canAct:()=>state.active,canSound:()=>state.sound,personality:()=>state.mode,random:()=>state.random});
 return {state,apply,clear,director,event:(phase:ChatPhase,id='turn')=>director.accept({id,phase})};
}
describe('conversation acting uses real request transitions',()=>{
 it('holds thinking once after a short delay, including synchronous status re-entry',()=>{
  const s=setup();s.apply.mockImplementation(()=>{s.director.update();return true;});
  s.event('waiting');s.state.time=.59;s.director.update();expect(s.apply).not.toHaveBeenCalled();
  s.state.time=.6;s.director.update();s.state.time=20;s.director.update();
  expect(s.apply.mock.calls).toEqual([[{phase:'waiting',voice:false}]]);
  s.event('responding');s.event('responding');s.director.update();
  expect(s.apply.mock.calls.at(-1)).toEqual([{phase:'responding',voice:false}]);expect(s.apply).toHaveBeenCalledTimes(2);
 });
 it('skips thinking on a quick response and ignores duplicate or stale events',()=>{
  const s=setup();s.event('waiting');s.event('responding');s.state.time=3;s.director.update();expect(s.apply).not.toHaveBeenCalled();
  s.event('complete','old');s.event('complete');s.event('complete');s.event('waiting');
  expect(s.apply).toHaveBeenCalledTimes(1);expect(s.apply).toHaveBeenLastCalledWith({phase:'complete',voice:true});
 });
 it('yields the whole turn to direct input without clearing its pose',()=>{
  const s=setup();s.event('waiting');s.state.time=1;s.director.update();const count=s.clear.mock.calls.length;
  s.director.interrupt();s.event('responding');s.event('complete');s.event('cancelled');
  expect(s.apply).toHaveBeenCalledTimes(1);expect(s.clear).toHaveBeenCalledTimes(count);
  s.event('waiting','next');s.state.time=3;s.director.update();expect(s.apply).toHaveBeenCalledTimes(2);
 });
 it('does not take over an existing manual animation or retry it later',()=>{
  const s=setup();s.apply.mockReturnValue(false);s.event('waiting');s.state.time=1;s.director.update();s.apply.mockReturnValue(true);s.event('responding');s.event('complete');
  expect(s.apply).toHaveBeenCalledTimes(1);
 });
 it('cancels immediately and never produces a late completion or sound',()=>{
  const s=setup();s.event('waiting');s.state.time=1;s.director.update();s.event('cancelled');s.event('complete');
  expect(s.apply).toHaveBeenCalledTimes(1);expect(s.clear).toHaveBeenCalledTimes(2);
 });
 it('clears on lifecycle reset without replaying queued work when resumed',()=>{
  const s=setup();s.event('waiting');s.state.time=1;s.director.update();s.clear.mockImplementation(()=>s.director.update());
  s.director.reset();s.event('complete');s.director.update();expect(s.apply).toHaveBeenCalledTimes(1);
  s.state.active=false;s.event('waiting','hidden');s.state.time=4;s.director.update();s.state.active=true;s.event('complete','hidden');expect(s.apply).toHaveBeenCalledTimes(1);
 });
 it('releases held thinking if the actor becomes unavailable',()=>{
  const s=setup();s.event('waiting');s.state.time=1;s.director.update();s.state.active=false;s.event('responding');s.state.active=true;s.event('complete');
  expect(s.apply).toHaveBeenCalledTimes(1);expect(s.clear).toHaveBeenCalledTimes(2);
 });
 it('limits completion sounds to one per 45 seconds and never sounds on error',()=>{
  const s=setup();s.event('waiting');s.state.time=2;s.event('complete');
  s.event('waiting','two');s.state.time=10;s.event('complete','two');
  s.event('waiting','three');s.state.time=47;s.event('complete','three');
  s.event('waiting','four');s.state.time=99;s.event('error','four');
  expect(s.apply.mock.calls.map(([c])=>c.voice)).toEqual([true,false,true,false]);
 });
 it.each(['quiet','muted','balanced-skip','short'] as const)('keeps %s completions silent',mode=>{
  const s=setup();if(mode==='quiet')s.state.mode='quiet';if(mode==='muted')s.state.sound=false;if(mode==='balanced-skip'){s.state.mode='balanced';s.state.random=.9;}
  s.event('waiting');s.state.time=mode==='short'?1:3;s.event('complete');expect(s.apply).toHaveBeenLastCalledWith({phase:'complete',voice:false});
 });
 it('rejects malformed activity payloads',()=>{
  for(const bad of [null,{}, {id:'',phase:'waiting'},{id:'x',phase:'text'},{id:'x'.repeat(80),phase:'waiting'}])expect(isChatActivity(bad)).toBe(false);
  expect(isChatActivity({id:'x',phase:'cancelled'})).toBe(true);
 });
});

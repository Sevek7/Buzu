import {describe,expect,it,vi,afterEach} from 'vitest';
import {FlameVoicePlayer,type VoiceStatus} from '../audio/FlameVoicePlayer';
import {voiceCatalog,voiceGroup,VoiceVariationPicker,voiceEnvelope,recordedVoiceCount,recordedPerformanceEnd,type RecordedVoiceCue} from '../audio/recordedVoices';
import {flameVoiceCue,recordedFlameExpressions} from '../flame/flameVoiceCues';
import {flameExpressionTiming,flameExpressionTimingFor} from '../flame/FlameExpressionPlayback';
import {retimeActionAge,actionBeatDelay} from '../animation/actionTiming';
import {AnimationStateMachine,behaviors} from '../animation/AnimationStateMachine';
import {AnimationController} from '../animation/AnimationController';
import {behaviorNames} from '../character/characterTypes';
// @ts-expect-error Test-only Node built-in; browser app does not install Node declarations.
import {readFileSync} from 'node:fs';
// @ts-expect-error Test-only Node built-in.
import {createHash} from 'node:crypto';

class Param{value=0;events:number[]=[];cancelScheduledValues(){}setValueAtTime(v:number){this.value=v;this.events.push(v);}linearRampToValueAtTime(v:number){this.value=v;this.events.push(v);}}
class AudioNodeMock{gain=new Param();buffer:unknown;onended:(()=>void)|null=null;starts:number[][]=[];stops:number[]=[];connect(){}disconnect(){}start(...args:number[]){this.starts.push(args);}stop(time:number){this.stops.push(time);}}
class Context{currentTime=0;state='suspended';destination={};sources:AudioNodeMock[]=[];gains:AudioNodeMock[]=[];createBufferSource(){const n=new AudioNodeMock();this.sources.push(n);return n;}createGain(){const n=new AudioNodeMock();this.gains.push(n);return n;}async resume(){this.state='running';}async close(){this.state='closed';}}
const buffer={duration:6} as AudioBuffer;
async function player(){const context=new Context(),load=vi.fn(async(_url:string)=>buffer),p=new FlameVoicePlayer({contextFactory:()=>context as unknown as AudioContext,load,envelope:async()=>Array(350).fill(.8),random:()=>0});await p.prepare();await p.unlock();return{p,context,load};}
const decoded=async(load:ReturnType<typeof vi.fn>,count=1)=>vi.waitFor(()=>expect(load.mock.results.filter(r=>r.type==='return')).toHaveLength(count));
const tick=()=>new Promise<void>(resolve=>setTimeout(resolve,0));
afterEach(()=>vi.unstubAllGlobals());

describe('user v03/v04 recorded library',()=>{
 it('retains the 494 original recordings and adds the separate user welcome with real amplitude data',()=>{
  expect(recordedVoiceCount).toBe(495);expect(Object.keys(voiceCatalog)).toHaveLength(71);
  for(const [name,tracks] of Object.entries(voiceCatalog)){
   expect(tracks).toHaveLength(name==='startup_welcome'?1:name==='drag_suspended'?11:7);
   expect(new Set(tracks.map(cue=>cue.source))).toEqual(new Set(name==='startup_welcome'?['user-welcome']:name==='drag_suspended'?['user-suspended']:['v03','v04-g1','v04-g2']));
   if(name==='drag_suspended')for(const cue of tracks){expect(cue.onset).toBe(0);expect(cue.duration).toBeGreaterThan(7);}
   for(const cue of tracks){const bytes=readFileSync('public'+cue.file),envelope=JSON.parse(readFileSync('public'+cue.envelopeFile,'utf8')) as number[];
    expect(createHash('sha256').update(bytes).digest('hex')).toBe(cue.sha256);
    expect(envelope.length*cue.step-cue.duration).toBeGreaterThanOrEqual(-.00001);expect(envelope.length*cue.step-cue.duration).toBeLessThan(.02001);
    expect(envelope.every(v=>v>=0&&v<=1)).toBe(true);expect(Math.max(...envelope)).toBe(1);
    expect(voiceEnvelope(cue,envelope,-1)).toBe(0);expect(voiceEnvelope(cue,envelope,cue.duration)).toBe(0);
   }
  }
 });
 it('registers welcome 01 independently as PCM WAV and preserves its original MP3',()=>{
  const cue=voiceGroup('startup_welcome')[0]!,wav=readFileSync('public'+cue.file);
  expect(cue.id).toBe('startup-welcome-01');expect(cue.onset).toBe(0);expect(cue.file.endsWith('buzu_startup_welcome_01.wav')).toBe(true);
  expect(wav.toString('ascii',0,4)).toBe('RIFF');expect(wav.toString('ascii',8,12)).toBe('WAVE');
  const format=wav.indexOf('fmt ');expect(wav.readUInt16LE(format+8)).toBe(1);expect(wav.readUInt16LE(format+10)).toBe(1);
  expect(wav.readUInt32LE(format+12)).toBe(44100);expect(wav.readUInt16LE(format+22)).toBe(16);
  const report=JSON.parse(readFileSync('docs/voice/startup-welcome/import-report.json','utf8'));
  expect(createHash('sha256').update(readFileSync('public'+report.originalCopy)).digest('hex')).toBe(report.originalSha256);
  expect(cue.duration).toBeCloseTo(4.284082,6);expect(voiceGroup('attention_call')).toHaveLength(7);
 });
 it('maps all Flame expressions, shared actions and classic actions to their own meanings',()=>{
  expect(recordedFlameExpressions).toHaveLength(25);expect(flameVoiceCue('neutral')).toBe(null);
  expect(flameVoiceCue('grin')).toBe(null);expect(voiceGroup('grin')).toEqual([]);
  for(const name of recordedFlameExpressions){
   expect(voiceGroup(name).length).toBeGreaterThanOrEqual(7);
   for(const cue of voiceGroup(name)){const timing=flameExpressionTimingFor(name,cue);expect(timing.enter+timing.hold).toBeGreaterThanOrEqual(recordedPerformanceEnd(cue));}
  }
  for(const name of behaviorNames)expect(voiceGroup(name).length, name).toBeGreaterThanOrEqual(7);
  expect(voiceGroup('grumpy')).toHaveLength(14);expect(voiceGroup('not-a-real-action')).toEqual([]);
  expect(flameExpressionTimingFor('happy',false)).toEqual(flameExpressionTiming.happy);
 });
 it.each(['happy','drag_suspended'])('never repeats either of the last two played voices for %s',name=>{
  const picker=new VoiceVariationPicker(()=>0),recent:string[]=[];
  for(let i=0;i<150;i++){const cue=picker.choose(name)!;expect(recent.slice(-2)).not.toContain(cue.sha256);picker.commit(name,cue);recent.push(cue.sha256);}
  const curious=picker.choose('curious')!;expect(curious).toEqual(voiceGroup('curious')[0]);
  // Selecting/cancelling a request before playback must not consume history.
  expect(picker.choose('curious')).toEqual(curious);
 });
 it('deduplicates identical files and degrades safely with one or two unique voices',()=>{
  const original=voiceCatalog.amazed;
  try{const first=original[0]!,second=original[1]!;voiceCatalog.amazed=[first,{...first,id:'duplicate'}];
   const picker=new VoiceVariationPicker(()=>0);for(let i=0;i<5;i++){const cue=picker.choose('amazed')!;expect(cue.sha256).toBe(first.sha256);picker.commit('amazed',cue);}
   voiceCatalog.amazed=[first,second];let previous='';for(let i=0;i<12;i++){const cue=picker.choose('amazed')!;expect(cue.sha256).not.toBe(previous);picker.commit('amazed',cue);previous=cue.sha256;}
  }finally{voiceCatalog.amazed=original;}
 });
});

describe('lazy recorded playback lifecycle',()=>{
 it('changes only output gain without restarting audio or changing the mouth envelope',async()=>{
  const {p,context,load}=await player();const cue=p.play('happy',0)!;await tick();
  const before=p.update(.5);const source=context.sources[0]!;
  p.setVolume(.25);const output=context.gains.at(-1)!;
  expect(output.gain.events.at(-1)).toBe(.25);
  expect(p.currentCue).toBe(cue);expect(p.update(.5)).toEqual(before);
  expect(context.sources).toHaveLength(1);expect(source.stops).toHaveLength(0);expect(load).toHaveBeenCalledTimes(1);
  p.setVolume(1);expect(output.gain.events.at(-1)).toBe(1);
  p.setVolume(-1);expect(output.gain.events.at(-1)).toBe(0);
  p.destroy();expect(context.state).toBe('closed');
 });
 it('uses the current API to replace rapid direct-click voices with no caller onset delay',async()=>{
  const {p,context}=await player();
  for(const [i,name] of ['happy','curious','grumpy'].entries()){
   const cue={...voiceGroup(name)[0]!,onset:0},clock=i*.1;p.play(name,clock,cue);await tick();p.update(clock+.02);
   expect(context.sources).toHaveLength(i+1);expect(context.sources[i]!.starts[0]![1]).toBeCloseTo(.02);
   if(i)expect(context.sources[i-1]!.stops).toHaveLength(1);
  }
  expect(p.currentCue?.name).toBe('grumpy');p.destroy();
 });
 it('leads mouth sampling by one small frame and ignores recording noise',async()=>{
  const cue=voiceGroup('happy')[0]!;
  expect(voiceEnvelope(cue,[.02,.02,.02],.01)).toBe(0);
  const context=new Context(),envelope=Array(350).fill(0);envelope[11]=1;envelope[12]=1;
  const p=new FlameVoicePlayer({contextFactory:()=>context as unknown as AudioContext,load:async()=>buffer,envelope:async()=>envelope,random:()=>0});
  await p.unlock();p.play('happy',0,cue);await tick();
  const speech=p.update(cue.onset+.2);
  expect(speech.active).toBe(true);expect(speech.level).toBeGreaterThan(.95);
  expect(context.sources[0]!.starts[0]![1]).toBeCloseTo(.2);p.destroy();
 });
 it('ends mouth input when the native source ends and ignores ended callbacks from an interrupted source',async()=>{
  const {p,context}=await player();p.play('happy',0);await tick();p.update(.5);const old=context.sources[0]!;
  p.play('sad',1);await tick();p.update(1.7);const current=context.sources[1]!;old.onended?.();
  expect(p.currentCue?.name).toBe('sad');current.onended?.();expect(p.currentCue).toBe(null);expect(p.update(1.8)).toEqual({active:false,level:0});p.destroy();
 });
 it('does not eagerly decode the library and uses the selected variant for audio/envelope/timing',async()=>{
  const {p,context,load}=await player();expect(load).not.toHaveBeenCalled();const selected=p.select('kiss')!;
  expect(p.play('kiss',10,selected)?.id).toBe(selected.id);await decoded(load);await tick();p.update(10.5);
  expect(load.mock.calls[0]![0]).toBe(selected.file);expect(context.sources).toHaveLength(1);expect(context.sources[0]!.starts[0]![1]).toBeCloseTo(.5-selected.onset);p.destroy();
 });
 it('fades interruptions and changes the take on a same-expression replay',async()=>{
  const {p,context,load}=await player();const first=p.play('happy',0)!;await tick();p.update(.5);
  const second=p.play('happy',.5)!;expect(second.sha256).not.toBe(first.sha256);expect(context.sources[0]!.stops).toHaveLength(1);expect(context.gains[0]!.gain.events.at(-1)).toBe(0);
  await decoded(load,2);await tick();context.currentTime=.4;p.update(1);expect(context.sources).toHaveLength(2);
  const third=p.play('happy',1)!;expect([first.sha256,second.sha256]).not.toContain(third.sha256);p.destroy();
 });
 it('pauses/resumes the same take and offset without consuming an additional history entry',async()=>{
  const {p,context}=await player(),cue=p.play('happy',0)!;await tick();p.update(1);p.update(1,true);expect(context.sources[0]!.stops).toHaveLength(1);
  context.currentTime=20;p.update(1,false);expect(context.sources[1]!.starts[0]![1]).toBeCloseTo(1-cue.onset);expect(p.currentCue?.id).toBe(cue.id);
  p.setEnabled(false);p.update(1.5);p.setEnabled(true);p.update(2);expect(context.sources).toHaveLength(2);p.destroy();expect(context.state).toBe('closed');
 });
 it('ignores stale decoding, preserves the current cue and skips its elapsed prefix',async()=>{
  const context=new Context();let resolve!:(b:AudioBuffer)=>void;const pending=new Promise<AudioBuffer>(r=>resolve=r);
  const p=new FlameVoicePlayer({contextFactory:()=>context as unknown as AudioContext,load:()=>pending,envelope:async()=>[1,1],random:()=>0});await p.unlock();p.play('happy',0);p.update(.5);const cue=p.play('curious',1)!;resolve(buffer);await tick();p.update(2);
  expect(context.sources).toHaveLength(1);expect(context.sources[0]!.starts[0]![1]).toBeCloseTo(1-cue.onset);p.play('unavailable',2);expect(context.sources[0]!.stops).toHaveLength(1);p.destroy();
 });
 it('keeps at most 12 decoded tracks, and never restarts after mute/reset/destroy',async()=>{
  const {p,context}=await player();const states:VoiceStatus[]=[];p.onStatus=s=>states.push(s);
  for(const name of Object.keys(voiceCatalog).slice(0,22)){p.play(name,0);await tick();p.update(.9);p.stop();}
  expect(states.every(s=>s.ready<=12)).toBe(true);const count=context.sources.length;p.update(4);expect(context.sources).toHaveLength(count);
  p.setEnabled(false);expect(p.select('happy')).toBe(null);p.play('happy',4);await tick();p.update(5);expect(context.sources).toHaveLength(count);p.destroy();
 });
 it('requires a deliberate unlock and reports load failures without reviving a cancelled cue',async()=>{
  const context=new Context(),p=new FlameVoicePlayer({contextFactory:()=>context as unknown as AudioContext,load:async()=>{throw Error('missing');},envelope:async()=>[1]});const states:VoiceStatus[]=[];p.onStatus=s=>states.push(s);p.play('happy',0);await tick();p.update(1);
  expect(context.sources).toHaveLength(0);expect(states.at(-1)!.error).not.toBe('');p.stop();expect(states.at(-1)!.playing).toBe(null);p.destroy();
 });
});

describe('shared-clock gesture and classic trigger coverage',()=>{
 it('retimes each sneeze/kiss take separately and preserves baseline durations',()=>{
  for(const [name,action] of [['sneeze','sneeze'],['kiss','blowKiss']] as const)for(const cue of voiceGroup(name)){
   const duration=behaviors[action].duration,timing=cue.timing!;let last=0;
   for(let age=0;age<10;age+=.02){const next=retimeActionAge(age,duration,timing);expect(next).toBeGreaterThanOrEqual(last);last=next;}
   expect(retimeActionAge(timing.at,duration,timing)).toBeCloseTo(duration*timing.beat);
   const machine=new AnimationStateMachine();machine.play(action);machine.setBeatTiming(timing);machine.update(timing.at);expect(machine.progress).toBeCloseTo(timing.beat);
   machine.update(duration+actionBeatDelay(duration,timing)-timing.at+.001);expect(machine.current).toBe('idle');machine.play('wave');machine.update(3.01);expect(machine.current).toBe('idle');
  }
 });
 it('announces accepted/queued starts and explicit replays once, without speaking on idle recovery',()=>{
  const c=new AnimationController(()=>{}),events:(string|null)[]=[];c.onAction=name=>events.push(name);
  c.play('wave');c.play('walk');expect(events).toEqual(['wave']);for(let i=0;i<100;i++)c.step(1/30);expect(events).toEqual(['wave','walk']);
  c.idlePose();c.playExpression('love');c.replayExpression();expect(events.slice(-3)).toEqual([null,'love','love']);
  for(let i=0;i<100;i++)c.step(1/30);expect(events.at(-1)).toBe('love');c.reset();expect(events.at(-1)).toBe(null);c.destroy();expect(c.onAction).toBeUndefined();
 });
});

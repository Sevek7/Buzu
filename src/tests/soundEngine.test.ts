import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest';
import {SoundEngine} from '../audio/SoundEngine';
import {createSoundPatch} from '../audio/SoundVariations';
import {buildSoundGraph,renderSound} from '../audio/SoundSynthesizer';
import {amplitudeCurve} from '../audio/AudioEnvelope';
import {soundPresets,voiceIdentities} from '../audio/SoundPresets';
import {soundIds,voiceIds} from '../audio/AudioTypes';
class Param {value=0;events:unknown[][]=[];setValueAtTime(v:number,t:number){this.value=v;this.events.push(['set',v,t]);}linearRampToValueAtTime(v:number,t:number){this.value=v;this.events.push(['ramp',v,t]);}exponentialRampToValueAtTime(v:number,t:number){this.value=v;this.events.push(['exp',v,t]);}setValueCurveAtTime(v:Float32Array,t:number,d:number){this.events.push(['curve',v,t,d]);}cancelAndHoldAtTime(t:number){this.events.push(['hold',t]);}cancelScheduledValues(t:number){this.events.push(['cancel',t]);}}
class Node {gain=new Param();frequency=new Param();detune=new Param();Q=new Param();pan=new Param();delayTime=new Param();type='';buffer:AudioBuffer|null=null;loop=false;onended:(()=>void)|null=null;started=false;stopped=false;disconnected=false;startTime=0;stopTime=0;connections:unknown[]=[];connect(node:unknown){this.connections.push(node);return node;}disconnect(){this.disconnected=true;}start(time=0){this.started=true;this.startTime=time;}stop(time=0){this.stopped=true;this.stopTime=time;if(this.onended)setTimeout(()=>this.onended?.(),30);}}
function buffer(length=4800,channels=2):AudioBuffer{const data=Array.from({length:channels},()=>new Float32Array(length));data[0][20]=.1;return {numberOfChannels:channels,length,sampleRate:48000,duration:length/48000,getChannelData:(c:number)=>data[c]} as AudioBuffer;}
class Context {sampleRate=48000;state:AudioContextState='suspended';currentTime=0;destination=new Node();sources:Node[]=[];oscillators:Node[]=[];gains:Node[]=[];buffers:AudioBuffer[]=[];resumeCalls=0;closed=false;createGain(){const n=new Node();this.gains.push(n);return n;}createBufferSource(){const n=new Node();this.sources.push(n);return n;}createOscillator(){const n=new Node();this.oscillators.push(n);return n;}createBiquadFilter(){return new Node();}createStereoPanner(){return new Node();}createDelay(){return new Node();}createBuffer(channels:number,length:number){const b=buffer(length,channels);this.buffers.push(b);return b;}async resume(){this.resumeCalls++;this.state='running';}async close(){this.closed=true;this.state='closed';}async startRendering(){return buffer();}}
const flush=async()=>{for(let i=0;i<8;i++)await Promise.resolve();};
beforeEach(()=>vi.useFakeTimers());afterEach(()=>vi.useRealTimers());
describe('optional audio engine lifecycle',()=>{
  function setup(){const ctx=new Context(),factory=vi.fn(()=>ctx as unknown as AudioContext),renderer=vi.fn(async()=>buffer()),engine=new SoundEngine({contextFactory:factory,renderer});return {ctx,factory,renderer,engine};}
  it('creates/unlocks audio only after Play, reuses the context and supports replay',async()=>{
    const {engine,ctx,factory,renderer}=setup();expect(factory).not.toHaveBeenCalled();await engine.render(createSoundPatch());expect(factory).not.toHaveBeenCalled();expect(await engine.play('happyChirp')).toBe(true);expect(ctx.resumeCalls).toBe(1);expect(ctx.sources).toHaveLength(1);ctx.sources[0].onended?.();expect(engine.state).toBe('idle');expect(await engine.replay()).toBe(true);expect(factory).toHaveBeenCalledTimes(1);expect(renderer).toHaveBeenCalledTimes(1);const destroy=engine.destroy();await vi.advanceTimersByTimeAsync(100);await destroy;expect(ctx.closed).toBe(true);
  });
  it('stops with a fade, preserves mute/volume and bounds active playback to one source',async()=>{
    const {engine,ctx}=setup();await engine.play('happyChirp');engine.setVolume(4);expect(engine.getVolume()).toBe(1);engine.mute();expect(ctx.gains[0].gain.value).toBe(0);engine.setVolume(.6);expect(ctx.gains[0].gain.value).toBe(0);engine.unmute();expect(ctx.gains[0].gain.value).toBe(.6);engine.setVolume(NaN);expect(engine.getVolume()).toBe(0);
    const next=engine.play('loveChime');await flush();expect(ctx.sources).toHaveLength(1);await vi.advanceTimersByTimeAsync(100);expect(await next).toBe(true);expect(ctx.sources[0].disconnected).toBe(true);expect(ctx.sources).toHaveLength(2);
    engine.setLoop(true);expect(ctx.sources[1].loop).toBe(true);engine.stopAll();expect(ctx.sources[1].loop).toBe(false);expect(ctx.gains[2].gain.events.some(e=>e[0]==='ramp'&&e[1]===0)).toBe(true);await vi.advanceTimersByTimeAsync(100);expect(ctx.sources[1].disconnected).toBe(true);await engine.destroy();expect(engine.getCacheSize()).toBe(0);expect(await engine.play('happyChirp')).toBe(false);
  });
  it('cancels stale rendering and Stop prevents delayed audio from starting',async()=>{
    const ctx=new Context();let resolve!:(buffer:AudioBuffer)=>void;const engine=new SoundEngine({contextFactory:()=>ctx as unknown as AudioContext,renderer:()=>new Promise(r=>resolve=r)});
    const pending=engine.play('happyChirp');await flush();engine.stopAll();resolve(buffer());expect(await pending).toBe(false);expect(ctx.sources).toHaveLength(0);await engine.destroy();
  });
  it('serializes offline work, keeps only the latest preview and limits cached buffers',async()=>{
    const ctx=new Context();let active=0,max=0;const renderer=vi.fn(async()=>{active++;max=Math.max(max,active);await new Promise(r=>setTimeout(r,2));active--;return buffer();});const engine=new SoundEngine({contextFactory:()=>ctx as unknown as AudioContext,renderer});
    const requests=[engine.play('happyChirp'),engine.play('curiousHmm'),engine.play('sleepyCoo')];await vi.advanceTimersByTimeAsync(100);expect(await Promise.all(requests)).toEqual([false,false,true]);expect(max).toBe(1);expect(ctx.sources).toHaveLength(1);
    for(let i=0;i<18;i++){const render=engine.render(createSoundPatch('loveChime','softMagical',2026,i));await vi.advanceTimersByTimeAsync(5);await render;}expect(engine.getCacheSize()).toBe(12);const destroy=engine.destroy();await vi.advanceTimersByTimeAsync(100);await destroy;
  });
  it('reports autoplay/unavailable-context failures and validates invalid patches',async()=>{
    const ctx=new Context();ctx.resume=async()=>{};const engine=new SoundEngine({contextFactory:()=>ctx as unknown as AudioContext});const state=vi.fn();engine.onState=state;expect(await engine.play('happyChirp')).toBe(false);expect(state).toHaveBeenLastCalledWith('error',expect.stringContaining('Click Play'));expect(ctx.sources).toHaveLength(0);
    expect(await engine.play({...createSoundPatch(),parameters:{...createSoundPatch().parameters,pitch:Infinity}})).toBe(false);await engine.destroy();await expect(engine.render(createSoundPatch())).rejects.toThrow('closed');
  });
  it('caches each effect independently without changing the original call parameters',async()=>{
    const {engine,renderer}=setup(),base=createSoundPatch('happyChirp','kittenMew');
    await engine.render({...base,effect:'purr'});await engine.render({...base,effect:'double'});await engine.render({...base,effect:'purr'});
    expect(renderer).toHaveBeenCalledTimes(2);expect(renderer).toHaveBeenNthCalledWith(1,{...base,effect:'purr'});expect(renderer).toHaveBeenNthCalledWith(2,{...base,effect:'double'});await engine.destroy();
  });
});
describe('offline native graph construction',()=>{
  it.each(soundIds)('%s schedules all source stops for A–I and seeded excitation repeats',sound=>{
    for(const voice of voiceIds){const a=new Context(),b=new Context(),patch=createSoundPatch(sound,voice,42,2);buildSoundGraph(a as unknown as BaseAudioContext,patch);buildSoundGraph(b as unknown as BaseAudioContext,patch);if(voiceIdentities[voice].feline||voiceIdentities[voice].creature){expect(a.oscillators).toHaveLength(0);expect(a.sources.length).toBeGreaterThan(0);}else expect(a.oscillators.length).toBeGreaterThanOrEqual(5);for(const node of [...a.oscillators,...a.sources]){expect(node.started).toBe(true);expect(node.stopped).toBe(true);expect(node.stopTime).toBeGreaterThan(node.startTime);}expect(a.buffers[0].getChannelData(0).slice(0,256)).toEqual(b.buffers[0].getChannelData(0).slice(0,256));}
  });
  it.each(['bubbleBuddy','velvetWisp','jellySprite'] as const)('%s renders soft articulation into the envelope without extra oscillators',voice=>{
    const ctx=new Context(),patch=createSoundPatch('happyChirp',voice),gesture=soundPresets.happyChirp.gestures[0];
    buildSoundGraph(ctx as unknown as BaseAudioContext,patch);
    const event=ctx.gains[2].gain.events.find(e=>e[0]==='curve')!,curve=event[1] as Float32Array;
    const plain=amplitudeCurve(gesture.length*patch.parameters.duration,patch.parameters.attack,patch.parameters.release,patch.parameters.softness);
    expect(curve[0]).toBe(0);expect(curve.at(-1)).toBe(0);expect(curve).not.toEqual(plain);
    for(let i=0;i<curve.length;i++){expect(curve[i]).toBeGreaterThanOrEqual(0);expect(curve[i]).toBeLessThanOrEqual(plain[i]);}
    expect(ctx.oscillators).toHaveLength(soundPresets.happyChirp.gestures.length*5);
    const frequencies=ctx.oscillators[0].frequency.events.find(e=>e[0]==='curve')![1] as Float32Array;
    for(const value of frequencies){expect(Number.isFinite(value)).toBe(true);expect(value).toBeGreaterThanOrEqual(95);expect(value).toBeLessThanOrEqual(1450);}
  });
  it('renders through OfflineAudioContext without creating a realtime context',async()=>{
    const ctx=new Context(),factory=vi.fn(()=>ctx as unknown as OfflineAudioContext),patch=createSoundPatch();patch.parameters.duration=.5;const result=await renderSound(patch,factory);expect(factory).toHaveBeenCalledWith(2,35760,48000);expect(result.numberOfChannels).toBe(2);
  });
});
